use crate::db::auth_repo::get_active_period;
use crate::db::cbt_bank_repo::{get_jadwal_payload, resolve_guru_id_for_user};
use crate::db::cbt_exam_repo::{compute_itemized_scores, ItemizedScoreRow, SoalScoringMeta};
use crate::db::master_repo::{get_datamapel, list_kelas_active};
use crate::db::{get_f64, get_i32, get_i64, get_opt_f64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::UserRole;
use cbt_shared::kurmer_ai::{
    BatchSaveTpRequest, BatchSaveTpResult, RekapTpPayload, SaveItemOverrideRequest,
    SaveTpKurmerRequest, SiswaRekapTpRow, SiswaTpScore, TpColumnSummary, TpKurmerPayload,
    TujuanPembelajaranItem,
};
use cbt_shared::legacy_codec::parse_json_or_php_serialized;
use serde_json::{json, Value};
use sqlx::{MySql, MySqlPool, QueryBuilder};
use std::collections::HashMap;

// === 1. MASTER TUJUAN PEMBELAJARAN (TP) KURIKULUM MERDEKA ===

/// Mengembalikan daftar `id_mapel` yang diampu oleh guru pada periode aktif
/// (gabungan `jabatan_guru.mapel_kelas` dan `cbt_bank_soal.bank_mapel_id` milik guru tersebut).
pub async fn resolve_guru_assigned_mapel_ids(
    pool: &MySqlPool,
    id_guru: i32,
    id_tp: i32,
    id_smt: i32,
) -> AppResult<Vec<i32>> {
    let mut set = std::collections::BTreeSet::<i32>::new();

    let jg_rows = sqlx::query(
        "SELECT COALESCE(mapel_kelas, '') AS mapel_kelas
         FROM jabatan_guru
         WHERE id_guru = ? AND id_tp = ? AND id_smt = ?",
    )
    .bind(id_guru)
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    for r in jg_rows {
        let raw = get_str(&r, "mapel_kelas");
        if let Some(val) = parse_json_or_php_serialized(&raw) {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(mid) = item.get("id_mapel").and_then(|v| {
                        v.as_i64()
                            .map(|n| n as i32)
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i32>().ok()))
                    }) {
                        if mid > 0 {
                            set.insert(mid);
                        }
                    }
                }
            }
        }
    }

    let bank_rows = sqlx::query(
        "SELECT DISTINCT bank_mapel_id
         FROM cbt_bank_soal
         WHERE bank_guru_id = ? AND id_tp = ? AND id_smt = ?
           AND bank_mapel_id IS NOT NULL AND bank_mapel_id > 0",
    )
    .bind(id_guru)
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    for r in bank_rows {
        if let Some(mid) = get_opt_i32(&r, "bank_mapel_id") {
            if mid > 0 {
                set.insert(mid);
            }
        }
    }

    Ok(set.into_iter().collect())
}

async fn resolve_allowed_mapels_for_actor(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_tp: i32,
    id_smt: i32,
) -> AppResult<Option<Vec<i32>>> {
    if role != UserRole::Guru {
        return Ok(None);
    }
    let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
        return Ok(Some(vec![]));
    };
    let ids = resolve_guru_assigned_mapel_ids(pool, gid, id_tp, id_smt).await?;
    Ok(Some(ids))
}

pub async fn list_tp_kurmer(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_mapel: Option<i32>,
    level_kelas: Option<&str>,
) -> AppResult<TpKurmerPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let mf = id_mapel.unwrap_or(0);
    let lf = level_kelas.unwrap_or("").trim();

    let allowed =
        resolve_allowed_mapels_for_actor(pool, role, user_id, username, period.id_tp, period.id_smt)
            .await?;

    let mut mapel_list = get_datamapel(pool).await?.mapel_list;
    if let Some(ref allowed_ids) = allowed {
        mapel_list.retain(|m| allowed_ids.contains(&m.id_mapel));
        if allowed_ids.is_empty() || (mf > 0 && !allowed_ids.contains(&mf)) {
            return Ok(TpKurmerPayload {
                tp_list: vec![],
                mapel_list,
            });
        }
    }

    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT tp.id_tp_kurmer, tp.id_mapel, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                tp.level_kelas, tp.fase, tp.id_tahun, tp.id_smt, tp.kode_tp, tp.deskripsi_tp,
                CAST(tp.kktp_min AS DOUBLE) AS kktp_min, tp.aktif,
                (SELECT COUNT(*) FROM cbt_soal_kurmer_meta sm WHERE sm.id_tp_kurmer = tp.id_tp_kurmer) AS jml_soal
         FROM kurmer_tujuan_pembelajaran tp
         LEFT JOIN master_mapel m ON m.id_mapel = tp.id_mapel
         WHERE tp.id_tahun = ",
    );
    qb.push_bind(period.id_tp);
    qb.push(" AND tp.id_smt = ");
    qb.push_bind(period.id_smt);
    if mf > 0 {
        qb.push(" AND tp.id_mapel = ");
        qb.push_bind(mf);
    } else if let Some(ref allowed_ids) = allowed {
        qb.push(" AND tp.id_mapel IN (");
        let mut sep = qb.separated(", ");
        for mid in allowed_ids {
            sep.push_bind(*mid);
        }
        qb.push(")");
    }
    if !lf.is_empty() {
        qb.push(" AND tp.level_kelas = ");
        qb.push_bind(lf);
    }
    qb.push(" ORDER BY m.nama_mapel ASC, tp.level_kelas ASC, tp.kode_tp ASC");

    let rows = qb.build().fetch_all(pool).await?;

    let tp_list = rows
        .into_iter()
        .map(|r| TujuanPembelajaranItem {
            id_tp_kurmer: get_i32(&r, "id_tp_kurmer"),
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            level_kelas: get_str(&r, "level_kelas"),
            fase: get_str(&r, "fase"),
            id_tahun: get_i32(&r, "id_tahun"),
            id_smt: get_i32(&r, "id_smt"),
            kode_tp: get_str(&r, "kode_tp"),
            deskripsi_tp: get_str(&r, "deskripsi_tp"),
            kktp_min: get_f64(&r, "kktp_min"),
            aktif: get_i32(&r, "aktif") != 0,
            jumlah_soal: get_i64(&r, "jml_soal"),
        })
        .collect();

    Ok(TpKurmerPayload {
        tp_list,
        mapel_list,
    })
}

