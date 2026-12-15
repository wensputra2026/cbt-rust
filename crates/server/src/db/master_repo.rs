use crate::db::auth_repo::get_active_period;
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::legacy_codec::parse_json_or_php_serialized;
use cbt_shared::master::{
    DataMapelPayload, DataTahunPayload, EkstraItem, JurusanItem, KelasItem, KelompokMapelItem,
    MapelItem, SaveEkstraRequest, SaveJurusanRequest, SaveKelompokRequest, SaveMapelRequest,
    SemesterItem, TahunItem,
};
use sqlx::MySqlPool;

// === TAHUN PELAJARAN & SEMESTER ===

pub async fn get_datatahun(pool: &MySqlPool) -> AppResult<DataTahunPayload> {
    let tahun_rows = sqlx::query(
        "SELECT tp.id_tp, tp.tahun, tp.active,
                (SELECT COUNT(*) FROM master_kelas mk WHERE mk.id_tp = tp.id_tp) AS jml_kelas
         FROM master_tp tp
         ORDER BY tp.id_tp ASC",
    )
    .fetch_all(pool)
    .await?;

    let smt_rows = sqlx::query(
        "SELECT id_smt, smt, nama_smt, active FROM master_smt ORDER BY id_smt ASC",
    )
    .fetch_all(pool)
    .await?;

    let hari_efektif: Option<(Option<i32>,)> =
        sqlx::query_as("SELECT jml_hari_efektif FROM master_hari_efektif LIMIT 1")
            .fetch_optional(pool)
            .await?;

    Ok(DataTahunPayload {
        tahun_list: tahun_rows
            .into_iter()
            .map(|r| TahunItem {
                id_tp: get_i32(&r, "id_tp"),
                tahun: get_str(&r, "tahun"),
                active: get_i64(&r, "active") == 1,
                jumlah_kelas: get_i64(&r, "jml_kelas"),
            })
            .collect(),
        semester_list: smt_rows
            .into_iter()
            .map(|r| SemesterItem {
                id_smt: get_i32(&r, "id_smt"),
                smt: get_str(&r, "smt"),
                nama_smt: get_str(&r, "nama_smt"),
                active: get_i64(&r, "active") == 1,
            })
            .collect(),
        jml_hari_efektif: hari_efektif.and_then(|h| h.0).unwrap_or(0),
    })
}

pub async fn create_tahun(pool: &MySqlPool, tahun: &str) -> AppResult<i32> {
    let dup: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM master_tp WHERE tahun = ?")
        .bind(tahun.trim())
        .fetch_one(pool)
        .await?;
    if dup.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Tahun pelajaran '{}' sudah ada.",
            tahun.trim()
        )));
    }
    let res = sqlx::query("INSERT INTO master_tp (tahun, active) VALUES (?, 0)")
        .bind(tahun.trim())
        .execute(pool)
        .await?;
    Ok(res.last_insert_id() as i32)
}

pub async fn update_tahun(pool: &MySqlPool, id_tp: i32, tahun: &str) -> AppResult<()> {
    sqlx::query("UPDATE master_tp SET tahun = ? WHERE id_tp = ?")
        .bind(tahun.trim())
        .bind(id_tp)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn activate_tahun(pool: &MySqlPool, id_tp: i32) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE master_tp SET active = 0")
        .execute(&mut *tx)
        .await?;
    let res = sqlx::query("UPDATE master_tp SET active = 1 WHERE id_tp = ?")
        .bind(id_tp)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Tahun pelajaran tidak ditemukan.".into()));
    }
    tx.commit().await?;
    Ok(())
}

pub async fn activate_semester(pool: &MySqlPool, id_smt: i32) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE master_smt SET active = 0")
        .execute(&mut *tx)
        .await?;
    let res = sqlx::query("UPDATE master_smt SET active = 1 WHERE id_smt = ?")
        .bind(id_smt)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Semester tidak ditemukan.".into()));
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete_tahun(pool: &MySqlPool, id_tp: i32) -> AppResult<()> {
    let row = sqlx::query("SELECT active FROM master_tp WHERE id_tp = ? LIMIT 1")
        .bind(id_tp)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Tahun pelajaran tidak ditemukan.".into()))?;
    if get_i64(&row, "active") == 1 {
        return Err(AppError::BadRequest(
            "Tahun pelajaran aktif tidak dapat dihapus.".into(),
        ));
    }
    let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM master_kelas WHERE id_tp = ?")
        .bind(id_tp)
        .fetch_one(pool)
        .await?;
    if used.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Tahun pelajaran masih digunakan oleh {} kelas.",
            used.0
        )));
    }
    sqlx::query("DELETE FROM master_tp WHERE id_tp = ?")
        .bind(id_tp)
        .execute(pool)
        .await?;
    Ok(())
}

// === MATA PELAJARAN & KELOMPOK MAPEL ===

