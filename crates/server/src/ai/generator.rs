use crate::ai::llm_client::{call_structured_llm, get_ai_provider_status};
use crate::db::auth_repo::get_active_period;
use crate::db::cbt_bank_repo::{
    refresh_bank_soal_status, resolve_guru_id_for_user, verify_bank_write_access,
};
use crate::db::kurmer_repo::{list_tp_kurmer, resolve_guru_assigned_mapel_ids};
use crate::db::{get_f64, get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use cbt_shared::auth::UserRole;
use cbt_shared::kurmer_ai::{
    AiBankDraftsPayload, AiQuestionDraftItem, AiTpDraftItem, ApproveDraftResult,
    GenerateAiQuestionsRequest, GenerateAiTpRequest, UpdateAiDraftRequest,
};
use chrono::Utc;
use serde_json::{json, Value};
use sqlx::MySqlPool;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NormalizedDraftRow {
    pub jenis: i32,
    pub sub_tipe: Option<String>,
    pub level_kognitif: String,
    pub stimulus_html: Option<String>,
    pub soal_html: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban_json: String,
    pub rubrik_penilaian: Option<String>,
    pub penjelasan_kunci: Option<String>,
    pub saran_skor_maks: f64,
}

fn wrap_p_html(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    if t.starts_with("<p") || t.starts_with("<div") || t.starts_with("<table") {
        t.to_string()
    } else if t.contains("<sup")
        || t.contains("<sub")
        || t.contains("<math")
        || t.contains("<br")
        || t.contains("<i>")
        || t.contains("<b>")
    {
        format!("<p>{t}</p>")
    } else {
        let escaped = t
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\n', "<br>");
        format!("<p>{escaped}</p>")
    }
}

/// Menghapus prefiks huruf ganda seperti "A. ", "B) ", "a. " yang sering ditulis LLM pada array opsi.
fn strip_option_prefix(raw: &str) -> &str {
    let t = raw.trim();
    let b = t.as_bytes();
    if b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && matches!(b[1], b'.' | b')' | b':')
        && b[2].is_ascii_whitespace()
    {
        let letter = (b[0] as char).to_ascii_uppercase();
        if matches!(letter, 'A'..='J') {
            return t[2..].trim_start();
        }
    }
    t
}

/// Mengonversi satu item JSON keluaran LLM menjadi kolom staging kompatibel `cbt_soal`.
pub fn normalize_ai_generated_item(
    item: &Value,
    default_level: &str,
    bank_opsi: i32,
) -> Option<NormalizedDraftRow> {
    let tipe_raw = item
        .get("tipe")
        .and_then(|v| v.as_str())
        .unwrap_or("pg")
        .trim()
        .to_ascii_lowercase();
    let stimulus = item
        .get("stimulus")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(wrap_p_html);
    let pertanyaan = item
        .get("pertanyaan")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if pertanyaan.is_empty() {
        return None;
    }
    let soal_html = match &stimulus {
        Some(st) => format!("{st}\n{}", wrap_p_html(pertanyaan)),
        None => wrap_p_html(pertanyaan),
    };

    let level_kognitif = item
        .get("level_kognitif")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_level)
        .to_string();
    let penjelasan_kunci = item
        .get("penjelasan_kunci")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let rubrik_penilaian = item
        .get("rubrik_penilaian")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let saran_skor_maks = item
        .get("saran_skor_maks")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(if tipe_raw == "esai" { 10.0 } else { 2.0 });

    let mut opsi_a = String::new();
    let mut opsi_b = String::new();
    let mut opsi_c = String::new();
    let mut opsi_d = String::new();
    let mut opsi_e = String::new();
    let jenis: i32;
    let mut sub_tipe: Option<String> = None;
    let jawaban_json: String;

    match tipe_raw.as_str() {
        "pg" | "pilihan_ganda" => {
            jenis = 1;
            let opts: Vec<String> = item
                .get("opsi")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| wrap_p_html(strip_option_prefix(s)))
                        .collect()
                })
                .unwrap_or_default();
            opsi_a = opts.first().cloned().unwrap_or_default();
            opsi_b = opts.get(1).cloned().unwrap_or_default();
            opsi_c = opts.get(2).cloned().unwrap_or_default();
            if bank_opsi >= 4 {
                opsi_d = opts.get(3).cloned().unwrap_or_default();
            }
            if bank_opsi >= 5 {
                opsi_e = opts.get(4).cloned().unwrap_or_default();
            }
            let raw_key = item
                .get("kunci_pg")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("kunci").and_then(|v| v.as_str()))
                .unwrap_or("A")
                .trim()
                .to_ascii_uppercase();
            let key_ch = raw_key
                .chars()
                .find(|c| matches!(c, 'A' | 'B' | 'C' | 'D' | 'E'))
                .unwrap_or('A');
            jawaban_json = key_ch.to_string();
        }
        "pg_kompleks" | "pgk" => {
            jenis = 2;
            let opts: Vec<String> = item
                .get("opsi")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| wrap_p_html(strip_option_prefix(s)))
                        .collect()
                })
                .unwrap_or_default();
            let mut map = serde_json::Map::new();
            for (idx, txt) in opts.iter().enumerate().take(10) {
                let k = ((b'a' + (idx as u8)) as char).to_string();
                map.insert(k, Value::String(txt.clone()));
            }
            opsi_a = serde_json::to_string(&map).unwrap_or_else(|_| "{}".into());

            let keys: Vec<String> = item
                .get("kunci_kompleks")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_else(|| vec!["a".to_string()]);
            let clean_keys = if keys.is_empty() {
                vec!["a".to_string()]
            } else {
                keys
            };
            jawaban_json = serde_json::to_string(&clean_keys).unwrap_or_else(|_| "[\"a\"]".into());
        }
        "benar_salah" | "bs" => {
            jenis = 3;
            sub_tipe = Some("benar_salah".to_string());
            let mut matrix: Vec<Vec<String>> = vec![vec![
                "#".to_string(),
                "Benar".to_string(),
                "Salah".to_string(),
            ]];
            if let Some(arr) = item.get("pernyataan_bs").and_then(|v| v.as_array()) {
                for row in arr {
                    let teks = row
                        .get("teks")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("");
                    if teks.is_empty() {
                        continue;
                    }
                    let is_true = row.get("benar").and_then(|v| v.as_bool()).unwrap_or(true);
                    matrix.push(vec![
                        teks.to_string(),
                        if is_true { "1".into() } else { "0".into() },
                        if is_true { "0".into() } else { "1".into() },
                    ]);
                }
            }
            if matrix.len() == 1 {
                matrix.push(vec![
                    "Pernyataan sesuai materi stimulus.".into(),
                    "1".into(),
                    "0".into(),
                ]);
            }
            jawaban_json = serde_json::to_string(&json!({
                "model": "2",
                "type": "2",
                "jawaban": matrix
            }))
            .unwrap_or_else(|_| "{}".into());
        }
        "jodohkan" | "menjodohkan" => {
            jenis = 3;
            sub_tipe = Some("jodohkan".to_string());
            let pairs: Vec<(String, String)> = item
                .get("pasangan_jodohkan")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            let l = p.get("kiri").and_then(|v| v.as_str())?.trim();
                            let r = p.get("kanan").and_then(|v| v.as_str())?.trim();
                            if l.is_empty() || r.is_empty() {
                                None
                            } else {
                                Some((l.to_string(), r.to_string()))
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut header = vec!["#".to_string()];
            for (_, r) in &pairs {
                header.push(r.clone());
            }
            let mut matrix = vec![header];
            for (idx, (l, _)) in pairs.iter().enumerate() {
                let mut row = vec![l.clone()];
                for ci in 0..pairs.len() {
                    row.push(if ci == idx { "1".into() } else { "0".into() });
                }
                matrix.push(row);
            }
            if pairs.is_empty() {
                matrix = vec![
                    vec!["#".into(), "Pasangan A".into(), "Pasangan B".into()],
                    vec!["Premis 1".into(), "1".into(), "0".into()],
                    vec!["Premis 2".into(), "0".into(), "1".into()],
                ];
            }
            jawaban_json = serde_json::to_string(&json!({
                "model": "1",
                "type": "1",
                "jawaban": matrix
            }))
            .unwrap_or_else(|_| "{}".into());
        }
        "isian" | "isian_singkat" => {
            jenis = 4;
            let ans = item
                .get("kunci_isian")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("kunci").and_then(|v| v.as_str()))
                .unwrap_or("")
                .trim()
                .to_string();
            jawaban_json = ans;
        }
        _ => {
            jenis = 5;
            let ans = item
                .get("kunci_esai")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("kunci").and_then(|v| v.as_str()))
                .unwrap_or("")
                .trim();
            jawaban_json = wrap_p_html(ans);
        }
    }

    Some(NormalizedDraftRow {
        jenis,
        sub_tipe,
        level_kognitif,
        stimulus_html: stimulus,
        soal_html,
        opsi_a,
        opsi_b,
        opsi_c,
        opsi_d,
        opsi_e,
        jawaban_json,
        rubrik_penilaian,
        penjelasan_kunci,
        saran_skor_maks,
    })
}

