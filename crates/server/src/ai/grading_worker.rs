use crate::ai::llm_client::call_structured_llm;
use crate::db::kurmer_repo::{load_soal_meta_map, recompute_attempt_totals};
use crate::db::{get_i32, get_opt_i32, get_str};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use cbt_shared::legacy_codec::parse_json_or_php_serialized;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

#[derive(Debug, Clone)]
pub struct ParsedAiGrade {
    pub skor_diperoleh: f64,
    pub alasan_penilaian: String,
    pub confidence: f64,
    pub needs_teacher_review: bool,
}

fn strip_html_plain(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn grading_json_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "skor_diperoleh": { "type": "number" },
            "alasan_penilaian": { "type": "string" },
            "confidence": { "type": "number" }
        },
        "required": ["skor_diperoleh", "alasan_penilaian", "confidence"]
    })
}

/// Mem-parse dan menormalisasi JSON skor AI dengan clamping ketat `0..=skor_maks` & ambang review guru.
pub fn parse_ai_grade_json(
    raw: &Value,
    skor_maks: f64,
    confidence_threshold: f64,
) -> AppResult<ParsedAiGrade> {
    let max_s = skor_maks.max(0.0);
    let score_raw = raw
        .get("skor_diperoleh")
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .ok_or_else(|| {
            AppError::Internal("JSON penilaian AI tidak memuat angka 'skor_diperoleh'.".into())
        })?;
    let conf_raw = raw
        .get("confidence")
        .or_else(|| raw.get("tingkat_keyakinan"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0.5);
    let alasan = raw
        .get("alasan_penilaian")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Dinilai otomatis oleh AI berdasarkan rubrik.")
        .to_string();

    let skor_clamped = ((score_raw.clamp(0.0, max_s)) * 100.0).round() / 100.0;
    let conf_clamped = ((conf_raw.clamp(0.0, 1.0)) * 100.0).round() / 100.0;
    let needs_teacher_review = conf_clamped < confidence_threshold;

    Ok(ParsedAiGrade {
        skor_diperoleh: skor_clamped,
        alasan_penilaian: alasan,
        confidence: conf_clamped,
        needs_teacher_review,
    })
}

/// Menjalankan satu job koreksi esai otomatis pada `ai_grading_jobs` secara aman.
/// Menjaga kunci `is_manual_override = 1` agar koreksi manual guru tidak pernah ditimpa AI!
pub async fn process_single_grading_job(state: &AppState, id_job: i64) -> AppResult<usize> {
    let job = sqlx::query(
        "SELECT id_job, id_cbt_siswa, id_jadwal, id_soal, attempts, max_attempts
         FROM ai_grading_jobs WHERE id_job = ? LIMIT 1",
    )
    .bind(id_job)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Job AI grading tidak ditemukan.".into()))?;

    let id_cbt_siswa = get_i32(&job, "id_cbt_siswa");
    let id_jadwal = get_i32(&job, "id_jadwal");
    let target_soal = get_opt_i32(&job, "id_soal").filter(|&v| v > 0);

    let cs = sqlx::query(
        "SELECT cs.id_cbt_siswa, cs.id_siswa, cs.id_bank,
                COALESCE(cs.jawaban, '[]') AS jawaban,
                b.tampil_esai, b.bobot_esai
         FROM cbt_siswa cs
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         WHERE cs.id_cbt_siswa = ? LIMIT 1",
    )
    .bind(id_cbt_siswa)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    let id_siswa = get_i32(&cs, "id_siswa");
    let id_bank = get_i32(&cs, "id_bank");
    let tampil_es = get_i32(&cs, "tampil_esai").max(1) as f64;
    let bobot_es = get_i32(&cs, "bobot_esai").max(0) as f64;

    let jawaban_arr = parse_json_or_php_serialized(&get_str(&cs, "jawaban"))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let mut ans_map: HashMap<i32, String> = HashMap::new();
    for item in &jawaban_arr {
        if let Some(sid) = item
            .get("id_soal")
            .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        {
            let jwb = item
                .get("jawaban_siswa")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            ans_map.insert(sid as i32, jwb);
        }
    }

    let esai_soals = sqlx::query(
        "SELECT id_soal, nomor_soal, COALESCE(soal, '') AS soal, COALESCE(jawaban, '') AS kunci
         FROM cbt_soal
         WHERE bank_id = ? AND jenis = 5 AND tampilkan = 1
           AND (? = 0 OR id_soal = ?)
         ORDER BY nomor_soal ASC",
    )
    .bind(id_bank)
    .bind(target_soal.unwrap_or(0))
    .bind(target_soal.unwrap_or(0))
    .fetch_all(&state.db)
    .await?;

    if esai_soals.is_empty() {
        return Ok(0);
    }

    let meta_map = load_soal_meta_map(&state.db, id_bank).await?;

    // Cek mana yang sudah dikunci guru (is_manual_override = 1)
    let override_rows = sqlx::query(
        "SELECT id_soal, is_manual_override FROM cbt_jawaban_koreksi_detail
         WHERE id_cbt_siswa = ? AND jenis = 5",
    )
    .bind(id_cbt_siswa)
    .fetch_all(&state.db)
    .await?;
    let mut manual_locked: HashMap<i32, bool> = HashMap::new();
    for r in override_rows {
        manual_locked.insert(get_i32(&r, "id_soal"), get_i32(&r, "is_manual_override") == 1);
    }

    let tp_ids: Vec<i32> = meta_map
        .values()
        .filter_map(|m| m.id_tp_kurmer)
        .collect();
    let mut tp_text_map: HashMap<i32, String> = HashMap::new();
    if !tp_ids.is_empty() {
        let mut qb = sqlx::QueryBuilder::<sqlx::MySql>::new(
            "SELECT id_tp_kurmer, kode_tp, deskripsi_tp FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer IN (",
        );
        {
            let mut sep = qb.separated(", ");
            for tid in &tp_ids {
                sep.push_bind(*tid);
            }
        }
        qb.push(")");
        for r in qb.build().fetch_all(&state.db).await? {
            tp_text_map.insert(
                get_i32(&r, "id_tp_kurmer"),
                format!("{} — {}", get_str(&r, "kode_tp"), get_str(&r, "deskripsi_tp")),
            );
        }
    }

    // Hitung bobot default per butir esai jika tidak ada skor_maksimal khusus
    let default_item_max = if bobot_es > 0.0 {
        bobot_es / tampil_es
    } else {
        10.0
    };
    let model = state.config.ai_model_grader.clone();
    let threshold = state.config.ai_confidence_review_threshold;
    let schema = grading_json_schema();
    let mut graded_count = 0usize;

    for sr in &esai_soals {
        let id_soal = get_i32(sr, "id_soal");
        // Kunci keras: jangan pernah menimpa koreksi manual guru kecuali target spesifik di-unlock dulu
        if manual_locked.get(&id_soal).copied().unwrap_or(false) && target_soal.is_none() {
            continue;
        }

        let meta = meta_map.get(&id_soal);
        let id_tp_kurmer = meta.and_then(|m| m.id_tp_kurmer);
        let skor_maks = meta
            .and_then(|m| m.skor_maksimal)
            .filter(|v| *v > 0.0)
            .unwrap_or(default_item_max);
        let rubrik = meta
            .and_then(|m| m.rubrik_penilaian.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                "Beri skor proporsional berdasarkan ketepatan konsep, kelengkapan argumen, dan kesesuaian dengan kunci jawaban referensi."
                    .into()
            });
        let tp_desc = id_tp_kurmer
            .and_then(|tid| tp_text_map.get(&tid).cloned())
            .unwrap_or_else(|| "-".into());

        let student_ans_plain = strip_html_plain(ans_map.get(&id_soal).map(String::as_str).unwrap_or(""));
        let soal_plain = strip_html_plain(&get_str(sr, "soal"));
        let kunci_plain = strip_html_plain(&get_str(sr, "kunci"));

        let parsed = if student_ans_plain.trim().is_empty() {
            // Fast path tanpa biaya token LLM
            ParsedAiGrade {
                skor_diperoleh: 0.0,
                alasan_penilaian: "Siswa tidak mengisi jawaban uraian.".into(),
                confidence: 1.0,
                needs_teacher_review: false,
            }
        } else {
            let sys_prompt = "Anda adalah penilai esai objektif Kurikulum Merdeka. \
                Nilai jawaban siswa secara adil, transparan, dan terukur hanya berdasarkan rubrik dan kunci referensi. \
                Berikan skor dalam rentang 0 hingga skor_maksimal, alasan singkat yang membangun dalam bahasa Indonesia, \
                dan tingkat keyakinan (confidence) antara 0.0 hingga 1.0. Jika jawaban siswa ambigu, tidak lengkap, atau berpotensi benar dengan pendekatan berbeda, turunkan confidence di bawah 0.70 agar ditinjau guru.";
            let usr_prompt = format!(
                "Tujuan Pembelajaran (TP): {tp_desc}\n\
                 Skor Maksimal Butir Soal: {skor_maks:.2}\n\n\
                 Pertanyaan:\n{soal_plain}\n\n\
                 Kunci Referensi:\n{kunci_plain}\n\n\
                 Rubrik Penskoran Guru:\n{rubrik}\n\n\
                 Jawaban Siswa:\n{student_ans_plain}\n"
            );
            let raw_val = call_structured_llm(
                state,
                &model,
                sys_prompt,
                &usr_prompt,
                &schema,
                "cbt_essay_grade",
            )
            .await?;
            parse_ai_grade_json(&raw_val, skor_maks, threshold)?
        };

        // Simpan ke cbt_jawaban_koreksi_detail (jika target_soal dipilih via Re-Grade, override dibuka kembali)
        let force_regrade = target_soal.is_some();
        sqlx::query(
            "INSERT INTO cbt_jawaban_koreksi_detail
             (id_cbt_siswa, id_jadwal, id_siswa, id_soal, jenis, id_tp_kurmer,
              skor_maksimal, skor_otomatis, skor_final,
              is_ai_graded, ai_score, ai_feedback, ai_confidence, ai_model,
              needs_teacher_review, is_manual_override)
             VALUES (?, ?, ?, ?, 5, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, 0)
             ON DUPLICATE KEY UPDATE
               id_tp_kurmer = COALESCE(VALUES(id_tp_kurmer), id_tp_kurmer),
               skor_maksimal = VALUES(skor_maksimal),
               skor_otomatis = VALUES(skor_otomatis),
               is_ai_graded = 1,
               ai_score = VALUES(ai_score),
               ai_feedback = VALUES(ai_feedback),
               ai_confidence = VALUES(ai_confidence),
               ai_model = VALUES(ai_model),
               needs_teacher_review = VALUES(needs_teacher_review),
               is_manual_override = CASE WHEN ? THEN 0 ELSE is_manual_override END,
               skor_final = CASE
                 WHEN is_manual_override = 1 AND NOT ? THEN skor_final
                 ELSE VALUES(skor_final)
               END",
        )
        .bind(id_cbt_siswa)
        .bind(id_jadwal)
        .bind(id_siswa)
        .bind(id_soal)
        .bind(id_tp_kurmer)
        .bind(skor_maks)
        .bind(parsed.skor_diperoleh)
        .bind(parsed.skor_diperoleh)
        .bind(parsed.skor_diperoleh)
        .bind(&parsed.alasan_penilaian)
        .bind(parsed.confidence)
        .bind(&model)
        .bind(if parsed.needs_teacher_review { 1i8 } else { 0i8 })
        .bind(force_regrade)
        .bind(force_regrade)
        .execute(&state.db)
        .await?;

        graded_count += 1;
    }

    if graded_count > 0 {
        let _ = recompute_attempt_totals(&state.db, id_cbt_siswa).await?;
    }

    Ok(graded_count)
}

