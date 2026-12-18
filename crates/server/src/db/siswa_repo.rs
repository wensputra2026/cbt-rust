use crate::auth::password::hash_password;
use crate::db::auth_repo::get_active_period;
use crate::db::kelas_repo::make_kelas_siswa_pk;
use crate::db::master_repo::list_kelas_active;
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::master::{
    AlumniRow, CreateAlumniRequest, DataAlumniPayload, GenerateAlumniRequest, SaveSiswaRequest,
    SiswaDetail, SiswaListRow, UpdateAlumniRequest,
};
use chrono::Utc;
use sqlx::MySqlPool;
use std::path::Path;
use uuid::Uuid;

/// Memastikan nilai `master_siswa.foto` benar-benar menunjuk ke file gambar yang ada
/// pada direktori `rust_uploads_dir` atau `legacy_uploads_dir`, agar UI tidak pernah
/// memicu 404 pada nilai legacy placeholder seperti NISN polos atau `siswa.png`.
pub fn resolve_siswa_foto_url(
    raw: Option<&str>,
    rust_uploads_dir: &str,
    legacy_uploads_dir: &str,
) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("siswa.png")
        || trimmed.eq_ignore_ascii_case("avatar.png")
        || trimmed.contains("..")
        || trimmed.contains('\\')
    {
        return None;
    }

    let cleaned = trimmed.trim_start_matches('/');
    let mut candidates: Vec<String> = Vec::new();
    if let Some(rel) = cleaned.strip_prefix("uploads/") {
        if !rel.is_empty() {
            candidates.push(rel.to_string());
        }
    } else if cleaned.contains('/') {
        candidates.push(cleaned.to_string());
    } else if cleaned.contains('.') {
        candidates.push(format!("foto_siswa/{cleaned}"));
    } else {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            candidates.push(format!("foto_siswa/{cleaned}.{ext}"));
        }
    }

    let rust_root = Path::new(rust_uploads_dir);
    let legacy_root = Path::new(legacy_uploads_dir);
    for rel in candidates {
        if rust_root.join(&rel).is_file() || legacy_root.join(&rel).is_file() {
            return Some(format!("/uploads/{rel}"));
        }
    }
    None
}

pub async fn list_siswa(
    pool: &MySqlPool,
    search: &str,
    id_kelas: Option<i32>,
    status_induk: Option<i32>,
    page: u32,
    per_page: u32,
) -> AppResult<(Vec<SiswaListRow>, u64)> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));
    let q = search.trim();
    let pat = format!("%{q}%");
    let offset = (page.saturating_sub(1) * per_page) as i64;
    let kls_filter = id_kelas.unwrap_or(0);
    let st_filter = status_induk.unwrap_or(1);

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*)
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         WHERE (? = 0 OR COALESCE(bi.status, 1) = ?)
           AND (? = 0 OR ks.id_kelas = ?)
           AND (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.nisn LIKE ? OR s.username LIKE ?)",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(st_filter)
    .bind(st_filter)
    .bind(kls_filter)
    .bind(kls_filter)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.jenis_kelamin, s.username, s.foto,
                ks.id_kelas, mk.nama_kelas, s.agama, s.hp, s.tahun_masuk,
                COALESCE(bi.status, 1) AS status_induk,
                CASE WHEN u.id IS NOT NULL THEN 1 ELSE 0 END AS has_account
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN users u ON u.username = s.username
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE (? = 0 OR COALESCE(bi.status, 1) = ?)
           AND (? = 0 OR ks.id_kelas = ?)
           AND (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.nisn LIKE ? OR s.username LIKE ?)
         ORDER BY mk.nama_kelas ASC, s.nama ASC
         LIMIT ? OFFSET ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(st_filter)
    .bind(st_filter)
    .bind(kls_filter)
    .bind(kls_filter)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(per_page as i64)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| SiswaListRow {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
            username: get_str(&r, "username"),
            id_kelas: get_opt_i32(&r, "id_kelas"),
            nama_kelas: get_opt_str(&r, "nama_kelas"),
            agama: get_opt_str(&r, "agama"),
            hp: get_opt_str(&r, "hp"),
            tahun_masuk: get_opt_str(&r, "tahun_masuk"),
            status_induk: get_i32(&r, "status_induk"),
            has_account: get_i64(&r, "has_account") == 1,
            foto: get_opt_str(&r, "foto"),
        })
        .collect();

    Ok((items, total.0.max(0) as u64))
}