fn question_generator_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "tipe": {
                            "type": "string",
                            "enum": ["pg", "pg_kompleks", "jodohkan", "benar_salah", "isian", "esai"]
                        },
                        "level_kognitif": { "type": "string" },
                        "stimulus": { "type": "string" },
                        "pertanyaan": { "type": "string" },
                        "opsi": {
                            "type": "array",
                            "items": { "type": "string" }
                        },
                        "kunci_pg": { "type": "string" },
                        "kunci_kompleks": {
                            "type": "array",
                            "items": { "type": "string" }
                        },
                        "pernyataan_bs": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "teks": { "type": "string" },
                                    "benar": { "type": "boolean" }
                                },
                                "required": ["teks", "benar"]
                            }
                        },
                        "pasangan_jodohkan": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "kiri": { "type": "string" },
                                    "kanan": { "type": "string" }
                                },
                                "required": ["kiri", "kanan"]
                            }
                        },
                        "kunci_isian": { "type": "string" },
                        "kunci_esai": { "type": "string" },
                        "rubrik_penilaian": { "type": "string" },
                        "penjelasan_kunci": { "type": "string" },
                        "saran_skor_maks": { "type": "number" }
                    },
                    "required": ["tipe", "pertanyaan", "penjelasan_kunci", "saran_skor_maks"]
                }
            }
        },
        "required": ["items"]
    })
}