pub async fn save_tp_kurmer(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveTpKurmerRequest,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    if req.id_mapel <= 0 {
        return Err(AppError::BadRequest("Mata pelajaran wajib dipilih.".into()));
    }
    let allowed =
        resolve_allowed_mapels_for_actor(pool, role, user_id, username, period.id_tp, period.id_smt)
            .await?;
    if let Some(ref allowed_ids) = allowed {
        if !allowed_ids.contains(&req.id_mapel) {
            return Err(AppError::Forbidden(
                "Anda hanya dapat mengelola Tujuan Pembelajaran untuk mata pelajaran yang Anda ampu."
                    .into(),
            ));
        }
    }
    let kktp = req.kktp_min.unwrap_or(75.0).clamp(0.0, 100.0);
    let aktif = if req.aktif.unwrap_or(true) { 1i8 } else { 0i8 };
    let kode = req.kode_tp.trim().to_ascii_uppercase();

    if let Some(id) = req.id_tp_kurmer.filter(|&x| x > 0) {
        if let Some(ref allowed_ids) = allowed {
            let existing: Option<(i32,)> = sqlx::query_as(
                "SELECT id_mapel FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ? LIMIT 1",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            let Some((existing_mapel,)) = existing else {
                return Err(AppError::NotFound("Tujuan Pembelajaran tidak ditemukan.".into()));
            };
            if !allowed_ids.contains(&existing_mapel) {
                return Err(AppError::Forbidden(
                    "Anda tidak berhak mengubah Tujuan Pembelajaran milik mata pelajaran lain."
                        .into(),
                ));
            }
        }
        let dup: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM kurmer_tujuan_pembelajaran
             WHERE id_mapel = ? AND id_tahun = ? AND id_smt = ? AND kode_tp = ? AND id_tp_kurmer <> ?",
        )
        .bind(req.id_mapel)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(&kode)
        .bind(id)
        .fetch_one(pool)
        .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Kode TP '{kode}' sudah terdaftar pada mata pelajaran dan periode ini."
            )));
        }
        sqlx::query(
            "UPDATE kurmer_tujuan_pembelajaran
             SET id_mapel = ?, level_kelas = ?, fase = ?, kode_tp = ?, deskripsi_tp = ?,
                 kktp_min = ?, aktif = ?
             WHERE id_tp_kurmer = ?",
        )
        .bind(req.id_mapel)
        .bind(req.level_kelas.trim())
        .bind(req.fase.trim().to_ascii_uppercase())
        .bind(&kode)
        .bind(req.deskripsi_tp.trim())
        .bind(kktp)
        .bind(aktif)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let dup: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM kurmer_tujuan_pembelajaran
             WHERE id_mapel = ? AND id_tahun = ? AND id_smt = ? AND kode_tp = ?",
        )
        .bind(req.id_mapel)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(&kode)
        .fetch_one(pool)
        .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Kode TP '{kode}' sudah terdaftar pada mata pelajaran dan periode ini."
            )));
        }
        let res = sqlx::query(
            "INSERT INTO kurmer_tujuan_pembelajaran
             (id_mapel, level_kelas, fase, id_tahun, id_smt, kode_tp, deskripsi_tp, kktp_min, aktif, created_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.id_mapel)
        .bind(req.level_kelas.trim())
        .bind(req.fase.trim().to_ascii_uppercase())
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(&kode)
        .bind(req.deskripsi_tp.trim())
        .bind(kktp)
        .bind(aktif)
        .bind(user_id as i32)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_tp_kurmer(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_tp_kurmer: i32,
) -> AppResult<()> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    if let Some(allowed_ids) =
        resolve_allowed_mapels_for_actor(pool, role, user_id, username, period.id_tp, period.id_smt)
            .await?
    {
        let existing: Option<(i32,)> = sqlx::query_as(
            "SELECT id_mapel FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ? LIMIT 1",
        )
        .bind(id_tp_kurmer)
        .fetch_optional(pool)
        .await?;
        let Some((existing_mapel,)) = existing else {
            return Err(AppError::NotFound("Tujuan Pembelajaran tidak ditemukan.".into()));
        };
        if !allowed_ids.contains(&existing_mapel) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak menghapus Tujuan Pembelajaran milik mata pelajaran lain.".into(),
            ));
        }
    }

    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE cbt_soal_kurmer_meta SET id_tp_kurmer = NULL WHERE id_tp_kurmer = ?")
        .bind(id_tp_kurmer)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE cbt_jawaban_koreksi_detail SET id_tp_kurmer = NULL WHERE id_tp_kurmer = ?")
        .bind(id_tp_kurmer)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ?")
        .bind(id_tp_kurmer)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn save_tp_kurmer_batch(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &BatchSaveTpRequest,
) -> AppResult<BatchSaveTpResult> {
    if req.items.is_empty() {
        return Err(AppError::BadRequest(
            "Pilih minimal 1 Tujuan Pembelajaran untuk disimpan.".into(),
        ));
    }
    if req.items.len() > 25 {
        return Err(AppError::BadRequest(
            "Maksimal 25 Tujuan Pembelajaran dalam satu kali simpan paket.".into(),
        ));
    }

    let mut created_ids = Vec::new();
    let mut skipped_duplicates = Vec::new();

    for item in &req.items {
        match save_tp_kurmer(pool, role, user_id, username, item).await {
            Ok(id) => created_ids.push(id),
            Err(AppError::Conflict(_)) => {
                skipped_duplicates.push(item.kode_tp.trim().to_ascii_uppercase());
            }
            Err(other) => return Err(other),
        }
    }

    Ok(BatchSaveTpResult {
        saved_count: created_ids.len(),
        skipped_duplicates,
        created_ids,
    })
}