pub async fn get_siswa_detail(pool: &MySqlPool, id_siswa: i32) -> AppResult<SiswaDetail> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let r = sqlx::query(
        "SELECT s.*, ks.id_kelas, mk.nama_kelas, COALESCE(bi.status, 1) AS status_induk
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE s.id_siswa = ?
         LIMIT 1",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(id_siswa)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Siswa tidak ditemukan.".into()))?;

    Ok(SiswaDetail {
        id_siswa: get_i32(&r, "id_siswa"),
        nis: get_str(&r, "nis"),
        nisn: get_str(&r, "nisn"),
        nama: get_str(&r, "nama"),
        jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
        username: get_str(&r, "username"),
        kelas_awal: get_i32(&r, "kelas_awal"),
        tahun_masuk: get_opt_str(&r, "tahun_masuk"),
        sekolah_asal: get_opt_str(&r, "sekolah_asal"),
        tempat_lahir: get_opt_str(&r, "tempat_lahir"),
        tanggal_lahir: get_opt_str(&r, "tanggal_lahir"),
        agama: get_opt_str(&r, "agama"),
        hp: get_opt_str(&r, "hp"),
        email: get_opt_str(&r, "email"),
        foto: get_opt_str(&r, "foto"),
        alamat: get_opt_str(&r, "alamat"),
        rt: get_opt_str(&r, "rt"),
        rw: get_opt_str(&r, "rw"),
        kelurahan: get_opt_str(&r, "kelurahan"),
        kecamatan: get_opt_str(&r, "kecamatan"),
        kabupaten: None,
        provinsi: get_opt_str(&r, "provinsi"),
        kode_pos: get_opt_i32(&r, "kode_pos"),
        nama_ayah: get_opt_str(&r, "nama_ayah"),
        pekerjaan_ayah: get_opt_str(&r, "pekerjaan_ayah"),
        nohp_ayah: get_opt_str(&r, "nohp_ayah"),
        nama_ibu: get_opt_str(&r, "nama_ibu"),
        pekerjaan_ibu: get_opt_str(&r, "pekerjaan_ibu"),
        nohp_ibu: get_opt_str(&r, "nohp_ibu"),
        nama_wali: get_opt_str(&r, "nama_wali"),
        nohp_wali: get_opt_str(&r, "nohp_wali"),
        nik: get_str(&r, "nik"),
        warga_negara: get_str(&r, "warga_negara"),
        uid: get_str(&r, "uid"),
        id_kelas: get_opt_i32(&r, "id_kelas"),
        nama_kelas: get_opt_str(&r, "nama_kelas"),
        status_induk: get_i32(&r, "status_induk"),
    })
}