/// Menghasilkan butir soal via LLM dan menyimpannya HANYA ke tabel staging `ai_question_drafts` (`pending_review`).
/// WAJIB persetujuan guru sebelum masuk ke `cbt_soal`!
pub async fn generate_drafts_for_bank(
    state: &AppState,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    req: &GenerateAiQuestionsRequest,
) -> AppResult<Vec<AiQuestionDraftItem>> {
    let (_mapel_id, _targets) =
        verify_bank_write_access(&state.db, role, user_id, username, id_bank).await?;

    let total_requested: u16 = req.jml_pg as u16
        + req.jml_kompleks as u16
        + req.jml_jodohkan as u16
        + req.jml_benar_salah as u16
        + req.jml_isian as u16
        + req.jml_esai as u16;
    if total_requested == 0 {
        return Err(AppError::BadRequest(
            "Tentukan minimal 1 butir soal untuk digenerate AI.".into(),
        ));
    }
    if total_requested > 25 {
        return Err(AppError::BadRequest(
            "Maksimal 25 butir soal per batch generasi AI agar kualitas soal terjaga.".into(),
        ));
    }

    let bank_row = sqlx::query(
        "SELECT b.bank_kode, b.bank_level, b.opsi, COALESCE(m.nama_mapel, '-') AS nama_mapel
         FROM cbt_bank_soal b
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE b.id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    let bank_level = get_str(&bank_row, "bank_level");
    let nama_mapel = get_str(&bank_row, "nama_mapel");
    let bank_opsi = get_i32(&bank_row, "opsi").clamp(3, 5);

    let tp_desc = if let Some(tp_id) = req.id_tp_kurmer.filter(|&v| v > 0) {
        sqlx::query(
            "SELECT kode_tp, deskripsi_tp, fase FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ? LIMIT 1",
        )
        .bind(tp_id)
        .fetch_optional(&state.db)
        .await?
        .map(|r| {
            format!(
                "{} (Fase {}): {}",
                get_str(&r, "kode_tp"),
                get_str(&r, "fase"),
                get_str(&r, "deskripsi_tp")
            )
        })
        .unwrap_or_else(|| "Belum dipilih (sesuaikan dengan materi stimulus)".into())
    } else {
        "Belum dipilih (sesuaikan dengan materi stimulus)".into()
    };

    let cognitive = if req.level_kognitif.trim().is_empty() {
        "MOTS_C3"
    } else {
        req.level_kognitif.trim()
    };

    let system_prompt = "Anda adalah pakar penyusun soal asesmen Kurikulum Merdeka SMA/SMK Indonesia. \
        Susun soal berbahasa Indonesia baku yang kontekstual, bebas bias, jelas, akurat secara ilmiah, \
        serta memiliki kunci jawaban dan rubrik penskoran yang terukur. \
        Untuk rumus matematika/fisika/kimia gunakan simbol Unicode atau HTML sederhana (<sup>, <sub>, atau MathML <math>) dan JANGAN menulis sintaks LaTeX mentah ($...$ atau \\frac). \
        Kembalikan HANYA JSON sesuai skema.";

    let user_prompt = format!(
        "Mata Pelajaran: {nama_mapel}\n\
         Tingkat / Kelas: {bank_level}\n\
         Tujuan Pembelajaran (TP): {tp_desc}\n\
         Target Level Kognitif: {cognitive}\n\
         Jumlah Opsi Pilihan Ganda: {bank_opsi} opsi\n\n\
         Komposisi Soal yang Diminta:\n\
         - Pilihan Ganda (tipe='pg'): {} butir (isi array 'opsi' tepat {bank_opsi} item TANPA awalan 'A.', 'B.', dst., lalu pastikan 'kunci_pg' persis menunjuk huruf A..E yang nilainya sama dengan hasil akhir pada 'penjelasan_kunci')\n\
         - Pilihan Ganda Kompleks (tipe='pg_kompleks'): {} butir (isi 'opsi' 4-5 item TANPA awalan huruf dan 'kunci_kompleks' minimal 2 huruf kecil mis. ['a','c'])\n\
         - Menjodohkan (tipe='jodohkan'): {} butir (isi 'pasangan_jodohkan' 3-4 pasangan kiri-kanan)\n\
         - Benar/Salah Majemuk (tipe='benar_salah'): {} butir (isi 'pernyataan_bs' 3-4 pernyataan dengan boolean 'benar')\n\
         - Isian Singkat (tipe='isian'): {} butir (isi 'kunci_isian'; pisahkan sinonim sah dengan '|')\n\
         - Esai / Uraian (tipe='esai'): {} butir (WAJIB isi 'kunci_esai', 'rubrik_penilaian' bertahap lengkap dengan pembobotan poin, dan 'saran_skor_maks')\n\n\
         Materi / Teks Stimulus Guru:\n{}\n",
        req.jml_pg,
        req.jml_kompleks,
        req.jml_jodohkan,
        req.jml_benar_salah,
        req.jml_isian,
        req.jml_esai,
        req.materi_stimulus.trim()
    );

    let schema = question_generator_schema();
    let model = state.config.ai_model_generator.clone();
    let raw_json = call_structured_llm(
        state,
        &model,
        system_prompt,
        &user_prompt,
        &schema,
        "cbt_kurmer_question_batch",
    )
    .await?;

    let items_arr = raw_json
        .get("items")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            AppError::Internal("AI tidak mengembalikan array 'items' pada respon JSON.".into())
        })?;

    let normalized: Vec<NormalizedDraftRow> = items_arr
        .iter()
        .filter_map(|it| normalize_ai_generated_item(it, cognitive, bank_opsi))
        .collect();
    if normalized.is_empty() {
        return Err(AppError::Internal(
            "AI tidak menghasilkan butir soal yang valid untuk disimpan ke staging.".into(),
        ));
    }

    let batch_uid = Uuid::new_v4().to_string();
    let tp_opt = req.id_tp_kurmer.filter(|&v| v > 0);
    let mut tx = state.db.begin().await?;
    let mut inserted_ids = Vec::with_capacity(normalized.len());

    for row in &normalized {
        let res = sqlx::query(
            "INSERT INTO ai_question_drafts
             (batch_uid, bank_id, id_tp_kurmer, created_by_user, jenis, sub_tipe, level_kognitif,
              stimulus_html, soal_html, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e, jawaban_json,
              rubrik_penilaian, penjelasan_kunci, saran_skor_maks, ai_provider, ai_model, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending_review')",
        )
        .bind(&batch_uid)
        .bind(id_bank)
        .bind(tp_opt)
        .bind(user_id)
        .bind(row.jenis)
        .bind(&row.sub_tipe)
        .bind(&row.level_kognitif)
        .bind(&row.stimulus_html)
        .bind(&row.soal_html)
        .bind(&row.opsi_a)
        .bind(&row.opsi_b)
        .bind(&row.opsi_c)
        .bind(&row.opsi_d)
        .bind(&row.opsi_e)
        .bind(&row.jawaban_json)
        .bind(&row.rubrik_penilaian)
        .bind(&row.penjelasan_kunci)
        .bind(row.saran_skor_maks)
        .bind(&state.config.ai_provider)
        .bind(&model)
        .execute(&mut *tx)
        .await?;
        inserted_ids.push(res.last_insert_id() as i64);
    }
    tx.commit().await?;

    let all = fetch_drafts_by_bank(&state.db, id_bank).await?;
    Ok(all
        .into_iter()
        .filter(|d| inserted_ids.contains(&d.id_draft))
        .collect())
}