// === 2. META SOAL KURIKULUM MERDEKA (`cbt_soal_kurmer_meta`) ===

pub async fn load_soal_meta_map(
    pool: &MySqlPool,
    id_bank: i32,
) -> AppResult<HashMap<i32, SoalScoringMeta>> {
    let rows = sqlx::query(
        "SELECT m.id_soal, m.id_tp_kurmer, CAST(m.skor_maksimal AS DOUBLE) AS skor_maksimal,
                COALESCE(m.scoring_mode, 'default') AS scoring_mode, m.rubrik_penilaian
         FROM cbt_soal_kurmer_meta m
         INNER JOIN cbt_soal s ON s.id_soal = m.id_soal
         WHERE s.bank_id = ?",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    let mut map = HashMap::with_capacity(rows.len());
    for r in rows {
        map.insert(
            get_i32(&r, "id_soal"),
            SoalScoringMeta {
                id_tp_kurmer: get_opt_i32(&r, "id_tp_kurmer"),
                skor_maksimal: get_opt_f64(&r, "skor_maksimal"),
                scoring_mode: get_str(&r, "scoring_mode"),
                rubrik_penilaian: get_opt_str(&r, "rubrik_penilaian"),
            },
        );
    }
    Ok(map)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_soal_kurmer_meta(
    pool: &MySqlPool,
    id_soal: i32,
    id_tp_kurmer: Option<i32>,
    level_kognitif: Option<&str>,
    skor_maksimal: Option<f64>,
    scoring_mode: Option<&str>,
    rubrik_penilaian: Option<&str>,
    penjelasan_kunci: Option<&str>,
    sumber_soal: Option<&str>,
) -> AppResult<()> {
    let lk = level_kognitif
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("MOTS");
    let sm = scoring_mode
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");
    let src = sumber_soal
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("manual");
    let tp = id_tp_kurmer.filter(|&v| v > 0);
    let max_s = skor_maksimal.filter(|&v| v > 0.0);

    sqlx::query(
        "INSERT INTO cbt_soal_kurmer_meta
         (id_soal, id_tp_kurmer, level_kognitif, skor_maksimal, scoring_mode, rubrik_penilaian, penjelasan_kunci, sumber_soal)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE
           id_tp_kurmer = VALUES(id_tp_kurmer),
           level_kognitif = VALUES(level_kognitif),
           skor_maksimal = VALUES(skor_maksimal),
           scoring_mode = VALUES(scoring_mode),
           rubrik_penilaian = VALUES(rubrik_penilaian),
           penjelasan_kunci = VALUES(penjelasan_kunci)",
    )
    .bind(id_soal)
    .bind(tp)
    .bind(lk)
    .bind(max_s)
    .bind(sm)
    .bind(rubrik_penilaian)
    .bind(penjelasan_kunci)
    .bind(src)
    .execute(pool)
    .await?;
    Ok(())
}

// === 3. RINCIAN KOREKSI PER BUTIR, TEACHER OVERRIDE & ANTREAN AI GRADING ===

pub async fn persist_itemized_scores(
    pool: &MySqlPool,
    id_cbt_siswa: i32,
    id_jadwal: i32,
    id_siswa: i32,
    items: &[ItemizedScoreRow],
) -> AppResult<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for it in items {
        if it.id_soal <= 0 {
            continue;
        }
        // Jangan pernah menimpa skor final dari Teacher Manual Override atau hasil AI Esai yang sudah ada!
        sqlx::query(
            "INSERT INTO cbt_jawaban_koreksi_detail
             (id_cbt_siswa, id_jadwal, id_siswa, id_soal, jenis, id_tp_kurmer, skor_maksimal, skor_otomatis, skor_final)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON DUPLICATE KEY UPDATE
               id_tp_kurmer = VALUES(id_tp_kurmer),
               skor_maksimal = VALUES(skor_maksimal),
               skor_otomatis = VALUES(skor_otomatis),
               skor_final = CASE
                 WHEN is_manual_override = 1 THEN skor_final
                 WHEN jenis = 5 AND is_ai_graded = 1 THEN skor_final
                 ELSE VALUES(skor_final)
               END",
        )
        .bind(id_cbt_siswa)
        .bind(id_jadwal)
        .bind(id_siswa)
        .bind(it.id_soal)
        .bind(it.jenis)
        .bind(it.id_tp_kurmer)
        .bind(it.skor_maksimal)
        .bind(it.skor_otomatis)
        .bind(it.skor_otomatis)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn enqueue_ai_grading_job(
    pool: &MySqlPool,
    id_cbt_siswa: i32,
    id_jadwal: i32,
    id_soal: Option<i32>,
) -> AppResult<i64> {
    // Hindari antrean ganda bila job yang sama masih queued/running
    let existing: Option<(i64,)> = sqlx::query_as(
        "SELECT id_job FROM ai_grading_jobs
         WHERE id_cbt_siswa = ? AND COALESCE(id_soal, 0) = COALESCE(?, 0)
           AND status IN ('queued', 'running')
         LIMIT 1",
    )
    .bind(id_cbt_siswa)
    .bind(id_soal)
    .fetch_optional(pool)
    .await?;
    if let Some((jid,)) = existing {
        return Ok(jid);
    }

    let res = sqlx::query(
        "INSERT INTO ai_grading_jobs (id_cbt_siswa, id_jadwal, id_soal, status)
         VALUES (?, ?, ?, 'queued')",
    )
    .bind(id_cbt_siswa)
    .bind(id_jadwal)
    .bind(id_soal)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i64)
}

/// Menghitung ulang agregat `cbt_siswa.nilai_input` dari seluruh baris `cbt_jawaban_koreksi_detail`.
pub async fn recompute_attempt_totals(pool: &MySqlPool, id_cbt_siswa: i32) -> AppResult<f64> {
    let mut tx = pool.begin().await?;
    let cs = sqlx::query(
        "SELECT id_cbt_siswa, COALESCE(nilai_input, '{}') AS nilai_input
         FROM cbt_siswa WHERE id_cbt_siswa = ? LIMIT 1 FOR UPDATE",
    )
    .bind(id_cbt_siswa)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    let det_rows = sqlx::query(
        "SELECT jenis, CAST(skor_final AS DOUBLE) AS skor_final,
                CAST(skor_maksimal AS DOUBLE) AS skor_maksimal,
                is_ai_graded, is_manual_override, needs_teacher_review
         FROM cbt_jawaban_koreksi_detail
         WHERE id_cbt_siswa = ?",
    )
    .bind(id_cbt_siswa)
    .fetch_all(&mut *tx)
    .await?;

    if det_rows.is_empty() {
        tx.commit().await?;
        return Ok(0.0);
    }

    let mut sums = [0.0f64; 5];
    let mut pg_benar = 0i32;
    let mut has_ungraded_or_review_essay = false;

    for r in &det_rows {
        let jns = get_i32(r, "jenis").clamp(1, 5);
        let sf = get_f64(r, "skor_final").max(0.0);
        let sm = get_f64(r, "skor_maksimal").max(0.0);
        sums[(jns - 1) as usize] += sf;
        if jns == 1 && sm > 0.0 && sf >= sm - 0.01 {
            pg_benar += 1;
        }
        if jns == 5 {
            let ai_done = get_i32(r, "is_ai_graded") == 1;
            let man_done = get_i32(r, "is_manual_override") == 1;
            let needs_rev = get_i32(r, "needs_teacher_review") == 1;
            if (!ai_done && !man_done) || (needs_rev && !man_done) {
                has_ungraded_or_review_essay = true;
            }
        }
    }

    let ni_raw = get_str(&cs, "nilai_input");
    let mut ni = parse_json_or_php_serialized(&ni_raw)
        .or_else(|| serde_json::from_str::<Value>(&ni_raw).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({}));

    let potongan = ni
        .get("potongan")
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok()))
        })
        .unwrap_or(0.0)
        .max(0.0);

    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let pg_n = r2(sums[0]);
    let kom_n = r2(sums[1]);
    let jod_n = r2(sums[2]);
    let isi_n = r2(sums[3]);
    let ess_n = r2(sums[4]);
    let skor_asli = r2(pg_n + kom_n + jod_n + isi_n + ess_n);
    let skor_total = r2((skor_asli - potongan).max(0.0));

    ni["dikoreksi"] = json!(if has_ungraded_or_review_essay { "0" } else { "1" });
    ni["pg_benar"] = json!(pg_benar);
    ni["pg_nilai"] = json!(pg_n);
    ni["kompleks_nilai"] = json!(format!("{kom_n:.2}"));
    ni["jodohkan_nilai"] = json!(format!("{jod_n:.2}"));
    ni["isian_nilai"] = json!(format!("{isi_n:.2}"));
    ni["essai_nilai"] = json!(format!("{ess_n:.2}"));
    ni["skor_asli"] = json!(skor_asli);
    ni["skor_total"] = json!(skor_total);

    sqlx::query("UPDATE cbt_siswa SET nilai_input = ? WHERE id_cbt_siswa = ?")
        .bind(serde_json::to_string(&ni).unwrap_or_else(|_| "{}".into()))
        .bind(id_cbt_siswa)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(skor_total)
}