pub async fn get_datamapel(pool: &MySqlPool) -> AppResult<DataMapelPayload> {
    let kel_rows = sqlx::query(
        "SELECT id_kel_mapel, COALESCE(kode_kel_mapel,'') AS kode_kel_mapel,
                COALESCE(nama_kel_mapel,'') AS nama_kel_mapel,
                COALESCE(kategori,'') AS kategori,
                COALESCE(id_parent, 0) AS id_parent
         FROM master_kelompok_mapel
         ORDER BY id_parent ASC, kode_kel_mapel ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut kelompok_utama = Vec::new();
    let mut sub_kelompok = Vec::new();
    for r in kel_rows {
        let item = KelompokMapelItem {
            id_kel_mapel: get_i32(&r, "id_kel_mapel"),
            kode_kel_mapel: get_str(&r, "kode_kel_mapel"),
            nama_kel_mapel: get_str(&r, "nama_kel_mapel"),
            kategori: get_str(&r, "kategori"),
            id_parent: get_i32(&r, "id_parent"),
        };
        if item.id_parent == 0 {
            kelompok_utama.push(item);
        } else {
            sub_kelompok.push(item);
        }
    }

    let mapel_rows = sqlx::query(
        "SELECT id_mapel, nama_mapel, COALESCE(kode,'') AS kode, kelompok,
                urutan, urutan_tampil, status, deletable, mapel_agama
         FROM master_mapel
         ORDER BY kelompok ASC, COALESCE(urutan_tampil, urutan) ASC, nama_mapel ASC",
    )
    .fetch_all(pool)
    .await?;

    let mapel_list = mapel_rows
        .into_iter()
        .map(|r| MapelItem {
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            kode: get_str(&r, "kode"),
            kelompok: get_str(&r, "kelompok"),
            urutan: get_i32(&r, "urutan"),
            urutan_tampil: get_opt_i32(&r, "urutan_tampil"),
            status: get_i32(&r, "status"),
            deletable: get_i32(&r, "deletable"),
            mapel_agama: get_opt_str(&r, "mapel_agama"),
        })
        .collect();

    Ok(DataMapelPayload {
        kelompok_utama,
        sub_kelompok,
        mapel_list,
    })
}

pub async fn save_kelompok_mapel(pool: &MySqlPool, req: &SaveKelompokRequest) -> AppResult<i32> {
    let parent = req.id_parent.unwrap_or(0);
    if let Some(id) = req.id_kel_mapel.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE master_kelompok_mapel
             SET kode_kel_mapel = ?, nama_kel_mapel = ?, kategori = ?, id_parent = ?
             WHERE id_kel_mapel = ?",
        )
        .bind(req.kode_kel_mapel.trim())
        .bind(req.nama_kel_mapel.trim())
        .bind(req.kategori.trim())
        .bind(parent)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO master_kelompok_mapel (kode_kel_mapel, nama_kel_mapel, kategori, id_parent)
             VALUES (?, ?, ?, ?)",
        )
        .bind(req.kode_kel_mapel.trim())
        .bind(req.nama_kel_mapel.trim())
        .bind(req.kategori.trim())
        .bind(parent)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_kelompok_mapel(pool: &MySqlPool, id_kel: i32) -> AppResult<()> {
    let row = sqlx::query(
        "SELECT COALESCE(kode_kel_mapel,'') AS kode FROM master_kelompok_mapel WHERE id_kel_mapel = ? LIMIT 1",
    )
    .bind(id_kel)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Kelompok mapel tidak ditemukan.".into()))?;
    let kode = get_str(&row, "kode");

    let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM master_mapel WHERE kelompok = ?")
        .bind(&kode)
        .fetch_one(pool)
        .await?;
    if used.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Kelompok '{}' masih digunakan oleh {} mata pelajaran.",
            kode, used.0
        )));
    }
    sqlx::query("DELETE FROM master_kelompok_mapel WHERE id_kel_mapel = ?")
        .bind(id_kel)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn save_mapel(pool: &MySqlPool, req: &SaveMapelRequest) -> AppResult<i32> {
    let urutan = req.urutan_tampil.unwrap_or(0);
    let status = req.status.unwrap_or(1);
    let agama = req
        .mapel_agama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(id) = req.id_mapel.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE master_mapel
             SET nama_mapel = ?, kode = ?, kelompok = ?, urutan_tampil = ?, status = ?, mapel_agama = ?
             WHERE id_mapel = ?",
        )
        .bind(req.nama_mapel.trim())
        .bind(req.kode.trim())
        .bind(req.kelompok.trim())
        .bind(urutan)
        .bind(status)
        .bind(agama)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO master_mapel (nama_mapel, kode, kelompok, bobot_p, bobot_k, jenjang, urutan, status, deletable, urutan_tampil, mapel_agama)
             VALUES (?, ?, ?, 0, 0, 0, ?, ?, 1, ?, ?)",
        )
        .bind(req.nama_mapel.trim())
        .bind(req.kode.trim())
        .bind(req.kelompok.trim())
        .bind(urutan)
        .bind(status)
        .bind(urutan)
        .bind(agama)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_mapel_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu mata pelajaran.".into()));
    }
    let mut deleted = 0u64;
    for &id in ids {
        let used_bank: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_mapel_id = ?")
                .bind(id)
                .fetch_one(pool)
                .await?;
        if used_bank.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Mata pelajaran ID {} masih digunakan di {} bank soal.",
                id, used_bank.0
            )));
        }
        let res = sqlx::query("DELETE FROM master_mapel WHERE id_mapel = ? AND deletable = 1")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === JURUSAN & KELAS READ ENDPOINTS ===