/// Menghasilkan 1 draf soal langsung untuk form editor `/cbtbanksoal/buatsoal/:id_bank`.
/// TIDAK menulis ke `cbt_soal` maupun `ai_question_drafts`; soal baru tersimpan saat guru menekan 'Simpan Soal'.
pub async fn generate_single_preview_for_editor(
    state: &AppState,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    req: &GenerateAiQuestionsRequest,
) -> AppResult<AiQuestionDraftItem> {
    let (_mapel_id, _targets) =
        verify_bank_write_access(&state.db, role, user_id, username, id_bank).await?;

    let total_requested: u16 = req.jml_pg as u16
        + req.jml_kompleks as u16
        + req.jml_jodohkan as u16
        + req.jml_benar_salah as u16
        + req.jml_isian as u16
        + req.jml_esai as u16;
    if total_requested != 1 {
        return Err(AppError::BadRequest(
            "Asisten editor membuat tepat 1 butir soal sesuai jenis tab yang sedang dibuka.".into(),
        ));
    }

    let bank_row = sqlx::query(
        "SELECT b.bank_kode, b.bank_level, b.opsi, COALESCE(m.nama_mapel, '-') AS nama_mapel
         FROM cbt_bank_soal b
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE b.id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    let bank_level = get_str(&bank_row, "bank_level");
    let nama_mapel = get_str(&bank_row, "nama_mapel");
    let bank_opsi = get_i32(&bank_row, "opsi").clamp(3, 5);

    let (tp_kode, tp_desc) = if let Some(tp_id) = req.id_tp_kurmer.filter(|&v| v > 0) {
        sqlx::query(
            "SELECT kode_tp, deskripsi_tp, fase FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ? LIMIT 1",
        )
        .bind(tp_id)
        .fetch_optional(&state.db)
        .await?
        .map(|r| {
            let k = get_str(&r, "kode_tp");
            let d = format!("{k} (Fase {}): {}", get_str(&r, "fase"), get_str(&r, "deskripsi_tp"));
            (Some(k), d)
        })
        .unwrap_or((None, "Belum dipilih (sesuaikan dengan materi stimulus)".into()))
    } else {
        (None, "Belum dipilih (sesuaikan dengan materi stimulus)".into())
    };

    let cognitive = if req.level_kognitif.trim().is_empty() {
        "MOTS_C3"
    } else {
        req.level_kognitif.trim()
    };

    let tipe_instruction = if req.jml_pg == 1 {
        format!(
            "Tipe WAJIB: Pilihan Ganda (tipe='pg') — tepat 1 butir. Isi array 'opsi' tepat {bank_opsi} item TANPA awalan 'A.', 'B.', dst., dan pastikan 'kunci_pg' persis menunjuk huruf A..E yang nilainya cocok dengan hasil akhir pada 'penjelasan_kunci'."
        )
    } else if req.jml_kompleks == 1 {
        "Tipe WAJIB: Pilihan Ganda Kompleks (tipe='pg_kompleks') — tepat 1 butir. Isi 'opsi' 4–5 item TANPA awalan huruf dan 'kunci_kompleks' minimal 2 huruf kecil mis. ['a','c'].".into()
    } else if req.jml_benar_salah == 1 {
        "Tipe WAJIB: Benar/Salah Majemuk (tipe='benar_salah') — tepat 1 butir. Isi 'pernyataan_bs' 3–4 pernyataan kontekstual dengan boolean 'benar'.".into()
    } else if req.jml_jodohkan == 1 {
        "Tipe WAJIB: Menjodohkan (tipe='jodohkan') — tepat 1 butir. Isi 'pasangan_jodohkan' 3–4 pasangan kiri-kanan yang jelas dan unik.".into()
    } else if req.jml_isian == 1 {
        "Tipe WAJIB: Isian Singkat (tipe='isian') — tepat 1 butir. Isi 'kunci_isian' ringkas; pisahkan variasi sinonim yang sah dengan '|'.".into()
    } else {
        "Tipe WAJIB: Esai / Uraian (tipe='esai') — tepat 1 butir. WAJIB isi 'kunci_esai', 'rubrik_penilaian' bertahap dengan pembobotan poin yang jelas, dan 'saran_skor_maks'.".into()
    };

    let system_prompt = "Anda adalah pakar penyusun soal asesmen Kurikulum Merdeka SMA/SMK Indonesia. \
        Susun tepat 1 butir soal berbahasa Indonesia baku yang kontekstual, akurat secara ilmiah, \
        lengkap dengan kunci jawaban yang konsisten dengan pembahasan, serta rubrik terukur bila esai. \
        Untuk rumus matematika/fisika/kimia gunakan simbol Unicode atau HTML sederhana (<sup>, <sub>, atau MathML <math>) dan JANGAN menulis sintaks LaTeX mentah ($...$ atau \\frac). \
        Kembalikan HANYA JSON sesuai skema.";

    let user_prompt = format!(
        "Mata Pelajaran: {nama_mapel}\n\
         Tingkat / Kelas: {bank_level}\n\
         Tujuan Pembelajaran (TP): {tp_desc}\n\
         Target Level Kognitif: {cognitive}\n\
         {tipe_instruction}\n\n\
         Materi / Topik / Stimulus Guru:\n{}\n",
        req.materi_stimulus.trim()
    );

    let schema = question_generator_schema();
    let model = state.config.ai_model_generator.clone();
    let raw_json = call_structured_llm(
        state,
        &model,
        system_prompt,
        &user_prompt,
        &schema,
        "cbt_kurmer_single_question",
    )
    .await?;

    let first_item = raw_json
        .get("items")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| {
            AppError::BadRequest("AI tidak mengembalikan butir soal pada respon JSON.".into())
        })?;

    let row = normalize_ai_generated_item(first_item, cognitive, bank_opsi).ok_or_else(|| {
        AppError::BadRequest("Butir soal yang dihasilkan AI tidak lengkap.".into())
    })?;

    Ok(AiQuestionDraftItem {
        id_draft: 0,
        batch_uid: Uuid::new_v4().to_string(),
        bank_id: id_bank,
        id_tp_kurmer: req.id_tp_kurmer.filter(|&v| v > 0),
        kode_tp: tp_kode,
        jenis: row.jenis,
        sub_tipe: row.sub_tipe,
        level_kognitif: row.level_kognitif,
        stimulus_html: row.stimulus_html,
        soal_html: row.soal_html,
        opsi_a: row.opsi_a,
        opsi_b: row.opsi_b,
        opsi_c: row.opsi_c,
        opsi_d: row.opsi_d,
        opsi_e: row.opsi_e,
        jawaban_json: row.jawaban_json,
        rubrik_penilaian: row.rubrik_penilaian,
        penjelasan_kunci: row.penjelasan_kunci,
        saran_skor_maks: row.saran_skor_maks,
        ai_provider: state.config.ai_provider.clone(),
        ai_model: model,
        status: "editor_preview".into(),
        approved_soal_id: None,
        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    })
}

