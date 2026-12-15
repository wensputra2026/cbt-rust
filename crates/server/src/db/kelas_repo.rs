use crate::db::auth_repo::get_active_period;
use crate::db::master_repo::{get_datatahun, list_jurusan, list_kelas_active};
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::master::{
    DataKelasPayload, GuruSimpleItem, KelasDetailPayload, KelasItem, KenaikanKelasRequest,
    LevelKelasItem, SaveKelasRequest, SiswaSimpleItem,
};
use serde_json::json;
use sqlx::MySqlPool;

pub fn make_kelas_siswa_pk(id_tp: i32, id_smt: i32, id_siswa: i32) -> i32 {
    format!("{id_tp}{id_smt}{id_siswa}")
        .parse::<i32>()
        .unwrap_or(id_tp * 100000 + id_smt * 10000 + id_siswa)
}

pub fn serialize_jumlah_siswa(ids: &[i32]) -> String {
    let arr: Vec<serde_json::Value> = ids.iter().map(|id| json!({ "id": id.to_string() })).collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

pub async fn get_datakelas_payload(pool: &MySqlPool) -> AppResult<DataKelasPayload> {
    let period = get_active_period(pool).await?;
    let (active_tp_id, active_smt_id) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let kelas_list = list_kelas_active(pool).await?;
    let jurusan_list = list_jurusan(pool).await?;
    let tahun_payload = get_datatahun(pool).await?;

    let level_rows = sqlx::query("SELECT id_level, COALESCE(level, '') AS level FROM level_kelas ORDER BY id_level ASC")
        .fetch_all(pool)
        .await?;
    let level_list = level_rows
        .into_iter()
        .map(|r| LevelKelasItem {
            id_level: get_i32(&r, "id_level"),
            level: get_str(&r, "level"),
        })
        .collect();

    let guru_rows = sqlx::query(
        "SELECT id_guru, COALESCE(nip,'') AS nip, nama_guru, kode_guru
         FROM master_guru
         ORDER BY nama_guru ASC",
    )
    .fetch_all(pool)
    .await?;
    let guru_list = guru_rows
        .into_iter()
        .map(|r| GuruSimpleItem {
            id_guru: get_i32(&r, "id_guru"),
            nip: get_str(&r, "nip"),
            nama_guru: get_str(&r, "nama_guru"),
            kode_guru: get_opt_str(&r, "kode_guru"),
        })
        .collect();

    Ok(DataKelasPayload {
        kelas_list,
        jurusan_list,
        level_list,
        guru_list,
        tahun_list: tahun_payload.tahun_list,
        active_tp_id,
        active_smt_id,
    })
}

pub async fn list_kelas_by_period(
    pool: &MySqlPool,
    id_tp: i32,
    id_smt: i32,
) -> AppResult<Vec<KelasItem>> {
    let rows = sqlx::query(
        "SELECT mk.id_kelas, mk.nama_kelas, COALESCE(mk.kode_kelas,'') AS kode_kelas,
                mk.level_id, mk.jurusan_id, j.nama_jurusan,
                COALESCE(jg.id_guru, mk.guru_id) AS wali_guru_id,
                g.nama_guru AS wali_kelas,
                mk.siswa_id, s.nama AS ketua_kelas,
                (SELECT COUNT(*) FROM kelas_siswa ks WHERE ks.id_kelas = mk.id_kelas AND ks.id_tp = mk.id_tp AND ks.id_smt = mk.id_smt) AS jml_siswa
         FROM master_kelas mk
         LEFT JOIN master_jurusan j ON j.id_jurusan = mk.jurusan_id
         LEFT JOIN jabatan_guru jg ON jg.id_kelas = mk.id_kelas AND jg.id_jabatan = 4 AND jg.id_tp = mk.id_tp AND jg.id_smt = mk.id_smt
         LEFT JOIN master_guru g ON g.id_guru = COALESCE(jg.id_guru, mk.guru_id)
         LEFT JOIN master_siswa s ON s.id_siswa = mk.siswa_id
         WHERE mk.id_tp = ? AND mk.id_smt = ?
         ORDER BY mk.level_id ASC, mk.nama_kelas ASC",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| KelasItem {
            id_kelas: get_i32(&r, "id_kelas"),
            nama_kelas: get_str(&r, "nama_kelas"),
            kode_kelas: get_str(&r, "kode_kelas"),
            level_id: get_i32(&r, "level_id"),
            jurusan_id: get_opt_i32(&r, "jurusan_id"),
            nama_jurusan: get_opt_str(&r, "nama_jurusan"),
            guru_id: get_opt_i32(&r, "wali_guru_id").filter(|&x| x > 0),
            wali_kelas: get_opt_str(&r, "wali_kelas"),
            siswa_id: get_opt_i32(&r, "siswa_id").filter(|&x| x > 0),
            ketua_kelas: get_opt_str(&r, "ketua_kelas"),
            jumlah_siswa: get_i64(&r, "jml_siswa"),
        })
        .collect())
}