pub async fn save_siswa(pool: &MySqlPool, req: &SaveSiswaRequest) -> AppResult<i32> {
    let period = get_active_period(pool).await?;
    let mut tx = pool.begin().await?;

    let id_siswa = if let Some(id) = req.id_siswa.filter(|&x| x > 0) {
        let cur_row = sqlx::query("SELECT username FROM master_siswa WHERE id_siswa = ? LIMIT 1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound("Data siswa tidak ditemukan.".into()))?;
        let old_uname = get_str(&cur_row, "username");
        let new_uname = req.username.trim();
        if !new_uname.eq_ignore_ascii_case(&old_uname) {
            let clash: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
                .bind(new_uname)
                .fetch_one(&mut *tx)
                .await?;
            if clash.0 > 0 {
                return Err(AppError::Conflict(format!(
                    "Username '{new_uname}' sudah digunakan akun lain."
                )));
            }
        }

        sqlx::query(
            "UPDATE master_siswa
             SET nis = ?, nisn = ?, nama = ?, jenis_kelamin = COALESCE(?, jenis_kelamin), username = ?,
                 kelas_awal = COALESCE(?, kelas_awal),
                 tahun_masuk = COALESCE(?, tahun_masuk),
                 sekolah_asal = COALESCE(?, sekolah_asal),
                 tempat_lahir = COALESCE(?, tempat_lahir),
                 tanggal_lahir = COALESCE(?, tanggal_lahir),
                 agama = COALESCE(?, agama),
                 hp = COALESCE(?, hp),
                 email = COALESCE(?, email),
                 alamat = COALESCE(?, alamat),
                 nama_ayah = COALESCE(?, nama_ayah),
                 nama_ibu = COALESCE(?, nama_ibu),
                 nama_wali = COALESCE(?, nama_wali),
                 nik = COALESCE(NULLIF(?, ''), nik),
                 warga_negara = COALESCE(NULLIF(?, ''), warga_negara)
             WHERE id_siswa = ?",
        )
        .bind(req.nis.trim())
        .bind(req.nisn.trim())
        .bind(req.nama.trim())
        .bind(req.jenis_kelamin.as_deref())
        .bind(new_uname)
        .bind(req.kelas_awal)
        .bind(req.tahun_masuk.as_deref())
        .bind(req.sekolah_asal.as_deref())
        .bind(req.tempat_lahir.as_deref())
        .bind(req.tanggal_lahir.as_deref())
        .bind(req.agama.as_deref())
        .bind(req.hp.as_deref())
        .bind(req.email.as_deref())
        .bind(req.alamat.as_deref())
        .bind(req.nama_ayah.as_deref())
        .bind(req.nama_ibu.as_deref())
        .bind(req.nama_wali.as_deref())
        .bind(req.nik.as_deref().unwrap_or(""))
        .bind(req.warga_negara.as_deref().unwrap_or(""))
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if let Some(st) = req.status_induk {
            sqlx::query("UPDATE buku_induk SET status = ? WHERE id_siswa = ?")
                .bind(st)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }

        if !new_uname.eq_ignore_ascii_case(&old_uname) {
            sqlx::query(
                "UPDATE users u
                 INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 3
                 SET u.username = ?
                 WHERE u.username = ?",
            )
            .bind(new_uname)
            .bind(&old_uname)
            .execute(&mut *tx)
            .await?;
        }

        if let Some(pwd) = req.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query("UPDATE master_siswa SET password = ? WHERE id_siswa = ?")
                .bind(pwd)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            if let Ok(hashed) = hash_password(pwd) {
                sqlx::query(
                    "UPDATE users u
                     INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 3
                     SET u.password = ?
                     WHERE u.username = ?",
                )
                .bind(&hashed)
                .bind(new_uname)
                .execute(&mut *tx)
                .await?;
            }
        }
        id
    } else {
        let dup: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM master_siswa WHERE nis = ? OR username = ?",
        )
        .bind(req.nis.trim())
        .bind(req.username.trim())
        .fetch_one(&mut *tx)
        .await?;
        let u_dup: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
            .bind(req.username.trim())
            .fetch_one(&mut *tx)
            .await?;
        if dup.0 > 0 || u_dup.0 > 0 {
            return Err(AppError::Conflict(
                "NIS atau username siswa sudah terdaftar.".into(),
            ));
        }

        let uid = Uuid::new_v4().to_string();
        let raw_pwd = req
            .password
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(req.nis.trim());

        let res = sqlx::query(
            "INSERT INTO master_siswa
             (nisn, nis, nama, jenis_kelamin, username, password, kelas_awal, tahun_masuk,
              sekolah_asal, tempat_lahir, tanggal_lahir, agama, hp, email, foto, alamat,
              nama_ayah, nama_ibu, nama_wali, nik, warga_negara, uid)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'siswa.png', ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.nisn.trim())
        .bind(req.nis.trim())
        .bind(req.nama.trim())
        .bind(req.jenis_kelamin.as_deref().unwrap_or("L"))
        .bind(req.username.trim())
        .bind(raw_pwd)
        .bind(req.kelas_awal.unwrap_or(10))
        .bind(req.tahun_masuk.as_deref().unwrap_or(""))
        .bind(req.sekolah_asal.as_deref())
        .bind(req.tempat_lahir.as_deref())
        .bind(req.tanggal_lahir.as_deref())
        .bind(req.agama.as_deref())
        .bind(req.hp.as_deref())
        .bind(req.email.as_deref())
        .bind(req.alamat.as_deref())
        .bind(req.nama_ayah.as_deref())
        .bind(req.nama_ibu.as_deref())
        .bind(req.nama_wali.as_deref())
        .bind(req.nik.as_deref().unwrap_or(""))
        .bind(req.warga_negara.as_deref().unwrap_or("WNI"))
        .bind(&uid)
        .execute(&mut *tx)
        .await?;

        let new_id = res.last_insert_id() as i32;

        sqlx::query(
            "INSERT INTO buku_induk (id_siswa, uid, status) VALUES (?, ?, ?)",
        )
        .bind(new_id)
        .bind(&uid)
        .bind(req.status_induk.unwrap_or(1))
        .execute(&mut *tx)
        .await?;

        if req.create_account.unwrap_or(true) {
            let hashed = hash_password(raw_pwd)
                .map_err(|e| AppError::Internal(format!("Gagal hash password siswa: {e}")))?;
            let now = Utc::now().timestamp() as u32;
            let u_exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
                .bind(req.username.trim())
                .fetch_one(&mut *tx)
                .await?;
            if u_exists.0 == 0 {
                let u_res = sqlx::query(
                    "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
                     VALUES ('127.0.0.1', ?, ?, ?, ?, 1, ?, '')",
                )
                .bind(req.username.trim())
                .bind(&hashed)
                .bind(req.email.as_deref().unwrap_or(""))
                .bind(now)
                .bind(req.nama.trim())
                .execute(&mut *tx)
                .await?;
                let uid_int = u_res.last_insert_id() as u32;
                sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 3)")
                    .bind(uid_int)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        new_id
    };

    // Jika kelas dipilih, masukkan ke kelas_siswa periode aktif
    if let (Some(kls), Some(p)) = (req.id_kelas.filter(|&k| k > 0), period) {
        let pk = make_kelas_siswa_pk(p.id_tp, p.id_smt, id_siswa);
        sqlx::query(
            "REPLACE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(pk)
        .bind(p.id_tp)
        .bind(p.id_smt)
        .bind(id_siswa)
        .bind(kls)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(id_siswa)
}

pub async fn delete_siswa_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu siswa.".into()));
    }
    let mut tx = pool.begin().await?;
    let mut deleted = 0u64;
    for &id in ids {
        let has_exam: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_siswa WHERE id_siswa = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        if has_exam.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Siswa ID {id} memiliki {} riwayat ujian CBT. Ubah status buku induk menjadi Pindah/Keluar/Alumni sebagai gantinya.",
                has_exam.0
            )));
        }
        sqlx::query("DELETE FROM kelas_siswa WHERE id_siswa = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM buku_induk WHERE id_siswa = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let res = sqlx::query("DELETE FROM master_siswa WHERE id_siswa = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        deleted += res.rows_affected();
    }
    tx.commit().await?;
    Ok(deleted)
}