pub async fn fetch_drafts_by_bank(
    pool: &MySqlPool,
    id_bank: i32,
) -> AppResult<Vec<AiQuestionDraftItem>> {
    let rows = sqlx::query(
        "SELECT d.id_draft, d.batch_uid, d.bank_id, d.id_tp_kurmer, tp.kode_tp,
                d.jenis, d.sub_tipe, d.level_kognitif, d.stimulus_html, d.soal_html,
                COALESCE(d.opsi_a, '') AS opsi_a, COALESCE(d.opsi_b, '') AS opsi_b,
                COALESCE(d.opsi_c, '') AS opsi_c, COALESCE(d.opsi_d, '') AS opsi_d,
                COALESCE(d.opsi_e, '') AS opsi_e, COALESCE(d.jawaban_json, '') AS jawaban_json,
                d.rubrik_penilaian, d.penjelasan_kunci,
                CAST(d.saran_skor_maks AS DOUBLE) AS saran_skor_maks,
                d.ai_provider, d.ai_model, d.status, d.approved_soal_id,
                DATE_FORMAT(d.created_at, '%Y-%m-%d %H:%i:%s') AS created_at
         FROM ai_question_drafts d
         LEFT JOIN kurmer_tujuan_pembelajaran tp ON tp.id_tp_kurmer = d.id_tp_kurmer
         WHERE d.bank_id = ?
         ORDER BY FIELD(d.status, 'pending_review', 'approved', 'rejected'), d.id_draft DESC
         LIMIT 200",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| AiQuestionDraftItem {
            id_draft: get_i64(&r, "id_draft"),
            batch_uid: get_str(&r, "batch_uid"),
            bank_id: get_i32(&r, "bank_id"),
            id_tp_kurmer: get_opt_i32(&r, "id_tp_kurmer"),
            kode_tp: get_opt_str(&r, "kode_tp"),
            jenis: get_i32(&r, "jenis"),
            sub_tipe: get_opt_str(&r, "sub_tipe"),
            level_kognitif: get_str(&r, "level_kognitif"),
            stimulus_html: get_opt_str(&r, "stimulus_html"),
            soal_html: get_str(&r, "soal_html"),
            opsi_a: get_str(&r, "opsi_a"),
            opsi_b: get_str(&r, "opsi_b"),
            opsi_c: get_str(&r, "opsi_c"),
            opsi_d: get_str(&r, "opsi_d"),
            opsi_e: get_str(&r, "opsi_e"),
            jawaban_json: get_str(&r, "jawaban_json"),
            rubrik_penilaian: get_opt_str(&r, "rubrik_penilaian"),
            penjelasan_kunci: get_opt_str(&r, "penjelasan_kunci"),
            saran_skor_maks: get_f64(&r, "saran_skor_maks"),
            ai_provider: get_str(&r, "ai_provider"),
            ai_model: get_str(&r, "ai_model"),
            status: get_str(&r, "status"),
            approved_soal_id: get_opt_i32(&r, "approved_soal_id"),
            created_at: get_str(&r, "created_at"),
        })
        .collect())
}

pub async fn get_bank_drafts_payload(
    state: &AppState,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
) -> AppResult<AiBankDraftsPayload> {
    let (mapel_id, _targets) =
        verify_bank_write_access(&state.db, role, user_id, username, id_bank).await?;
    let status = get_ai_provider_status(state).await?;
    let tp_payload = list_tp_kurmer(
        &state.db,
        role,
        user_id,
        username,
        if mapel_id > 0 { Some(mapel_id) } else { None },
        None,
    )
    .await?;
    let drafts = fetch_drafts_by_bank(&state.db, id_bank).await?;
    Ok(AiBankDraftsPayload {
        status,
        tp_options: tp_payload.tp_list,
        drafts,
    })
}