/// Teacher Manual Override per butir soal — mengunci `is_manual_override = 1` agar AI tidak menimpa nilai guru.
pub async fn save_item_manual_override(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveItemOverrideRequest,
) -> AppResult<f64> {
    let cs = sqlx::query(
        "SELECT cs.id_cbt_siswa, cs.id_jadwal, cs.id_siswa, cs.id_bank, cs.jawaban,
                b.bank_guru_id, b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_siswa cs
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         WHERE cs.id_cbt_siswa = ? LIMIT 1",
    )
    .bind(req.id_cbt_siswa)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&cs, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak mengubah skor pengerjaan milik guru lain.".into(),
            ));
        }
    }

    // Pastikan detail baris sudah ada di cbt_jawaban_koreksi_detail (backfill jika attempt lama)
    let exists: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ?",
    )
    .bind(req.id_cbt_siswa)
    .fetch_one(pool)
    .await?;

    let id_jadwal = get_i32(&cs, "id_jadwal");
    let id_siswa = get_i32(&cs, "id_siswa");
    let id_bank = get_i32(&cs, "id_bank");
    if exists.0 == 0 {
        let queue = parse_json_or_php_serialized(&get_str(&cs, "jawaban"))
            .and_then(|v| v.as_array().cloned())
            .or_else(|| serde_json::from_str::<Vec<Value>>(&get_str(&cs, "jawaban")).ok())
            .unwrap_or_default();
        let meta = load_soal_meta_map(pool, id_bank).await.unwrap_or_default();
        let (_, _, _, _, itemized) = compute_itemized_scores(
            &queue,
            [
                get_i32(&cs, "tampil_pg"),
                get_i32(&cs, "tampil_kompleks"),
                get_i32(&cs, "tampil_jodohkan"),
                get_i32(&cs, "tampil_isian"),
                get_i32(&cs, "tampil_esai"),
            ],
            [
                get_i32(&cs, "bobot_pg"),
                get_i32(&cs, "bobot_kompleks"),
                get_i32(&cs, "bobot_jodohkan"),
                get_i32(&cs, "bobot_isian"),
                get_i32(&cs, "bobot_esai"),
            ],
            &meta,
        );
        persist_itemized_scores(pool, req.id_cbt_siswa, id_jadwal, id_siswa, &itemized).await?;
    }

    let cur_row = sqlx::query(
        "SELECT CAST(skor_maksimal AS DOUBLE) AS skor_maksimal
         FROM cbt_jawaban_koreksi_detail
         WHERE id_cbt_siswa = ? AND id_soal = ? LIMIT 1",
    )
    .bind(req.id_cbt_siswa)
    .bind(req.id_soal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Detail butir soal tidak ditemukan pada pengerjaan ini.".into()))?;

    let max_s = get_f64(&cur_row, "skor_maksimal").max(0.0);
    let safe_score = if req.skor_final.is_finite() {
        let clamped = if max_s > 0.0 {
            req.skor_final.clamp(0.0, max_s)
        } else {
            req.skor_final.max(0.0)
        };
        (clamped * 100.0).round() / 100.0
    } else {
        0.0
    };

    sqlx::query(
        "UPDATE cbt_jawaban_koreksi_detail
         SET skor_final = ?, is_manual_override = 1, needs_teacher_review = 0,
             teacher_feedback = ?, graded_by_user = ?, graded_at = NOW()
         WHERE id_cbt_siswa = ? AND id_soal = ?",
    )
    .bind(safe_score)
    .bind(req.teacher_feedback.as_deref().map(str::trim))
    .bind(user_id as i32)
    .bind(req.id_cbt_siswa)
    .bind(req.id_soal)
    .execute(pool)
    .await?;

    recompute_attempt_totals(pool, req.id_cbt_siswa).await
}