/// Menjalankan background worker asinkron untuk antrean `ai_grading_jobs`.
pub fn spawn_grading_worker(state: Arc<AppState>) {
    tokio::spawn(async move {
        // Pemulihan otomatis jika server sebelumnya restart saat ada job berstatus 'running'
        if let Err(e) = sqlx::query(
            "UPDATE ai_grading_jobs SET status = 'queued' WHERE status = 'running'",
        )
        .execute(&state.db)
        .await
        {
            tracing::warn!(error = %e, "Gagal memulihkan antrean ai_grading_jobs saat startup");
        }

        let sem = Arc::new(Semaphore::new(state.config.ai_max_concurrent_jobs));
        tracing::info!(
            provider = %state.config.ai_provider,
            model = %state.config.ai_model_grader,
            concurrency = state.config.ai_max_concurrent_jobs,
            "AI Essay Auto-Grading Worker aktif"
        );

        loop {
            // Jangan proses jika AI dinonaktifkan atau kunci API kosong (kecuali Ollama)
            let ready = match state.config.ai_provider.as_str() {
                "disabled" | "" => false,
                "ollama" => !state.config.ai_api_base_url.trim().is_empty(),
                _ => !state.config.ai_api_key.trim().is_empty(),
            };

            if ready {
                let pending_jobs: Vec<(i64, i32, i32)> = sqlx::query_as(
                    "SELECT id_job, attempts, max_attempts
                     FROM ai_grading_jobs
                     WHERE status = 'queued' AND attempts < max_attempts
                     ORDER BY id_job ASC
                     LIMIT 8",
                )
                .fetch_all(&state.db)
                .await
                .unwrap_or_default();

                for (id_job, attempts, max_attempts) in pending_jobs {
                    // Claim atomik
                    let claimed = sqlx::query(
                        "UPDATE ai_grading_jobs
                         SET status = 'running', attempts = attempts + 1, started_at = NOW(), last_error = NULL
                         WHERE id_job = ? AND status = 'queued'",
                    )
                    .bind(id_job)
                    .execute(&state.db)
                    .await;
                    let Ok(res) = claimed else { continue };
                    if res.rows_affected() == 0 {
                        continue;
                    }

                    let permit = match sem.clone().acquire_owned().await {
                        Ok(p) => p,
                        Err(_) => break,
                    };
                    let st = state.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        match process_single_grading_job(&st, id_job).await {
                            Ok(cnt) => {
                                tracing::info!(id_job, graded = cnt, "AI Essay grading job selesai");
                                let _ = sqlx::query(
                                    "UPDATE ai_grading_jobs
                                     SET status = 'done', finished_at = NOW(), last_error = NULL
                                     WHERE id_job = ?",
                                )
                                .bind(id_job)
                                .execute(&st.db)
                                .await;
                            }
                            Err(err) => {
                                let msg = err.to_string();
                                tracing::warn!(id_job, error = %msg, "AI Essay grading job gagal");
                                let next_status = if attempts + 1 >= max_attempts {
                                    "failed"
                                } else {
                                    "queued"
                                };
                                let _ = sqlx::query(
                                    "UPDATE ai_grading_jobs
                                     SET status = ?, last_error = ?,
                                         finished_at = CASE WHEN ? = 'failed' THEN NOW() ELSE NULL END
                                     WHERE id_job = ?",
                                )
                                .bind(next_status)
                                .bind(&msg)
                                .bind(next_status)
                                .bind(id_job)
                                .execute(&st.db)
                                .await;
                            }
                        }
                    });
                }
            }

            tokio::select! {
                _ = state.ai_grading_notify.notified() => {},
                _ = tokio::time::sleep(Duration::from_secs(15)) => {},
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::parse_ai_grade_json;
    use serde_json::json;

    #[test]
    fn clamps_ai_score_and_flags_low_confidence() {
        // Skor over-range di-clamp ke skor_maks = 10.0, confidence tinggi -> tidak perlu review
        let ok = parse_ai_grade_json(
            &json!({
                "skor_diperoleh": 14.5,
                "alasan_penilaian": "Jawaban lengkap sesuai seluruh poin rubrik.",
                "confidence": 0.92
            }),
            10.0,
            0.75,
        )
        .unwrap();
        assert_eq!(ok.skor_diperoleh, 10.0);
        assert!(!ok.needs_teacher_review);

        // Skor negatif di-clamp ke 0.0, confidence rendah -> ditandai needs_teacher_review
        let low = parse_ai_grade_json(
            &json!({
                "skor_diperoleh": -3.0,
                "alasan_penilaian": "Jawaban ambigu, perlu peninjauan guru.",
                "confidence": 0.55
            }),
            10.0,
            0.75,
        )
        .unwrap();
        assert_eq!(low.skor_diperoleh, 0.0);
        assert!(low.needs_teacher_review);
    }
}