pub async fn update_draft(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_draft: i64,
    req: &UpdateAiDraftRequest,
) -> AppResult<()> {
    let row = sqlx::query(
        "SELECT bank_id, status FROM ai_question_drafts WHERE id_draft = ? LIMIT 1",
    )
    .bind(id_draft)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Draft soal AI tidak ditemukan.".into()))?;
    let bank_id = get_i32(&row, "bank_id");
    let _ = verify_bank_write_access(pool, role, user_id, username, bank_id).await?;
    if get_str(&row, "status") != "pending_review" {
        return Err(AppError::Conflict(
            "Hanya draft berstatus pending_review yang dapat diubah.".into(),
        ));
    }

    let lk = req
        .level_kognitif
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("MOTS_C3");
    let skor = req.saran_skor_maks.clamp(0.1, 100.0);

    sqlx::query(
        "UPDATE ai_question_drafts
         SET id_tp_kurmer = ?, level_kognitif = ?, soal_html = ?,
             opsi_a = ?, opsi_b = ?, opsi_c = ?, opsi_d = ?, opsi_e = ?,
             jawaban_json = ?, rubrik_penilaian = ?, penjelasan_kunci = ?, saran_skor_maks = ?
         WHERE id_draft = ?",
    )
    .bind(req.id_tp_kurmer.filter(|&v| v > 0))
    .bind(lk)
    .bind(req.soal_html.trim())
    .bind(&req.opsi_a)
    .bind(&req.opsi_b)
    .bind(&req.opsi_c)
    .bind(&req.opsi_d)
    .bind(&req.opsi_e)
    .bind(&req.jawaban_json)
    .bind(req.rubrik_penilaian.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.penjelasan_kunci.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(skor)
    .bind(id_draft)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn delete_draft(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_draft: i64,
) -> AppResult<()> {
    let row = sqlx::query("SELECT bank_id FROM ai_question_drafts WHERE id_draft = ? LIMIT 1")
        .bind(id_draft)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Draft soal AI tidak ditemukan.".into()))?;
    let bank_id = get_i32(&row, "bank_id");
    let _ = verify_bank_write_access(pool, role, user_id, username, bank_id).await?;
    sqlx::query("DELETE FROM ai_question_drafts WHERE id_draft = ?")
        .bind(id_draft)
        .execute(pool)
        .await?;
    Ok(())
}

/// Menyetujui satu atau seluruh draft `pending_review` dan memindahkannya secara atomik ke `cbt_soal` + `cbt_soal_kurmer_meta`.
pub async fn approve_drafts_to_bank(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    single_draft_id: Option<i64>,
) -> AppResult<ApproveDraftResult> {
    let (mapel_id, _targets) =
        verify_bank_write_access(pool, role, user_id, username, id_bank).await?;

    let mut tx = pool.begin().await?;
    let drafts = if let Some(did) = single_draft_id {
        sqlx::query(
            "SELECT * FROM ai_question_drafts
             WHERE id_draft = ? AND bank_id = ? AND status = 'pending_review'
             FOR UPDATE",
        )
        .bind(did)
        .bind(id_bank)
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query(
            "SELECT * FROM ai_question_drafts
             WHERE bank_id = ? AND status = 'pending_review'
             ORDER BY jenis ASC, id_draft ASC
             FOR UPDATE",
        )
        .bind(id_bank)
        .fetch_all(&mut *tx)
        .await?
    };

    if drafts.is_empty() {
        tx.commit().await?;
        return Err(AppError::BadRequest(
            "Tidak ada draft berstatus pending_review untuk disetujui.".into(),
        ));
    }

    // Hitung nomor_soal terakhir per jenis dalam bank ini
    let max_rows = sqlx::query(
        "SELECT jenis, COALESCE(MAX(nomor_soal), 0) AS max_no
         FROM cbt_soal WHERE bank_id = ? GROUP BY jenis",
    )
    .bind(id_bank)
    .fetch_all(&mut *tx)
    .await?;
    let mut next_no: HashMap<i32, i32> = HashMap::new();
    for mr in max_rows {
        next_no.insert(get_i32(&mr, "jenis"), get_i32(&mr, "max_no"));
    }

    let now_ts = Utc::now().timestamp() as i32;
    let mut created_ids = Vec::with_capacity(drafts.len());

    for d in &drafts {
        let id_draft = get_i64(d, "id_draft");
        let jenis = get_i32(d, "jenis").clamp(1, 5);
        let nomor = {
            let entry = next_no.entry(jenis).or_insert(0);
            *entry += 1;
            *entry
        };

        let res = sqlx::query(
            "INSERT INTO cbt_soal
             (bank_id, mapel_id, jenis, nomor_soal, soal, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e,
              jawaban, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, '', 1, 0, 0)",
        )
        .bind(id_bank)
        .bind(mapel_id)
        .bind(jenis)
        .bind(nomor)
        .bind(get_str(d, "soal_html"))
        .bind(get_str(d, "opsi_a"))
        .bind(get_str(d, "opsi_b"))
        .bind(get_str(d, "opsi_c"))
        .bind(get_str(d, "opsi_d"))
        .bind(get_str(d, "opsi_e"))
        .bind(get_str(d, "jawaban_json"))
        .bind(now_ts)
        .bind(now_ts)
        .execute(&mut *tx)
        .await?;

        let new_soal_id = res.last_insert_id() as i32;
        let sub_tipe = get_opt_str(d, "sub_tipe");
        let scoring_mode = if sub_tipe.as_deref() == Some("benar_salah") {
            "bs_per_row"
        } else {
            "default"
        };
        let skor_maks = get_f64(d, "saran_skor_maks");
        let skor_opt = if skor_maks > 0.0 {
            Some(skor_maks)
        } else {
            None
        };

        sqlx::query(
            "INSERT INTO cbt_soal_kurmer_meta
             (id_soal, id_tp_kurmer, level_kognitif, skor_maksimal, scoring_mode, rubrik_penilaian, penjelasan_kunci, sumber_soal)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'ai_approved')
             ON DUPLICATE KEY UPDATE
               id_tp_kurmer = VALUES(id_tp_kurmer),
               level_kognitif = VALUES(level_kognitif),
               skor_maksimal = VALUES(skor_maksimal),
               scoring_mode = VALUES(scoring_mode),
               rubrik_penilaian = VALUES(rubrik_penilaian),
               penjelasan_kunci = VALUES(penjelasan_kunci),
               sumber_soal = 'ai_approved'",
        )
        .bind(new_soal_id)
        .bind(get_opt_i32(d, "id_tp_kurmer"))
        .bind(get_str(d, "level_kognitif"))
        .bind(skor_opt)
        .bind(scoring_mode)
        .bind(get_opt_str(d, "rubrik_penilaian"))
        .bind(get_opt_str(d, "penjelasan_kunci"))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE ai_question_drafts
             SET status = 'approved', approved_soal_id = ?, reviewed_by_user = ?, reviewed_at = NOW()
             WHERE id_draft = ?",
        )
        .bind(new_soal_id)
        .bind(user_id)
        .bind(id_draft)
        .execute(&mut *tx)
        .await?;

        created_ids.push(new_soal_id);
    }

    tx.commit().await?;
    refresh_bank_soal_status(pool, id_bank).await?;

    Ok(ApproveDraftResult {
        approved_count: created_ids.len(),
        created_soal_ids: created_ids,
    })
}