// === 4. REKAP CAPAIAN PER TUJUAN PEMBELAJARAN (TP) UNTUK e-RAPOR ===

fn build_erapor_description(tp_scores: &[SiswaTpScore], tp_desc_map: &HashMap<i32, String>) -> String {
    if tp_scores.is_empty() {
        return "-".to_string();
    }
    let mut best: Option<&SiswaTpScore> = None;
    let mut worst: Option<&SiswaTpScore> = None;
    for ts in tp_scores {
        if best.map(|b| ts.persentase > b.persentase).unwrap_or(true) {
            best = Some(ts);
        }
        if worst.map(|w| ts.persentase < w.persentase).unwrap_or(true) {
            worst = Some(ts);
        }
    }
    let mut parts = Vec::new();
    if let Some(b) = best {
        if b.tuntas {
            let desc = tp_desc_map
                .get(&b.id_tp_kurmer)
                .map(|s| s.as_str())
                .unwrap_or(&b.kode_tp);
            parts.push(format!(
                "Menunjukkan penguasaan yang baik dalam {} ({:.0}%).",
                desc, b.persentase
            ));
        }
    }
    if let Some(w) = worst {
        if !w.tuntas {
            let desc = tp_desc_map
                .get(&w.id_tp_kurmer)
                .map(|s| s.as_str())
                .unwrap_or(&w.kode_tp);
            parts.push(format!(
                "Perlu bimbingan lebih lanjut dalam {} ({:.0}%).",
                desc, w.persentase
            ));
        }
    }
    if parts.is_empty() {
        "Mencapai seluruh Tujuan Pembelajaran dengan konsisten.".to_string()
    } else {
        parts.join(" ")
    }
}