pub async fn get_kelas_detail(pool: &MySqlPool, id_kelas: i32) -> AppResult<KelasDetailPayload> {
    let row = sqlx::query(
        "SELECT mk.id_kelas, mk.id_tp, mk.id_smt, mk.nama_kelas, COALESCE(mk.kode_kelas,'') AS kode_kelas,
                mk.level_id, mk.jurusan_id, j.nama_jurusan,
                COALESCE(jg.id_guru, mk.guru_id) AS wali_guru_id,
                g.nama_guru AS wali_kelas,
                mk.siswa_id, s.nama AS ketua_kelas,
                (SELECT COUNT(*) FROM kelas_siswa ks WHERE ks.id_kelas = mk.id_kelas AND ks.id_tp = mk.id_tp AND ks.id_smt = mk.id_smt) AS jml_siswa
         FROM master_kelas mk
         LEFT JOIN master_jurusan j ON j.id_jurusan = mk.jurusan_id
         LEFT JOIN jabatan_guru jg ON jg.id_kelas = mk.id_kelas AND jg.id_jabatan = 4 AND jg.id_tp = mk.id_tp AND jg.id_smt = mk.id_smt
         LEFT JOIN master_guru g ON g.id_guru = COALESCE(jg.id_guru, mk.guru_id)
         LEFT JOIN master_siswa s ON s.id_siswa = mk.siswa_id
         WHERE mk.id_kelas = ?
         LIMIT 1",
    )
    .bind(id_kelas)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Kelas tidak ditemukan.".into()))?;

    let id_tp = get_i32(&row, "id_tp");
    let id_smt = get_i32(&row, "id_smt");

    let kelas = KelasItem {
        id_kelas: get_i32(&row, "id_kelas"),
        nama_kelas: get_str(&row, "nama_kelas"),
        kode_kelas: get_str(&row, "kode_kelas"),
        level_id: get_i32(&row, "level_id"),
        jurusan_id: get_opt_i32(&row, "jurusan_id"),
        nama_jurusan: get_opt_str(&row, "nama_jurusan"),
        guru_id: get_opt_i32(&row, "wali_guru_id").filter(|&x| x > 0),
        wali_kelas: get_opt_str(&row, "wali_kelas"),
        siswa_id: get_opt_i32(&row, "siswa_id").filter(|&x| x > 0),
        ketua_kelas: get_opt_str(&row, "ketua_kelas"),
        jumlah_siswa: get_i64(&row, "jml_siswa"),
    };

    let anggota_rows = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.jenis_kelamin
         FROM kelas_siswa ks
         INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
         WHERE ks.id_kelas = ? AND ks.id_tp = ? AND ks.id_smt = ?
         ORDER BY s.nama ASC",
    )
    .bind(id_kelas)
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    let anggota = anggota_rows
        .into_iter()
        .map(|r| SiswaSimpleItem {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
            nama_kelas: Some(kelas.nama_kelas.clone()),
        })
        .collect();

    // Siswa aktif (buku_induk.status = 1) yang belum masuk kelas manapun pada TP/SMT ini
    let calon_rows = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.jenis_kelamin
         FROM master_siswa s
         INNER JOIN buku_induk bi ON bi.id_siswa = s.id_siswa AND bi.status = 1
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         WHERE ks.id_kelas_siswa IS NULL
         ORDER BY s.nama ASC
         LIMIT 500",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    let calon_siswa = calon_rows
        .into_iter()
        .map(|r| SiswaSimpleItem {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
            nama_kelas: None,
        })
        .collect();

    let guru_rows = sqlx::query(
        "SELECT id_guru, COALESCE(nip,'') AS nip, nama_guru, kode_guru FROM master_guru ORDER BY nama_guru ASC",
    )
    .fetch_all(pool)
    .await?;
    let guru_list = guru_rows
        .into_iter()
        .map(|r| GuruSimpleItem {
            id_guru: get_i32(&r, "id_guru"),
            nip: get_str(&r, "nip"),
            nama_guru: get_str(&r, "nama_guru"),
            kode_guru: get_opt_str(&r, "kode_guru"),
        })
        .collect();

    Ok(KelasDetailPayload {
        kelas,
        anggota,
        calon_siswa,
        guru_list,
    })
}