pub async fn approve_single_draft_by_id(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_draft: i64,
) -> AppResult<ApproveDraftResult> {
    let row = sqlx::query("SELECT bank_id FROM ai_question_drafts WHERE id_draft = ? LIMIT 1")
        .bind(id_draft)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Draft soal AI tidak ditemukan.".into()))?;
    let bank_id = get_i32(&row, "bank_id");
    approve_drafts_to_bank(pool, role, user_id, username, bank_id, Some(id_draft)).await
}

/// Menormalisasi deskripsi TP agar sesuai gaya e-Rapor Kurikulum Merdeka:
/// diawali kata kerja operasional huruf kecil tanpa pengulangan "Peserta didik mampu ...".
fn normalize_tp_description_erapor(raw: &str) -> String {
    let mut s = raw
        .trim()
        .replace('\n', " ")
        .replace('\r', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let prefixes = [
        "peserta didik mampu ",
        "peserta didik dapat ",
        "siswa mampu ",
        "siswa dapat ",
        "murid mampu ",
        "murid dapat ",
    ];
    let low = s.to_ascii_lowercase();
    for p in prefixes {
        if low.starts_with(p) {
            s = s[p.len()..].trim().to_string();
            break;
        }
    }
    let s = s.trim_end_matches('.').trim().to_string();
    let mut chars = s.chars();
    match chars.next() {
        Some(first) if first.is_uppercase() => {
            format!("{}{}", first.to_lowercase(), chars.as_str())
        }
        _ => s,
    }
}

fn derive_tp_prefix(kode_mapel: &str, nama_mapel: &str) -> String {
    let src = if !kode_mapel.trim().is_empty() {
        kode_mapel.trim()
    } else {
        nama_mapel.trim()
    };
    let clean: String = src
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.len() >= 2 {
        clean.chars().take(5).collect()
    } else {
        "TP".to_string()
    }
}

fn build_tp_generator_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "items": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "kode_tp": { "type": "STRING" },
                        "deskripsi_tp": { "type": "STRING" },
                        "kktp_min": { "type": "NUMBER" },
                        "alasan_singkat": { "type": "STRING" }
                    },
                    "required": ["kode_tp", "deskripsi_tp", "kktp_min"]
                }
            }
        },
        "required": ["items"]
    })
}