pub async fn list_jurusan(pool: &MySqlPool) -> AppResult<Vec<JurusanItem>> {
    let rows = sqlx::query(
        "SELECT id_jurusan, nama_jurusan, COALESCE(kode_jurusan,'') AS kode_jurusan,
                COALESCE(mapel_peminatan,'') AS mapel_peminatan, status, deletable
         FROM master_jurusan
         ORDER BY id_jurusan ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let raw = get_str(&r, "mapel_peminatan");
            let peminatan = parse_json_or_php_serialized(&raw)
                .and_then(|v| v.as_array().cloned())
                .map(|arr| {
                    arr.into_iter()
                        .filter_map(|x| x.as_str().map(String::from).or_else(|| Some(x.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            JurusanItem {
                id_jurusan: get_i32(&r, "id_jurusan"),
                nama_jurusan: get_str(&r, "nama_jurusan"),
                kode_jurusan: get_str(&r, "kode_jurusan"),
                mapel_peminatan: peminatan,
                status: get_i32(&r, "status"),
                deletable: get_i32(&r, "deletable"),
            }
        })
        .collect())
}

pub async fn save_jurusan(pool: &MySqlPool, req: &SaveJurusanRequest) -> AppResult<i32> {
    let peminatan_json = serde_json::to_string(&req.mapel_peminatan)
        .unwrap_or_else(|_| "[]".to_string());
    let status = req.status.unwrap_or(1);

    if let Some(id) = req.id_jurusan.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE master_jurusan
             SET nama_jurusan = ?, kode_jurusan = ?, mapel_peminatan = ?, status = ?
             WHERE id_jurusan = ?",
        )
        .bind(req.nama_jurusan.trim())
        .bind(req.kode_jurusan.trim())
        .bind(&peminatan_json)
        .bind(status)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO master_jurusan (nama_jurusan, kode_jurusan, mapel_peminatan, status, deletable)
             VALUES (?, ?, ?, ?, 1)",
        )
        .bind(req.nama_jurusan.trim())
        .bind(req.kode_jurusan.trim())
        .bind(&peminatan_json)
        .bind(status)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_jurusan_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu jurusan.".into()));
    }
    let mut deleted = 0u64;
    for &id in ids {
        let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM master_kelas WHERE jurusan_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Jurusan ID {id} masih digunakan oleh {} kelas.",
                used.0
            )));
        }
        let res = sqlx::query("DELETE FROM master_jurusan WHERE id_jurusan = ? AND deletable = 1")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === EKSTRAKURIKULER ===

pub async fn list_ekstra(pool: &MySqlPool) -> AppResult<Vec<EkstraItem>> {
    let rows = sqlx::query(
        "SELECT id_ekstra, nama_ekstra, kode_ekstra, mapel_agama, mapel_gabungan
         FROM master_ekstra
         ORDER BY id_ekstra ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| EkstraItem {
            id_ekstra: get_i32(&r, "id_ekstra"),
            nama_ekstra: get_str(&r, "nama_ekstra"),
            kode_ekstra: get_str(&r, "kode_ekstra"),
            mapel_agama: get_opt_str(&r, "mapel_agama"),
            mapel_gabungan: get_opt_str(&r, "mapel_gabungan"),
        })
        .collect())
}

pub async fn save_ekstra(pool: &MySqlPool, req: &SaveEkstraRequest) -> AppResult<i32> {
    let agama = req.mapel_agama.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let gabungan = req.mapel_gabungan.as_deref().map(str::trim).filter(|s| !s.is_empty());

    if let Some(id) = req.id_ekstra.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE master_ekstra
             SET nama_ekstra = ?, kode_ekstra = ?, mapel_agama = ?, mapel_gabungan = ?
             WHERE id_ekstra = ?",
        )
        .bind(req.nama_ekstra.trim())
        .bind(req.kode_ekstra.trim())
        .bind(agama)
        .bind(gabungan)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO master_ekstra (nama_ekstra, kode_ekstra, mapel_agama, mapel_gabungan)
             VALUES (?, ?, ?, ?)",
        )
        .bind(req.nama_ekstra.trim())
        .bind(req.kode_ekstra.trim())
        .bind(agama)
        .bind(gabungan)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_ekstra(pool: &MySqlPool, id_ekstra: i32) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM master_ekstra WHERE id_ekstra = ?")
        .bind(id_ekstra)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Ekstrakurikuler tidak ditemukan.".into()));
    }
    Ok(())
}

pub async fn list_kelas_active(pool: &MySqlPool) -> AppResult<Vec<KelasItem>> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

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