// === DATA ALUMNI ===

/// Mengambil payload lengkap halaman Alumni & Kelulusan (paritas penuh `Dataalumni.php::index`).
pub async fn get_dataalumni_payload(
    pool: &MySqlPool,
    filter: i32,
    tahun_lulus: Option<i32>,
    kelas_akhir: Option<&str>,
    search: &str,
) -> AppResult<DataAlumniPayload> {
    let filter_status = match filter {
        2 | 3 | 4 => filter,
        _ => 2,
    };

    let period = get_active_period(pool).await?;
    let tp_active_id = period.as_ref().map(|p| p.id_tp).unwrap_or(0);
    let tp_active_tahun = period
        .as_ref()
        .map(|p| p.tahun.clone())
        .unwrap_or_default();

    // Cari TP sebelumnya (paritas Dashboard_model::getTpBefore)
    let tp_before: Option<(i32, String)> = if tp_active_id > 0 {
        sqlx::query_as(
            "SELECT id_tp, tahun FROM master_tp WHERE id_tp < ? ORDER BY id_tp DESC LIMIT 1",
        )
        .bind(tp_active_id)
        .fetch_optional(pool)
        .await?
    } else {
        None
    };

    // Hitung siswa kelas XII pada TP sebelumnya yang belum diluluskan dan belum masuk TP aktif
    let jumlah_lulus_pending: i64 = if let Some((tp_prev_id, _)) = tp_before {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(DISTINCT ks.id_siswa)
             FROM kelas_siswa ks
             INNER JOIN master_kelas mk ON ks.id_kelas = mk.id_kelas
             LEFT JOIN buku_induk bi ON ks.id_siswa = bi.id_siswa
             WHERE ks.id_tp = ?
               AND (mk.level_id = '12' OR mk.level_id = 'XII' OR mk.nama_kelas LIKE 'XII%')
               AND (bi.status IS NULL OR bi.status = 1)
               AND ks.id_siswa NOT IN (SELECT id_siswa FROM kelas_siswa WHERE id_tp = ?)",
        )
        .bind(tp_prev_id)
        .bind(tp_active_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    } else {
        0
    };

    let tahun_rows: Vec<(i32,)> = sqlx::query_as(
        "SELECT DISTINCT tahun_lulus
         FROM buku_induk
         WHERE status = ? AND tahun_lulus IS NOT NULL AND tahun_lulus != 0
         ORDER BY tahun_lulus DESC",
    )
    .bind(filter_status)
    .fetch_all(pool)
    .await?;
    let tahun_lulus_list: Vec<i32> = tahun_rows.into_iter().map(|(t,)| t).collect();

    let kelas_rows: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT kelas_akhir
         FROM buku_induk
         WHERE status = ? AND kelas_akhir IS NOT NULL AND kelas_akhir != ''
         ORDER BY kelas_akhir ASC",
    )
    .bind(filter_status)
    .fetch_all(pool)
    .await?;
    let kelas_akhir_list: Vec<String> = kelas_rows.into_iter().map(|(k,)| k).collect();

    let q = search.trim();
    let pat = format!("%{q}%");
    let tl = tahun_lulus.unwrap_or(0);
    let ka = kelas_akhir.unwrap_or("").trim();

    let rows = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.jenis_kelamin, s.foto,
                bi.tahun_lulus, bi.kelas_akhir, bi.no_ijazah,
                bi.tgl_pindah, bi.pindah_ke, bi.alasan_pindah,
                bi.lanjut_ke, bi.bekerja_di, bi.catatan_penting,
                COALESCE(bi.status, ?) AS status
         FROM buku_induk bi
         INNER JOIN master_siswa s ON s.id_siswa = bi.id_siswa
         WHERE bi.status = ?
           AND (? = 0 OR bi.tahun_lulus = ?)
           AND (? = '' OR bi.kelas_akhir = ?)
           AND (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.nisn LIKE ? OR COALESCE(bi.no_ijazah, '') LIKE ? OR COALESCE(bi.kelas_akhir, '') LIKE ?)
         ORDER BY bi.tahun_lulus DESC, bi.kelas_akhir ASC, s.nama ASC",
    )
    .bind(filter_status)
    .bind(filter_status)
    .bind(tl)
    .bind(tl)
    .bind(ka)
    .bind(ka)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .fetch_all(pool)
    .await?;

    let alumnis = rows
        .into_iter()
        .map(|r| AlumniRow {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
            foto: get_opt_str(&r, "foto"),
            tahun_lulus: get_opt_i32(&r, "tahun_lulus"),
            kelas_akhir: get_opt_str(&r, "kelas_akhir"),
            no_ijazah: get_opt_str(&r, "no_ijazah"),
            tgl_pindah: get_opt_str(&r, "tgl_pindah"),
            pindah_ke: get_opt_str(&r, "pindah_ke"),
            alasan_pindah: get_opt_str(&r, "alasan_pindah"),
            lanjut_ke: get_opt_str(&r, "lanjut_ke"),
            bekerja_di: get_opt_str(&r, "bekerja_di"),
            catatan_penting: get_opt_str(&r, "catatan_penting"),
            status: get_i32(&r, "status"),
        })
        .collect();

    let kelas_aktif_list = list_kelas_active(pool).await.unwrap_or_default();

    Ok(DataAlumniPayload {
        alumnis,
        filter: filter_status,
        tahun_lulus_list,
        kelas_akhir_list,
        tp_active_tahun,
        tp_before_tahun: tp_before.map(|(_, t)| t),
        jumlah_lulus_pending,
        kelas_aktif_list,
    })
}