/// Menghasilkan 1 atau beberapa draf Tujuan Pembelajaran (TP) Kurikulum Merdeka memakai AI.
/// TIDAK menulis langsung ke database — seluruh hasil wajib ditinjau & disimpan oleh guru.
pub async fn generate_ai_tp_drafts(
    state: &AppState,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &GenerateAiTpRequest,
) -> AppResult<Vec<AiTpDraftItem>> {
    if req.id_mapel <= 0 {
        return Err(AppError::BadRequest("Mata pelajaran wajib dipilih.".into()));
    }
    let period = get_active_period(&state.db)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(&state.db, user_id, username).await? else {
            return Err(AppError::Forbidden("Akun guru belum terhubung.".into()));
        };
        let allowed =
            resolve_guru_assigned_mapel_ids(&state.db, gid, period.id_tp, period.id_smt).await?;
        if !allowed.contains(&req.id_mapel) {
            return Err(AppError::Forbidden(
                "Anda hanya dapat membuat draf Tujuan Pembelajaran untuk mata pelajaran yang Anda ampu."
                    .into(),
            ));
        }
    }

    let mapel_row = sqlx::query(
        "SELECT COALESCE(nama_mapel, '') AS nama_mapel, COALESCE(kode, '') AS kode
         FROM master_mapel WHERE id_mapel = ? LIMIT 1",
    )
    .bind(req.id_mapel)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Mata pelajaran tidak ditemukan.".into()))?;
    let nama_mapel = get_str(&mapel_row, "nama_mapel");
    let kode_mapel = get_str(&mapel_row, "kode");
    let fase = req.fase.trim().to_ascii_uppercase();
    let level = req.level_kelas.trim();
    let count = req.jumlah_tp.clamp(1, 12);
    let prefix = derive_tp_prefix(&kode_mapel, &nama_mapel);

    let existing_rows = sqlx::query(
        "SELECT kode_tp, deskripsi_tp
         FROM kurmer_tujuan_pembelajaran
         WHERE id_mapel = ? AND id_tahun = ? AND id_smt = ?
         ORDER BY kode_tp ASC",
    )
    .bind(req.id_mapel)
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_all(&state.db)
    .await?;

    let mut used_codes: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut existing_summary = Vec::new();
    for r in &existing_rows {
        let k = get_str(r, "kode_tp").trim().to_ascii_uppercase();
        let d = get_str(r, "deskripsi_tp");
        used_codes.insert(k.clone());
        if existing_summary.len() < 15 {
            existing_summary.push(format!("- {k}: {d}"));
        }
    }
    let next_num = existing_rows.len() + 1;

    let system_prompt = "Anda adalah pakar perancang Kurikulum Merdeka dan e-Rapor SMA/SMK/SMP Indonesia. \
Tugas Anda merumuskan Tujuan Pembelajaran (TP) yang terukur, jelas, dan langsung siap dipakai pada e-Rapor. \
Aturan ketat:\n\
1. Output WAJIB JSON valid sesuai skema {\"items\": [...]}.\n\
2. Setiap `deskripsi_tp` berupa 1 frasa/kalimat terukur Bahasa Indonesia baku, panjang 50–155 karakter, diawali kata kerja operasional (KKO) huruf kecil (contoh: 'menganalisis...', 'mengevaluasi...', 'menerapkan...', 'merancang...'), TANPA awalan 'Peserta didik mampu' atau 'Siswa dapat', dan TANPA titik di akhir, agar langsung rapi ketika digabung dengan kalimat e-Rapor ('Menunjukkan penguasaan yang baik dalam ...').\n\
3. `kode_tp` unik mengikuti pola {PREFIX}.{FASE}.{NOMOR} (contoh: SEJ.F.1) dan tidak boleh duplikat dengan daftar TP yang sudah ada.\n\
4. `kktp_min` angka realistis antara 70 hingga 80 (umumnya 75).\n\
5. `alasan_singkat` 1 kalimat singkat menjelaskan lingkup materi/level kognitif TP tersebut.";

    let topik = req.topik_atau_cp.trim();
    let topik_ctx = if topik.is_empty() {
        format!(
            "Tidak ada topik khusus yang dimasukkan; pilihkan materi esensial Kurikulum Merdeka untuk mata pelajaran {nama_mapel} Kelas {level} Fase {fase} Semester {}.",
            period.smt
        )
    } else {
        format!("Topik / Materi / Capaian Pembelajaran (CP) dari guru:\n{topik}")
    };
    let existing_ctx = if existing_summary.is_empty() {
        "Belum ada TP tersimpan untuk mapel ini pada semester aktif.".to_string()
    } else {
        format!(
            "TP yang SUDAH ADA (jangan duplikasi kode maupun isi):\n{}",
            existing_summary.join("\n")
        )
    };

    let user_prompt = format!(
        "Buat tepat {count} Tujuan Pembelajaran (TP) Kurikulum Merdeka.\n\
Mata Pelajaran: {nama_mapel} (Kode: {kode_mapel})\n\
Tingkat / Fase: Kelas {level} / Fase {fase}\n\
Tahun Pelajaran / Semester: {} / {}\n\
Saran awalan Kode TP mulai dari: {prefix}.{fase}.{next_num}\n\n\
{topik_ctx}\n\n\
{existing_ctx}",
        period.tahun, period.smt
    );

    let schema = build_tp_generator_schema();
    let model = state.config.ai_model_generator.clone();
    let val = call_structured_llm(
        state,
        &model,
        system_prompt,
        &user_prompt,
        &schema,
        "kurmer_tp_generator",
    )
    .await?;

    let raw_items = val
        .get("items")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            AppError::Internal("Respon AI tidak mengandung array 'items' TP.".into())
        })?;

    let mut out = Vec::with_capacity(raw_items.len());
    let mut seq = next_num;
    for item in raw_items.iter().take(count as usize) {
        let raw_desc = item
            .get("deskripsi_tp")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let deskripsi_tp = normalize_tp_description_erapor(raw_desc);
        if deskripsi_tp.len() < 5 {
            continue;
        }
        let mut kode_tp = item
            .get("kode_tp")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase()
            .chars()
            .take(30)
            .collect::<String>();
        if kode_tp.len() < 2 || used_codes.contains(&kode_tp) {
            loop {
                let candidate = format!("{prefix}.{fase}.{seq}");
                seq += 1;
                if !used_codes.contains(&candidate) {
                    kode_tp = candidate;
                    break;
                }
            }
        }
        used_codes.insert(kode_tp.clone());

        let kktp_min = item
            .get("kktp_min")
            .and_then(|v| v.as_f64())
            .unwrap_or(75.0)
            .clamp(50.0, 100.0)
            .round();
        let alasan_singkat = item
            .get("alasan_singkat")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();

        out.push(AiTpDraftItem {
            kode_tp,
            deskripsi_tp,
            kktp_min,
            alasan_singkat,
        });
    }

    if out.is_empty() {
        return Err(AppError::BadRequest(
            "AI tidak menghasilkan draf TP yang valid. Coba tambahkan topik/materi yang lebih spesifik."
                .into(),
        ));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::normalize_ai_generated_item;
    use serde_json::json;

    #[test]
    fn normalizes_all_question_types_to_legacy_format() {
        let pg = normalize_ai_generated_item(
            &json!({
                "tipe": "pg",
                "pertanyaan": "Ibu kota Indonesia adalah?",
                "opsi": ["A. Jakarta", "B) Bandung", "Surabaya", "Medan", "E. Makassar"],
                "kunci_pg": "a",
                "saran_skor_maks": 2.0
            }),
            "LOTS_C2",
            5,
        )
        .unwrap();
        assert_eq!(pg.jenis, 1);
        assert_eq!(pg.jawaban_json, "A");
        assert_eq!(pg.opsi_a, "<p>Jakarta</p>");
        assert_eq!(pg.opsi_b, "<p>Bandung</p>");
        assert_eq!(pg.opsi_e, "<p>Makassar</p>");

        let pgk = normalize_ai_generated_item(
            &json!({
                "tipe": "pg_kompleks",
                "pertanyaan": "Pilih bilangan prima:",
                "opsi": ["2", "4", "5", "9"],
                "kunci_kompleks": ["a", "c"],
                "saran_skor_maks": 4.0
            }),
            "MOTS_C3",
            5,
        )
        .unwrap();
        assert_eq!(pgk.jenis, 2);
        assert!(pgk.opsi_a.contains("\"a\""));
        assert_eq!(pgk.jawaban_json, "[\"a\",\"c\"]");

        let bs = normalize_ai_generated_item(
            &json!({
                "tipe": "benar_salah",
                "pertanyaan": "Tentukan benar atau salah:",
                "pernyataan_bs": [
                    {"teks": "Air membeku pada 0 C", "benar": true},
                    {"teks": "Matahari terbit dari barat", "benar": false}
                ],
                "saran_skor_maks": 4.0
            }),
            "MOTS_C3",
            5,
        )
        .unwrap();
        assert_eq!(bs.jenis, 3);
        assert_eq!(bs.sub_tipe.as_deref(), Some("benar_salah"));
        assert!(bs.jawaban_json.contains("\"type\":\"2\""));
        assert!(bs.jawaban_json.contains("\"Benar\""));

        let esai = normalize_ai_generated_item(
            &json!({
                "tipe": "esai",
                "pertanyaan": "Jelaskan proses fotosintesis.",
                "kunci_esai": "Tumbuhan mengubah CO2 dan H2O menjadi glukosa dan O2 dengan cahaya.",
                "rubrik_penilaian": "Skor 10 jika menyebutkan bahan baku, cahaya/klorofil, dan produk lengkap.",
                "saran_skor_maks": 10.0
            }),
            "HOTS_C4",
            5,
        )
        .unwrap();
        assert_eq!(esai.jenis, 5);
        assert!(esai.rubrik_penilaian.unwrap().contains("Skor 10"));
    }
}