pub async fn save_kelas(pool: &MySqlPool, req: &SaveKelasRequest) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Tahun pelajaran / semester aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let jumlah_json = serialize_jumlah_siswa(&req.siswa_ids);
    let guru_id = req.guru_id.unwrap_or(0);
    let jurusan_id = req.jurusan_id.unwrap_or(0);

    let id_kelas = if let Some(id) = req.id_kelas.filter(|&x| x > 0) {
        let should_sync_siswa = req.sync_siswa || !req.siswa_ids.is_empty();
        if should_sync_siswa {
            sqlx::query(
                "UPDATE master_kelas
                 SET nama_kelas = ?, kode_kelas = ?, jurusan_id = ?, level_id = ?, guru_id = ?,
                     siswa_id = COALESCE(?, siswa_id), jumlah_siswa = ?
                 WHERE id_kelas = ?",
            )
            .bind(req.nama_kelas.trim())
            .bind(req.kode_kelas.trim())
            .bind(jurusan_id)
            .bind(req.level_id)
            .bind(guru_id)
            .bind(req.siswa_id)
            .bind(&jumlah_json)
            .bind(id)
            .execute(&mut *tx)
            .await?;

            sqlx::query("DELETE FROM kelas_siswa WHERE id_kelas = ? AND id_tp = ? AND id_smt = ?")
                .bind(id)
                .bind(period.id_tp)
                .bind(period.id_smt)
                .execute(&mut *tx)
                .await?;
            for &sid in &req.siswa_ids {
                let pk = make_kelas_siswa_pk(period.id_tp, period.id_smt, sid);
                sqlx::query(
                    "REPLACE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(pk)
                .bind(period.id_tp)
                .bind(period.id_smt)
                .bind(sid)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
        } else {
            // Edit metadata kelas saja: pertahankan `siswa_id` ketua kelas dan `jumlah_siswa` yang sudah ada.
            sqlx::query(
                "UPDATE master_kelas
                 SET nama_kelas = ?, kode_kelas = ?, jurusan_id = ?, level_id = ?, guru_id = ?,
                     siswa_id = COALESCE(?, siswa_id)
                 WHERE id_kelas = ?",
            )
            .bind(req.nama_kelas.trim())
            .bind(req.kode_kelas.trim())
            .bind(jurusan_id)
            .bind(req.level_id)
            .bind(guru_id)
            .bind(req.siswa_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        id
    } else {
        let res = sqlx::query(
            "INSERT INTO master_kelas (id_tp, id_smt, nama_kelas, kode_kelas, jurusan_id, level_id, guru_id, siswa_id, jumlah_siswa, set_siswa)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, '0')",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.nama_kelas.trim())
        .bind(req.kode_kelas.trim())
        .bind(jurusan_id)
        .bind(req.level_id)
        .bind(guru_id)
        .bind(req.siswa_id)
        .bind(&jumlah_json)
        .execute(&mut *tx)
        .await?;
        let new_id = res.last_insert_id() as i32;

        for &sid in &req.siswa_ids {
            let pk = make_kelas_siswa_pk(period.id_tp, period.id_smt, sid);
            sqlx::query(
                "REPLACE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(pk)
            .bind(period.id_tp)
            .bind(period.id_smt)
            .bind(sid)
            .bind(new_id)
            .execute(&mut *tx)
            .await?;
        }
        new_id
    };

    tx.commit().await?;
    Ok(id_kelas)
}

pub async fn delete_kelas(pool: &MySqlPool, id_kelas: i32) -> AppResult<()> {
    let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM kelas_siswa WHERE id_kelas = ?")
        .bind(id_kelas)
        .fetch_one(pool)
        .await?;
    if used.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Kelas masih memiliki {} siswa. Kosongkan anggota kelas terlebih dahulu.",
            used.0
        )));
    }
    let res = sqlx::query("DELETE FROM master_kelas WHERE id_kelas = ?")
        .bind(id_kelas)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Kelas tidak ditemukan.".into()));
    }
    Ok(())
}