pub async fn generate_alumni(pool: &MySqlPool, req: &GenerateAlumniRequest) -> AppResult<u64> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif tidak ditemukan.".into()))?;

    let mut tx = pool.begin().await?;
    let mut total = 0u64;

    if req.auto_from_tp_before || req.kelas_ids.is_empty() {
        let tp_before: Option<(i32, String)> = sqlx::query_as(
            "SELECT id_tp, tahun FROM master_tp WHERE id_tp < ? ORDER BY id_tp DESC LIMIT 1",
        )
        .bind(period.id_tp)
        .fetch_optional(&mut *tx)
        .await?;

        let Some((tp_prev_id, tp_prev_tahun)) = tp_before else {
            return Err(AppError::BadRequest(
                "Tahun pelajaran sebelumnya tidak ditemukan untuk Generate Alumni otomatis.".into(),
            ));
        };

        let tahun_lulus = if req.tahun_lulus > 2000 {
            req.tahun_lulus
        } else {
            tp_prev_tahun
                .split('/')
                .nth(1)
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or_else(|| {
                    chrono::Local::now()
                        .format("%Y")
                        .to_string()
                        .parse()
                        .unwrap_or(2026)
                })
        };

        let eligible: Vec<(i32, String, String)> = sqlx::query_as(
            "SELECT DISTINCT ms.id_siswa, COALESCE(ms.username, ''), mk.nama_kelas
             FROM master_siswa ms
             INNER JOIN kelas_siswa ks ON ks.id_siswa = ms.id_siswa
             INNER JOIN master_kelas mk ON ks.id_kelas = mk.id_kelas
             LEFT JOIN buku_induk bi ON bi.id_siswa = ms.id_siswa
             WHERE ks.id_tp = ?
               AND (mk.level_id = '12' OR mk.level_id = 'XII' OR mk.nama_kelas LIKE 'XII%')
               AND (bi.status IS NULL OR bi.status = 1)
               AND ms.id_siswa NOT IN (
                   SELECT id_siswa FROM kelas_siswa WHERE id_tp = ?
               )",
        )
        .bind(tp_prev_id)
        .bind(period.id_tp)
        .fetch_all(&mut *tx)
        .await?;

        for (id_siswa, username, nama_kelas) in eligible {
            let exists: Option<(i32,)> =
                sqlx::query_as("SELECT id_siswa FROM buku_induk WHERE id_siswa = ? LIMIT 1")
                    .bind(id_siswa)
                    .fetch_optional(&mut *tx)
                    .await?;
            if exists.is_some() {
                sqlx::query(
                    "UPDATE buku_induk SET status = 2, kelas_akhir = ?, tahun_lulus = ? WHERE id_siswa = ?",
                )
                .bind(&nama_kelas)
                .bind(tahun_lulus)
                .bind(id_siswa)
                .execute(&mut *tx)
                .await?;
            } else {
                let uid = format!("alm-{id_siswa}");
                sqlx::query(
                    "INSERT INTO buku_induk (id_siswa, uid, status, kelas_akhir, tahun_lulus)
                     VALUES (?, ?, 2, ?, ?)",
                )
                .bind(id_siswa)
                .bind(&uid)
                .bind(&nama_kelas)
                .bind(tahun_lulus)
                .execute(&mut *tx)
                .await?;
            }
            if !username.trim().is_empty() {
                sqlx::query("UPDATE users SET active = 0 WHERE username = ?")
                    .bind(&username)
                    .execute(&mut *tx)
                    .await?;
            }
            total += 1;
        }
    } else {
        let tahun_lulus = if req.tahun_lulus > 2000 {
            req.tahun_lulus
        } else {
            chrono::Local::now()
                .format("%Y")
                .to_string()
                .parse()
                .unwrap_or(2026)
        };

        for &kls_id in &req.kelas_ids {
            let nama_kelas: Option<(String,)> =
                sqlx::query_as("SELECT nama_kelas FROM master_kelas WHERE id_kelas = ? LIMIT 1")
                    .bind(kls_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            let kelas_str = nama_kelas.map(|x| x.0).unwrap_or_default();

            let res = sqlx::query(
                "UPDATE buku_induk bi
                 INNER JOIN kelas_siswa ks ON ks.id_siswa = bi.id_siswa
                 SET bi.status = 2, bi.tahun_lulus = ?, bi.kelas_akhir = ?
                 WHERE ks.id_kelas = ? AND ks.id_tp = ? AND ks.id_smt = ?",
            )
            .bind(tahun_lulus)
            .bind(&kelas_str)
            .bind(kls_id)
            .bind(period.id_tp)
            .bind(period.id_smt)
            .execute(&mut *tx)
            .await?;
            total += res.rows_affected();

            sqlx::query(
                "UPDATE users u
                 INNER JOIN master_siswa s ON s.username = u.username
                 INNER JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa
                 SET u.active = 0
                 WHERE ks.id_kelas = ? AND ks.id_tp = ? AND ks.id_smt = ?",
            )
            .bind(kls_id)
            .bind(period.id_tp)
            .bind(period.id_smt)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(total)
}

pub async fn create_alumni(pool: &MySqlPool, req: &CreateAlumniRequest) -> AppResult<i32> {
    let nama = req.nama.trim();
    let nis = req.nis.as_deref().unwrap_or("").trim();
    let nisn = req.nisn.as_deref().unwrap_or("").trim();
    let jk = req.jenis_kelamin.trim();
    let kelas_akhir = req.kelas_akhir.trim();
    let no_ijazah = req
        .no_ijazah
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let uid = Uuid::new_v4().to_string();
    let uname = if !nis.is_empty() {
        format!("alumni_{nis}_{}", &uid[..6])
    } else {
        format!("alumni_{}", &uid[..10])
    };

    let mut tx = pool.begin().await?;
    let ins = sqlx::query(
        "INSERT INTO master_siswa
            (nisn, nis, nama, jenis_kelamin, username, password, kelas_awal, tahun_masuk, uid, status_keluarga, nik, warga_negara)
         VALUES (?, ?, ?, ?, ?, '', 10, ?, ?, '1', '', 'Indonesia')",
    )
    .bind(nisn)
    .bind(if nis.is_empty() {
        &uname[..12.min(uname.len())]
    } else {
        nis
    })
    .bind(nama)
    .bind(jk)
    .bind(&uname)
    .bind(req.tahun_lulus.saturating_sub(3).to_string())
    .bind(&uid)
    .execute(&mut *tx)
    .await?;
    let new_id = ins.last_insert_id() as i32;

    sqlx::query(
        "INSERT INTO buku_induk (id_siswa, uid, status, tahun_lulus, kelas_akhir, no_ijazah)
         VALUES (?, ?, 2, ?, ?, ?)",
    )
    .bind(new_id)
    .bind(&uid)
    .bind(req.tahun_lulus)
    .bind(kelas_akhir)
    .bind(no_ijazah)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(new_id)
}

pub async fn update_alumni(pool: &MySqlPool, req: &UpdateAlumniRequest) -> AppResult<()> {
    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT id_siswa FROM buku_induk WHERE id_siswa = ? LIMIT 1")
            .bind(req.id_siswa)
            .fetch_optional(pool)
            .await?;

    if exists.is_some() {
        sqlx::query(
            "UPDATE buku_induk
             SET tahun_lulus = ?, no_ijazah = ?, kelas_akhir = ?,
                 lanjut_ke = ?, bekerja_di = ?, catatan_penting = COALESCE(?, catatan_penting)
             WHERE id_siswa = ?",
        )
        .bind(req.tahun_lulus)
        .bind(req.no_ijazah.as_deref())
        .bind(req.kelas_akhir.as_deref())
        .bind(req.lanjut_ke.as_deref())
        .bind(req.bekerja_di.as_deref())
        .bind(req.catatan_penting.as_deref())
        .bind(req.id_siswa)
        .execute(pool)
        .await?;
    } else {
        let uid = format!("alm-{}", req.id_siswa);
        sqlx::query(
            "INSERT INTO buku_induk
                (id_siswa, uid, status, tahun_lulus, no_ijazah, kelas_akhir, lanjut_ke, bekerja_di, catatan_penting)
             VALUES (?, ?, 2, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.id_siswa)
        .bind(&uid)
        .bind(req.tahun_lulus)
        .bind(req.no_ijazah.as_deref())
        .bind(req.kelas_akhir.as_deref())
        .bind(req.lanjut_ke.as_deref())
        .bind(req.bekerja_di.as_deref())
        .bind(req.catatan_penting.as_deref())
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Paritas penuh `Dataalumni.php::batalkan`: set `buku_induk.status = 1`, kosongkan `tahun_lulus` & `no_ijazah`,
/// serta aktifkan kembali akun login siswa di tabel `users`.
pub async fn batalkan_alumni(pool: &MySqlPool, id_siswa: i32) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT id_siswa FROM buku_induk WHERE id_siswa = ? LIMIT 1")
            .bind(id_siswa)
            .fetch_optional(&mut *tx)
            .await?;

    if exists.is_some() {
        sqlx::query(
            "UPDATE buku_induk SET status = 1, tahun_lulus = NULL, no_ijazah = NULL WHERE id_siswa = ?",
        )
        .bind(id_siswa)
        .execute(&mut *tx)
        .await?;
    } else {
        let uid = format!("sis-{id_siswa}");
        sqlx::query("INSERT INTO buku_induk (id_siswa, uid, status) VALUES (?, ?, 1)")
            .bind(id_siswa)
            .bind(&uid)
            .execute(&mut *tx)
            .await?;
    }

    let uname: Option<(String,)> =
        sqlx::query_as("SELECT COALESCE(username, '') FROM master_siswa WHERE id_siswa = ? LIMIT 1")
            .bind(id_siswa)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some((u,)) = uname {
        if !u.trim().is_empty() {
            sqlx::query("UPDATE users SET active = 1 WHERE username = ?")
                .bind(&u)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

/// Paritas penuh `Dataalumni.php::delete` (non-destruktif): set `buku_induk.status = 0` dan `users.active = 0`.
pub async fn delete_alumni(pool: &MySqlPool, id_siswa: i32) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT id_siswa FROM buku_induk WHERE id_siswa = ? LIMIT 1")
            .bind(id_siswa)
            .fetch_optional(&mut *tx)
            .await?;

    if exists.is_some() {
        sqlx::query("UPDATE buku_induk SET status = 0 WHERE id_siswa = ?")
            .bind(id_siswa)
            .execute(&mut *tx)
            .await?;
    } else {
        let uid = format!("del-{id_siswa}");
        sqlx::query("INSERT INTO buku_induk (id_siswa, uid, status) VALUES (?, ?, 0)")
            .bind(id_siswa)
            .bind(&uid)
            .execute(&mut *tx)
            .await?;
    }

    let uname: Option<(String,)> =
        sqlx::query_as("SELECT COALESCE(username, '') FROM master_siswa WHERE id_siswa = ? LIMIT 1")
            .bind(id_siswa)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some((u,)) = uname {
        if !u.trim().is_empty() {
            sqlx::query("UPDATE users SET active = 0 WHERE username = ?")
                .bind(&u)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

pub async fn update_siswa_foto(
    pool: &MySqlPool,
    id_siswa: i32,
    foto: Option<&str>,
) -> AppResult<()> {
    let row = sqlx::query("SELECT COALESCE(username,'') AS username FROM master_siswa WHERE id_siswa = ? LIMIT 1")
        .bind(id_siswa)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Data siswa tidak ditemukan.".into()))?;
    let uname = get_str(&row, "username");
    sqlx::query("UPDATE master_siswa SET foto = ? WHERE id_siswa = ?")
        .bind(foto)
        .bind(id_siswa)
        .execute(pool)
        .await?;
    if !uname.trim().is_empty() {
        let _ = sqlx::query("UPDATE users SET foto = ? WHERE username = ?")
            .bind(foto)
            .bind(uname.trim())
            .execute(pool)
            .await;
    }
    Ok(())
}