pub async fn get_rekap_tp_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: Option<i32>,
    id_kelas: Option<i32>,
) -> AppResult<RekapTpPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let jp = get_jadwal_payload(pool, role, user_id, username).await?;
    let kelas_list = list_kelas_active(pool).await?;

    let Some(jid) = id_jadwal.filter(|&x| x > 0) else {
        return Ok(RekapTpPayload {
            jadwal_list: jp.jadwals,
            kelas_list,
            tp_columns: vec![],
            rows: vec![],
            unmapped_soal_count: 0,
        });
    };

    let bank_row = sqlx::query(
        "SELECT j.id_bank, b.bank_guru_id, b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         WHERE j.id_jadwal = ? LIMIT 1",
    )
    .bind(jid)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden("Akun guru tidak terhubung.".into()));
        };
        if get_opt_i32(&bank_row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak melihat rekap TP jadwal milik guru lain.".into(),
            ));
        }
    }

    let id_bank = get_i32(&bank_row, "id_bank");
    let tampil = [
        get_i32(&bank_row, "tampil_pg"),
        get_i32(&bank_row, "tampil_kompleks"),
        get_i32(&bank_row, "tampil_jodohkan"),
        get_i32(&bank_row, "tampil_isian"),
        get_i32(&bank_row, "tampil_esai"),
    ];
    let bobots = [
        get_i32(&bank_row, "bobot_pg"),
        get_i32(&bank_row, "bobot_kompleks"),
        get_i32(&bank_row, "bobot_jodohkan"),
        get_i32(&bank_row, "bobot_isian"),
        get_i32(&bank_row, "bobot_esai"),
    ];
    let meta_map = load_soal_meta_map(pool, id_bank).await?;

    // Daftar TP yang dipakai oleh soal-soal tampil di bank ini
    let soal_tp_rows = sqlx::query(
        "SELECT s.id_soal, m.id_tp_kurmer, tp.kode_tp, tp.deskripsi_tp,
                CAST(COALESCE(tp.kktp_min, 75) AS DOUBLE) AS kktp_min
         FROM cbt_soal s
         LEFT JOIN cbt_soal_kurmer_meta m ON m.id_soal = s.id_soal
         LEFT JOIN kurmer_tujuan_pembelajaran tp ON tp.id_tp_kurmer = m.id_tp_kurmer
         WHERE s.bank_id = ? AND s.tampilkan = 1
         ORDER BY tp.kode_tp ASC, s.id_soal ASC",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    let mut unmapped_soal_count = 0usize;
    let mut tp_col_map: HashMap<i32, TpColumnSummary> = HashMap::new();
    let mut tp_desc_map: HashMap<i32, String> = HashMap::new();
    let mut tp_order: Vec<i32> = Vec::new();
    for r in &soal_tp_rows {
        if let Some(tp_id) = get_opt_i32(r, "id_tp_kurmer") {
            let entry = tp_col_map.entry(tp_id).or_insert_with(|| {
                tp_order.push(tp_id);
                let desc = get_str(r, "deskripsi_tp");
                tp_desc_map.insert(tp_id, desc.clone());
                TpColumnSummary {
                    id_tp_kurmer: tp_id,
                    kode_tp: get_str(r, "kode_tp"),
                    deskripsi_tp: desc,
                    kktp_min: get_f64(r, "kktp_min"),
                    jumlah_soal: 0,
                    rata_rata_kelas: 0.0,
                }
            });
            entry.jumlah_soal += 1;
        } else {
            unmapped_soal_count += 1;
        }
    }

    // Ambil seluruh siswa yang mengerjakan jadwal ini (2-step covering index)
    let pks: Vec<i32> = sqlx::query(
        "SELECT id_cbt_siswa FROM cbt_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_jadwal = ?",
    )
    .bind(jid)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| get_i32(&r, "id_cbt_siswa"))
    .collect();

    if pks.is_empty() {
        let tp_columns = tp_order
            .into_iter()
            .filter_map(|id| tp_col_map.remove(&id))
            .collect();
        return Ok(RekapTpPayload {
            jadwal_list: jp.jadwals,
            kelas_list,
            tp_columns,
            rows: vec![],
            unmapped_soal_count,
        });
    }

    let kf = id_kelas.unwrap_or(0);
    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT cs.id_cbt_siswa, cs.id_siswa, cs.jawaban, cs.nilai_input, cs.status,
                s.nis, s.nama, COALESCE(mk.nama_kelas, '-') AS nama_kelas
         FROM cbt_siswa cs
         INNER JOIN master_siswa s ON s.id_siswa = cs.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ",
    );
    qb.push_bind(period.id_tp);
    qb.push(" AND ks.id_smt = ");
    qb.push_bind(period.id_smt);
    qb.push(" LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas WHERE cs.id_cbt_siswa IN (");
    {
        let mut sep = qb.separated(", ");
        for pk in &pks {
            sep.push_bind(*pk);
        }
    }
    qb.push(") AND (");
    qb.push_bind(kf);
    qb.push(" = 0 OR ks.id_kelas = ");
    qb.push_bind(kf);
    qb.push(") ORDER BY mk.nama_kelas ASC, s.nama ASC");
    let cs_rows = qb.build().fetch_all(pool).await?;

    // Muat detail koreksi eksisting untuk seluruh attempt jadwal ini
    let det_rows = sqlx::query(
        "SELECT id_cbt_siswa, id_soal, jenis, id_tp_kurmer,
                CAST(skor_maksimal AS DOUBLE) AS skor_maksimal,
                CAST(skor_final AS DOUBLE) AS skor_final,
                is_ai_graded, is_manual_override, needs_teacher_review
         FROM cbt_jawaban_koreksi_detail
         WHERE id_jadwal = ?",
    )
    .bind(jid)
    .fetch_all(pool)
    .await?;

    let mut det_by_cs: HashMap<i32, Vec<(Option<i32>, f64, f64, i32, bool, bool, bool)>> =
        HashMap::new();
    for r in det_rows {
        let cs_id = get_i32(&r, "id_cbt_siswa");
        let soal_id = get_i32(&r, "id_soal");
        // Gunakan mapping TP terbaru dari meta_map jika sudah diperbarui guru
        let tp_id = meta_map
            .get(&soal_id)
            .and_then(|m| m.id_tp_kurmer)
            .or_else(|| get_opt_i32(&r, "id_tp_kurmer"));
        det_by_cs.entry(cs_id).or_default().push((
            tp_id,
            get_f64(&r, "skor_final"),
            get_f64(&r, "skor_maksimal"),
            get_i32(&r, "jenis"),
            get_i32(&r, "is_ai_graded") == 1,
            get_i32(&r, "is_manual_override") == 1,
            get_i32(&r, "needs_teacher_review") == 1,
        ));
    }

    // Hitung pending AI jobs per attempt
    let pending_jobs: HashMap<i32, i64> = sqlx::query(
        "SELECT id_cbt_siswa, COUNT(*) AS cnt FROM ai_grading_jobs
         WHERE id_jadwal = ? AND status IN ('queued','running')
         GROUP BY id_cbt_siswa",
    )
    .bind(jid)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| (get_i32(&r, "id_cbt_siswa"), get_i64(&r, "cnt")))
    .collect();

    let mut tp_sum_pct: HashMap<i32, (f64, usize)> = HashMap::new();
    let mut rows = Vec::with_capacity(cs_rows.len());

    for r in &cs_rows {
        let cs_id = get_i32(r, "id_cbt_siswa");
        let id_siswa = get_i32(r, "id_siswa");
        let ni_raw = get_str(r, "nilai_input");
        let ni_val = parse_json_or_php_serialized(&ni_raw)
            .or_else(|| serde_json::from_str::<Value>(&ni_raw).ok());

        let items_for_cs = if let Some(existing) = det_by_cs.get(&cs_id) {
            existing.clone()
        } else {
            // Lazy backfill agar ujian lama pun langsung bisa direkap per TP!
            let queue = parse_json_or_php_serialized(&get_str(r, "jawaban"))
                .and_then(|v| v.as_array().cloned())
                .or_else(|| serde_json::from_str::<Vec<Value>>(&get_str(r, "jawaban")).ok())
                .unwrap_or_default();
            let (_, _, _, _, itemized) = compute_itemized_scores(&queue, tampil, bobots, &meta_map);
            let _ = persist_itemized_scores(pool, cs_id, jid, id_siswa, &itemized).await;
            itemized
                .into_iter()
                .map(|it| {
                    (
                        it.id_tp_kurmer,
                        it.skor_otomatis,
                        it.skor_maksimal,
                        it.jenis,
                        false,
                        false,
                        false,
                    )
                })
                .collect()
        };

        let mut per_tp: HashMap<i32, (f64, f64)> = HashMap::new();
        let mut needs_review_count = 0i64;
        let mut computed_total = 0.0f64;

        for (tp_opt, sf, sm, _jns, _ai, man, nrev) in &items_for_cs {
            computed_total += *sf;
            if *nrev && !*man {
                needs_review_count += 1;
            }
            if let Some(tp_id) = tp_opt {
                let acc = per_tp.entry(*tp_id).or_insert((0.0, 0.0));
                acc.0 += *sf;
                acc.1 += *sm;
            }
        }

        let skor_total = ni_val
            .as_ref()
            .and_then(|v| v.get("skor_total"))
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok()))
            })
            .unwrap_or((computed_total * 100.0).round() / 100.0);

        let dikoreksi = ni_val
            .as_ref()
            .and_then(|v| v.get("dikoreksi"))
            .map(|v| v.as_str() == Some("1") || v.as_i64() == Some(1))
            .unwrap_or(false);

        let mut tp_scores = Vec::with_capacity(tp_order.len());
        for &tp_id in &tp_order {
            if let Some(col) = tp_col_map.get(&tp_id) {
                let (got, maks) = per_tp.get(&tp_id).copied().unwrap_or((0.0, 0.0));
                let pct = if maks > 0.0 {
                    ((got / maks) * 10000.0).round() / 100.0
                } else {
                    0.0
                };
                let tuntas = pct >= col.kktp_min;
                let acc = tp_sum_pct.entry(tp_id).or_insert((0.0, 0));
                acc.0 += pct;
                acc.1 += 1;
                tp_scores.push(SiswaTpScore {
                    id_tp_kurmer: tp_id,
                    kode_tp: col.kode_tp.clone(),
                    skor_diperoleh: (got * 100.0).round() / 100.0,
                    skor_maksimal: (maks * 100.0).round() / 100.0,
                    persentase: pct,
                    tuntas,
                });
            }
        }

        let deskripsi_erapor = build_erapor_description(&tp_scores, &tp_desc_map);
        rows.push(SiswaRekapTpRow {
            id_cbt_siswa: cs_id,
            id_siswa,
            nis: get_str(r, "nis"),
            nama: get_str(r, "nama"),
            nama_kelas: get_str(r, "nama_kelas"),
            skor_total,
            dikoreksi,
            ai_pending_count: pending_jobs.get(&cs_id).copied().unwrap_or(0),
            needs_review_count,
            tp_scores,
            deskripsi_erapor,
        });
    }

    let tp_columns: Vec<TpColumnSummary> = tp_order
        .into_iter()
        .filter_map(|tp_id| {
            tp_col_map.remove(&tp_id).map(|mut c| {
                if let Some((sum, cnt)) = tp_sum_pct.get(&tp_id) {
                    if *cnt > 0 {
                        c.rata_rata_kelas = ((*sum / *cnt as f64) * 100.0).round() / 100.0;
                    }
                }
                c
            })
        })
        .collect();

    Ok(RekapTpPayload {
        jadwal_list: jp.jadwals,
        kelas_list,
        tp_columns,
        rows,
        unmapped_soal_count,
    })
}