/// Paritas Datakelas::copyAllFromSmt1 / copyFromSmt1:
/// Menyalin kelas + anggota kelas_siswa dari Semester 1 ke Semester 2 pada Tahun Pelajaran aktif.
pub async fn copy_kelas_from_smt1(
    pool: &MySqlPool,
    kelas_ids: Option<&[i32]>,
) -> AppResult<(u64, u64)> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Tahun pelajaran aktif tidak ditemukan.".into()))?;
    if period.id_smt != 2 {
        return Err(AppError::BadRequest(
            "Fitur salin dari Semester 1 hanya dapat dijalankan saat Semester 2 (Genap) aktif.".into(),
        ));
    }

    let smt1_kelas = sqlx::query(
        "SELECT id_kelas, nama_kelas, COALESCE(kode_kelas,'') AS kode_kelas,
                COALESCE(jurusan_id, 0) AS jurusan_id, level_id,
                COALESCE(guru_id, 0) AS guru_id, siswa_id, COALESCE(jumlah_siswa, '[]') AS jumlah_siswa
         FROM master_kelas
         WHERE id_tp = ? AND id_smt = 1
         ORDER BY level_id ASC, nama_kelas ASC",
    )
    .bind(period.id_tp)
    .fetch_all(pool)
    .await?;

    let mut tx = pool.begin().await?;
    let mut copied_kelas = 0u64;
    let mut copied_siswa = 0u64;

    for r in smt1_kelas {
        let old_id = get_i32(&r, "id_kelas");
        if let Some(filter) = kelas_ids {
            if !filter.is_empty() && !filter.contains(&old_id) {
                continue;
            }
        }
        let nama = get_str(&r, "nama_kelas");
        let kode = get_str(&r, "kode_kelas");

        // Cek apakah kelas dengan kode/nama sama sudah ada di smt 2
        let existing: Option<(i32,)> = sqlx::query_as(
            "SELECT id_kelas FROM master_kelas WHERE id_tp = ? AND id_smt = 2 AND (kode_kelas = ? OR nama_kelas = ?) LIMIT 1",
        )
        .bind(period.id_tp)
        .bind(&kode)
        .bind(&nama)
        .fetch_optional(&mut *tx)
        .await?;

        let target_kelas_id = if let Some((eid,)) = existing {
            eid
        } else {
            let res = sqlx::query(
                "INSERT INTO master_kelas (id_tp, id_smt, nama_kelas, kode_kelas, jurusan_id, level_id, guru_id, siswa_id, jumlah_siswa, set_siswa)
                 VALUES (?, 2, ?, ?, ?, ?, ?, ?, ?, '0')",
            )
            .bind(period.id_tp)
            .bind(&nama)
            .bind(&kode)
            .bind(get_i32(&r, "jurusan_id"))
            .bind(get_i32(&r, "level_id"))
            .bind(get_i32(&r, "guru_id"))
            .bind(get_opt_i32(&r, "siswa_id"))
            .bind(get_str(&r, "jumlah_siswa"))
            .execute(&mut *tx)
            .await?;
            copied_kelas += 1;
            res.last_insert_id() as i32
        };

        let anggota = sqlx::query(
            "SELECT id_siswa FROM kelas_siswa WHERE id_kelas = ? AND id_tp = ? AND id_smt = 1",
        )
        .bind(old_id)
        .bind(period.id_tp)
        .fetch_all(&mut *tx)
        .await?;

        for s in anggota {
            let sid = get_i32(&s, "id_siswa");
            let pk = make_kelas_siswa_pk(period.id_tp, 2, sid);
            sqlx::query(
                "REPLACE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
                 VALUES (?, ?, 2, ?, ?)",
            )
            .bind(pk)
            .bind(period.id_tp)
            .bind(sid)
            .bind(target_kelas_id)
            .execute(&mut *tx)
            .await?;
            copied_siswa += 1;
        }
    }

    tx.commit().await?;
    Ok((copied_kelas, copied_siswa))
}

/// Paritas Datakelas::naikKelas / naikkan_semua:
/// Memindahkan siswa ke kelas tujuan pada TP/SMT tujuan atau meluluskan (buku_induk.status = 2).
pub async fn process_kenaikan_kelas(
    pool: &MySqlPool,
    req: &KenaikanKelasRequest,
) -> AppResult<(u64, u64)> {
    if req.items.is_empty() {
        return Err(AppError::BadRequest("Daftar siswa kenaikan kelas kosong.".into()));
    }
    let mut tx = pool.begin().await?;
    let mut naik_count = 0u64;
    let mut lulus_count = 0u64;

    for item in &req.items {
        if item.lulus {
            sqlx::query(
                "UPDATE buku_induk
                 SET status = 2,
                     tahun_lulus = COALESCE(?, tahun_lulus),
                     kelas_akhir = COALESCE(?, kelas_akhir)
                 WHERE id_siswa = ?",
            )
            .bind(item.tahun_lulus)
            .bind(item.kelas_akhir.as_deref())
            .bind(item.id_siswa)
            .execute(&mut *tx)
            .await?;
            lulus_count += 1;
        } else if let Some(target_kelas) = item.id_kelas_tujuan.filter(|&k| k > 0) {
            let pk = make_kelas_siswa_pk(req.id_tp_tujuan, req.id_smt_tujuan, item.id_siswa);
            sqlx::query(
                "REPLACE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(pk)
            .bind(req.id_tp_tujuan)
            .bind(req.id_smt_tujuan)
            .bind(item.id_siswa)
            .bind(target_kelas)
            .execute(&mut *tx)
            .await?;
            naik_count += 1;
        }
    }

    tx.commit().await?;
    Ok((naik_count, lulus_count))
}
