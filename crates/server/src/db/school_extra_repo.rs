use crate::db::auth_repo::get_active_period;
use crate::db::cbt_bank_repo::resolve_guru_id_for_user;
use crate::db::master_repo::{get_datamapel, list_kelas_active};
use crate::db::siswa_repo::get_siswa_detail;
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::UserRole;
use cbt_shared::master::{KelasItem, SiswaSimpleItem};
use cbt_shared::school_extra::{
    Base64ConvertResult, BukuIndukRow, DbManagerPayload, DbTableStat, ElearningJadwalPayload,
    ElearningRekapRow, GuruProfileDto, JadwalMapelRow, KelasStrukturDto, LibraryItem, LogMateriRow,
    MateriPayload, MateriTugasItem, RaporAdminSettingDto, RaporKkmRow, RaporNilaiAkhirRow,
    RaporPayload, SafeClearLogRequest, SaveGuruProfileRequest, SaveJadwalMapelRequest,
    SaveKelasStrukturRequest, SaveLibraryRequest, SaveMateriTugasRequest, SaveNilaiMateriRequest,
    SaveRaporKkmRequest, SaveRaporNilaiRequest, SaveWaliCatatanRequest, SiswaCatatanItem,
    SiswaSelfPayload, WaliCatatanRow, WaliPayload,
};
use base64::Engine;
use chrono::{Local, NaiveDate, NaiveDateTime, NaiveTime};
use sqlx::{Column, MySqlPool, Row, TypeInfo, ValueRef};
use std::path::Path;

// === 1. PROFIL GURU & PROFIL SISWA ===

pub async fn get_guru_self_profile(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
) -> AppResult<GuruProfileDto> {
    let r = sqlx::query(
        "SELECT * FROM master_guru WHERE id_user = ? OR username = ? LIMIT 1",
    )
    .bind(user_id as i32)
    .bind(username)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Profil guru tidak ditemukan.".into()))?;

    Ok(GuruProfileDto {
        id_guru: get_i32(&r, "id_guru"),
        nip: get_str(&r, "nip"),
        nama_guru: get_str(&r, "nama_guru"),
        kode_guru: get_opt_str(&r, "kode_guru"),
        username: get_str(&r, "username"),
        email: get_opt_str(&r, "email"),
        no_hp: get_opt_str(&r, "no_hp"),
        jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
        agama: get_opt_str(&r, "agama"),
        tempat_lahir: get_opt_str(&r, "tempat_lahir"),
        tgl_lahir: get_opt_str(&r, "tgl_lahir"),
        alamat_jalan: get_opt_str(&r, "alamat_jalan"),
        nuptk: get_opt_str(&r, "nuptk"),
        jenis_ptk: get_opt_str(&r, "jenis_ptk"),
        tgs_tambahan: get_opt_str(&r, "tgs_tambahan"),
        status_aktif: get_opt_str(&r, "status_aktif"),
        foto: get_opt_str(&r, "foto"),
    })
}

pub async fn save_guru_self_profile(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
    req: &SaveGuruProfileRequest,
) -> AppResult<()> {
    let g = get_guru_self_profile(pool, user_id, username).await?;
    sqlx::query(
        "UPDATE master_guru
         SET nama_guru = ?, email = ?, no_hp = ?, tempat_lahir = ?,
             tgl_lahir = NULLIF(?, ''), agama = ?, alamat_jalan = ?, nuptk = ?
         WHERE id_guru = ?",
    )
    .bind(req.nama_guru.trim())
    .bind(req.email.as_deref())
    .bind(req.no_hp.as_deref())
    .bind(req.tempat_lahir.as_deref())
    .bind(req.tgl_lahir.as_deref().unwrap_or(""))
    .bind(req.agama.as_deref())
    .bind(req.alamat_jalan.as_deref())
    .bind(req.nuptk.as_deref())
    .bind(g.id_guru)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_siswa_self_payload(
    pool: &MySqlPool,
    username: &str,
) -> AppResult<SiswaSelfPayload> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let srow: (i32,) = sqlx::query_as("SELECT id_siswa FROM master_siswa WHERE username = ? LIMIT 1")
        .bind(username)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Profil siswa tidak ditemukan.".into()))?;

    let detail = get_siswa_detail(pool, srow.0).await?;
    let kls_id = detail.id_kelas.unwrap_or(0);

    let cat_rows = sqlx::query(
        "SELECT id_catatan, type, level, DATE_FORMAT(tgl, '%Y-%m-%d %H:%i') AS tgl, text
         FROM kelas_catatan_wali
         WHERE id_tp = ? AND id_smt = ? AND (id_siswa = ? OR (type = 1 AND id_kelas = ?))
         ORDER BY id_catatan DESC LIMIT 50",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(srow.0)
    .bind(kls_id)
    .fetch_all(pool)
    .await?;

    let catatan = cat_rows
        .into_iter()
        .map(|r| SiswaCatatanItem {
            id_catatan: get_i32(&r, "id_catatan"),
            tgl: get_str(&r, "tgl"),
            text: get_str(&r, "text"),
            level: get_str(&r, "level"),
            cat_type: get_i32(&r, "type"),
        })
        .collect();

    let pustaka = list_libraries(pool).await?;

    Ok(SiswaSelfPayload {
        detail,
        catatan,
        pustaka,
    })
}

// === 2. WALI KELAS ===

async fn resolve_wali_kelas_list(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
) -> AppResult<Vec<KelasItem>> {
    let all = list_kelas_active(pool).await?;
    if role == UserRole::Admin {
        return Ok(all);
    }
    let gid = resolve_guru_id_for_user(pool, user_id, username).await?;
    Ok(all
        .into_iter()
        .filter(|k| k.guru_id.is_some() && k.guru_id == gid)
        .collect())
}

pub async fn get_wali_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_kelas: Option<i32>,
) -> AppResult<WaliPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let kelas_list = resolve_wali_kelas_list(pool, role, user_id, username).await?;
    if role == UserRole::Guru && kelas_list.is_empty() {
        return Err(AppError::Forbidden(
            "Hanya Wali Kelas atau Administrator yang dapat mengakses modul ini.".into(),
        ));
    }
    let target_kls = id_kelas
        .filter(|&x| x > 0)
        .and_then(|id| kelas_list.iter().find(|k| k.id_kelas == id).cloned())
        .or_else(|| kelas_list.first().cloned());

    let mut siswa_list = Vec::new();
    let mut struktur = None;
    let mut catatan_list = Vec::new();

    if let Some(ref k) = target_kls {
        let srows = sqlx::query(
            "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.jenis_kelamin
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN buku_induk bi ON bi.id_siswa = s.id_siswa AND bi.status = 1
             WHERE ks.id_kelas = ? AND ks.id_tp = ? AND ks.id_smt = ?
             ORDER BY s.nama ASC",
        )
        .bind(k.id_kelas)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .fetch_all(pool)
        .await?;

        siswa_list = srows
            .into_iter()
            .map(|r| SiswaSimpleItem {
                id_siswa: get_i32(&r, "id_siswa"),
                nis: get_str(&r, "nis"),
                nisn: get_str(&r, "nisn"),
                nama: get_str(&r, "nama"),
                jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
                nama_kelas: Some(k.nama_kelas.clone()),
            })
            .collect();

        let st_row = sqlx::query("SELECT * FROM kelas_struktur WHERE id_kelas = ? LIMIT 1")
            .bind(k.id_kelas)
            .fetch_optional(pool)
            .await?;

        struktur = Some(if let Some(sr) = st_row {
            KelasStrukturDto {
                id_kelas: k.id_kelas,
                nama_kelas: k.nama_kelas.clone(),
                ketua: get_opt_i32(&sr, "ketua"),
                wakil_ketua: get_opt_i32(&sr, "wakil_ketua"),
                sekretaris_1: get_opt_i32(&sr, "sekretaris_1"),
                sekretaris_2: get_opt_i32(&sr, "sekretaris_2"),
                bendahara_1: get_opt_i32(&sr, "bendahara_1"),
                bendahara_2: get_opt_i32(&sr, "bendahara_2"),
                sie_keamanan: get_opt_i32(&sr, "sie_keamanan"),
                sie_kebersihan: get_opt_i32(&sr, "sie_kebersihan"),
                anggota: siswa_list.clone(),
            }
        } else {
            KelasStrukturDto {
                id_kelas: k.id_kelas,
                nama_kelas: k.nama_kelas.clone(),
                ketua: None,
                wakil_ketua: None,
                sekretaris_1: None,
                sekretaris_2: None,
                bendahara_1: None,
                bendahara_2: None,
                sie_keamanan: None,
                sie_kebersihan: None,
                anggota: siswa_list.clone(),
            }
        });

        let crows = sqlx::query(
            "SELECT c.id_catatan, c.type, c.level, DATE_FORMAT(c.tgl, '%Y-%m-%d %H:%i') AS tgl,
                    c.id_siswa, s.nama AS nama_siswa, c.text
             FROM kelas_catatan_wali c
             LEFT JOIN master_siswa s ON s.id_siswa = c.id_siswa
             WHERE c.id_kelas = ? AND c.id_tp = ? AND c.id_smt = ?
             ORDER BY c.id_catatan DESC",
        )
        .bind(k.id_kelas)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .fetch_all(pool)
        .await?;

        catatan_list = crows
            .into_iter()
            .map(|r| WaliCatatanRow {
                id_catatan: get_i32(&r, "id_catatan"),
                cat_type: get_i32(&r, "type"),
                level: get_str(&r, "level"),
                tgl: get_str(&r, "tgl"),
                id_siswa: get_opt_i32(&r, "id_siswa"),
                nama_siswa: get_opt_str(&r, "nama_siswa"),
                text: get_str(&r, "text"),
            })
            .collect();
    }

    Ok(WaliPayload {
        kelas_list,
        selected_kelas: target_kls,
        siswa_list,
        struktur,
        catatan_list,
    })
}

async fn ensure_wali_kelas_access(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_kelas: i32,
) -> AppResult<()> {
    if role == UserRole::Admin {
        return Ok(());
    }
    let kelas_list = resolve_wali_kelas_list(pool, role, user_id, username).await?;
    if !kelas_list.iter().any(|k| k.id_kelas == id_kelas) {
        return Err(AppError::Forbidden(
            "Anda bukan Wali Kelas untuk rombel ini.".into(),
        ));
    }
    Ok(())
}

pub async fn save_kelas_struktur(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveKelasStrukturRequest,
) -> AppResult<()> {
    ensure_wali_kelas_access(pool, role, user_id, username, req.id_kelas).await?;
    sqlx::query(
        "REPLACE INTO kelas_struktur
         (id_kelas, ketua, wakil_ketua, sekretaris_1, sekretaris_2, bendahara_1, bendahara_2, sie_keamanan, sie_kebersihan)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(req.id_kelas)
    .bind(req.ketua)
    .bind(req.wakil_ketua)
    .bind(req.sekretaris_1)
    .bind(req.sekretaris_2)
    .bind(req.bendahara_1)
    .bind(req.bendahara_2)
    .bind(req.sie_keamanan)
    .bind(req.sie_kebersihan)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn save_wali_catatan(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveWaliCatatanRequest,
) -> AppResult<i32> {
    ensure_wali_kelas_access(pool, role, user_id, username, req.id_kelas).await?;
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let res = sqlx::query(
        "INSERT INTO kelas_catatan_wali (id_tp, id_smt, type, level, id_siswa, id_kelas, text, readed, jml)
         VALUES (?, ?, ?, ?, ?, ?, ?, '0', 0)",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(req.cat_type)
    .bind(req.level.trim())
    .bind(req.id_siswa)
    .bind(req.id_kelas)
    .bind(req.text.trim())
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i32)
}

pub async fn delete_wali_catatan(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_catatan: i32,
) -> AppResult<()> {
    if role == UserRole::Guru {
        let row: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT id_kelas FROM kelas_catatan_wali WHERE id_catatan = ? LIMIT 1")
                .bind(id_catatan)
                .fetch_optional(pool)
                .await?;
        let Some((kls_opt,)) = row else {
            return Err(AppError::NotFound("Catatan tidak ditemukan.".into()));
        };
        let Some(kls_id) = kls_opt else {
            return Err(AppError::Forbidden("Catatan tidak terkait dengan kelas Anda.".into()));
        };
        ensure_wali_kelas_access(pool, role, user_id, username, kls_id).await?;
    }
    sqlx::query("DELETE FROM kelas_catatan_wali WHERE id_catatan = ?")
        .bind(id_catatan)
        .execute(pool)
        .await?;
    Ok(())
}

// === 3. E-LEARNING & KBM ===

pub async fn get_elearning_jadwal(
    pool: &MySqlPool,
    id_kelas: Option<i32>,
) -> AppResult<ElearningJadwalPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let kelas_list = list_kelas_active(pool).await?;
    let mapel_payload = get_datamapel(pool).await?;
    let kf = id_kelas.unwrap_or(0);

    let rows = sqlx::query(
        "SELECT j.id_jadwal, COALESCE(j.id_kelas,0) AS id_kelas, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                j.id_hari, COALESCE(h.nama_hri, '-') AS nama_hari, j.jam_ke,
                COALESCE(j.id_mapel,0) AS id_mapel, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(j.dari, '07:00') AS dari, COALESCE(j.sampai, '07:45') AS sampai
         FROM kelas_jadwal_mapel j
         LEFT JOIN master_kelas mk ON mk.id_kelas = j.id_kelas
         LEFT JOIN hari h ON h.id_hri = j.id_hari
         LEFT JOIN master_mapel m ON m.id_mapel = j.id_mapel
         WHERE j.id_tp = ? AND j.id_smt = ?
           AND (? = 0 OR j.id_kelas = ?)
         ORDER BY j.id_hari ASC, j.jam_ke ASC, mk.nama_kelas ASC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(kf)
    .bind(kf)
    .fetch_all(pool)
    .await?;

    let mapped = rows
        .into_iter()
        .map(|r| JadwalMapelRow {
            id_jadwal: get_i32(&r, "id_jadwal"),
            id_kelas: get_i32(&r, "id_kelas"),
            nama_kelas: get_str(&r, "nama_kelas"),
            id_hari: get_i32(&r, "id_hari"),
            nama_hari: get_str(&r, "nama_hari"),
            jam_ke: get_i32(&r, "jam_ke"),
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            dari: get_str(&r, "dari"),
            sampai: get_str(&r, "sampai"),
        })
        .collect();

    Ok(ElearningJadwalPayload {
        kelas_list,
        mapel_list: mapel_payload.mapel_list,
        rows: mapped,
    })
}

pub async fn save_elearning_jadwal(
    pool: &MySqlPool,
    req: &SaveJadwalMapelRequest,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    if let Some(id) = req.id_jadwal.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE kelas_jadwal_mapel
             SET id_kelas = ?, id_hari = ?, jam_ke = ?, id_mapel = ?, dari = ?, sampai = ?
             WHERE id_jadwal = ?",
        )
        .bind(req.id_kelas)
        .bind(req.id_hari)
        .bind(req.jam_ke)
        .bind(req.id_mapel)
        .bind(req.dari.trim())
        .bind(req.sampai.trim())
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO kelas_jadwal_mapel (id_tp, id_smt, id_kelas, id_hari, jam_ke, id_mapel, dari, sampai)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.id_kelas)
        .bind(req.id_hari)
        .bind(req.jam_ke)
        .bind(req.id_mapel)
        .bind(req.dari.trim())
        .bind(req.sampai.trim())
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_elearning_jadwal(pool: &MySqlPool, id: i32) -> AppResult<()> {
    sqlx::query("DELETE FROM kelas_jadwal_mapel WHERE id_jadwal = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_materi_tugas(
    pool: &MySqlPool,
    jenis: i32,
    role: UserRole,
    user_id: u32,
    username: &str,
) -> AppResult<MateriPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let mapel_payload = get_datamapel(pool).await?;
    let guru_filter = if role == UserRole::Guru {
        resolve_guru_id_for_user(pool, user_id, username).await?.unwrap_or(-1)
    } else {
        0
    };

    let rows = sqlx::query(
        "SELECT m.id_materi, m.jenis, m.kode_materi, m.judul_materi, m.isi_materi,
                COALESCE(m.id_mapel,0) AS id_mapel, COALESCE(mp.nama_mapel,'-') AS nama_mapel,
                COALESCE(g.nama_guru, 'Admin') AS nama_guru,
                COALESCE(m.link_file, '') AS link_file, COALESCE(m.youtube, '') AS youtube,
                COALESCE(m.status, 1) AS status,
                COALESCE(DATE_FORMAT(m.updated_on, '%Y-%m-%d %H:%i'), '') AS updated_on,
                (SELECT COUNT(*) FROM log_materi lm WHERE lm.id_materi = CAST(m.id_materi AS CHAR CHARACTER SET utf8mb4) COLLATE utf8mb4_general_ci) AS jml_log
         FROM kelas_materi m
         LEFT JOIN master_mapel mp ON mp.id_mapel = m.id_mapel
         LEFT JOIN master_guru g ON g.id_guru = m.id_guru
         WHERE m.id_tp = ? AND m.id_smt = ? AND m.jenis = ?
           AND (? = 0 OR m.id_guru = ?)
         ORDER BY m.id_materi DESC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(jenis)
    .bind(guru_filter)
    .bind(guru_filter)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| MateriTugasItem {
            id_materi: get_i32(&r, "id_materi"),
            jenis: get_i32(&r, "jenis"),
            kode_materi: get_str(&r, "kode_materi"),
            judul_materi: get_str(&r, "judul_materi"),
            isi_materi: get_str(&r, "isi_materi"),
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            nama_guru: get_str(&r, "nama_guru"),
            link_file: get_str(&r, "link_file"),
            youtube: get_str(&r, "youtube"),
            status: get_i32(&r, "status"),
            updated_on: get_str(&r, "updated_on"),
            jumlah_log: get_i64(&r, "jml_log"),
        })
        .collect();

    Ok(MateriPayload {
        mapel_list: mapel_payload.mapel_list,
        items,
    })
}

pub async fn save_materi_tugas(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveMateriTugasRequest,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let gid = if role == UserRole::Guru {
        resolve_guru_id_for_user(pool, user_id, username).await?
    } else {
        None
    };

    if let Some(id) = req.id_materi.filter(|&x| x > 0) {
        if role == UserRole::Guru {
            let Some(my_gid) = gid else {
                return Err(AppError::Forbidden(
                    "Akun guru tidak terhubung ke profil master_guru.".into(),
                ));
            };
            let owner: Option<(Option<i32>,)> =
                sqlx::query_as("SELECT id_guru FROM kelas_materi WHERE id_materi = ? LIMIT 1")
                    .bind(id)
                    .fetch_optional(pool)
                    .await?;
            let Some((owner_gid,)) = owner else {
                return Err(AppError::NotFound("Materi / tugas tidak ditemukan.".into()));
            };
            if owner_gid != Some(my_gid) {
                return Err(AppError::Forbidden(
                    "Anda tidak memiliki hak mengubah materi/tugas milik guru lain.".into(),
                ));
            }
        }
        sqlx::query(
            "UPDATE kelas_materi
             SET kode_materi = ?, id_mapel = ?, judul_materi = ?, isi_materi = ?,
                 link_file = ?, youtube = ?, status = ?
             WHERE id_materi = ?",
        )
        .bind(req.kode_materi.trim())
        .bind(req.id_mapel)
        .bind(req.judul_materi.trim())
        .bind(&req.isi_materi)
        .bind(req.link_file.as_deref())
        .bind(req.youtube.as_deref().unwrap_or(""))
        .bind(req.status)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let res = sqlx::query(
            "INSERT INTO kelas_materi
             (id_tp, id_smt, kode_materi, id_guru, materi_kelas, id_mapel, judul_materi,
              isi_materi, link_file, created_on, status, youtube, jenis)
             VALUES (?, ?, ?, ?, '[]', ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.kode_materi.trim())
        .bind(gid)
        .bind(req.id_mapel)
        .bind(req.judul_materi.trim())
        .bind(&req.isi_materi)
        .bind(req.link_file.as_deref())
        .bind(&now_str)
        .bind(req.status)
        .bind(req.youtube.as_deref().unwrap_or(""))
        .bind(req.jenis)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_materi_tugas(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id: i32,
) -> AppResult<()> {
    if role == UserRole::Guru {
        let Some(my_gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        let owner: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT id_guru FROM kelas_materi WHERE id_materi = ? LIMIT 1")
                .bind(id)
                .fetch_optional(pool)
                .await?;
        let Some((owner_gid,)) = owner else {
            return Err(AppError::NotFound("Materi / tugas tidak ditemukan.".into()));
        };
        if owner_gid != Some(my_gid) {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak menghapus materi/tugas milik guru lain.".into(),
            ));
        }
    }
    sqlx::query("DELETE FROM kelas_materi WHERE id_materi = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_libraries(pool: &MySqlPool) -> AppResult<Vec<LibraryItem>> {
    let rows = sqlx::query(
        "SELECT id, url, COALESCE(siteName,'') AS siteName, COALESCE(title,'') AS title, COALESCE(description,'') AS description
         FROM kelas_libraries ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| LibraryItem {
            id: get_i32(&r, "id"),
            url: get_str(&r, "url"),
            site_name: get_str(&r, "siteName"),
            title: get_str(&r, "title"),
            description: get_str(&r, "description"),
        })
        .collect())
}

pub async fn save_library(pool: &MySqlPool, req: &SaveLibraryRequest) -> AppResult<i32> {
    let url = req.url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(AppError::BadRequest(
            "URL pustaka harus diawali http:// atau https://.".into(),
        ));
    }
    if let Some(id) = req.id.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE kelas_libraries SET url = ?, siteName = ?, title = ?, description = ? WHERE id = ?",
        )
        .bind(url)
        .bind(req.site_name.trim())
        .bind(req.title.trim())
        .bind(req.description.trim())
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO kelas_libraries (url, siteName, title, description, image)
             VALUES (?, ?, ?, ?, '')",
        )
        .bind(req.url.trim())
        .bind(req.site_name.trim())
        .bind(req.title.trim())
        .bind(req.description.trim())
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_library(pool: &MySqlPool, id: i32) -> AppResult<()> {
    sqlx::query("DELETE FROM kelas_libraries WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_elearning_logs(pool: &MySqlPool) -> AppResult<Vec<LogMateriRow>> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let rows = sqlx::query(
        "SELECT l.id_log, DATE_FORMAT(l.log_time, '%Y-%m-%d %H:%i') AS log_time,
                COALESCE(l.id_siswa,0) AS id_siswa, COALESCE(s.nis,'-') AS nis,
                COALESCE(s.nama,'-') AS nama_siswa, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                COALESCE(m.judul_materi, l.log_desc) AS judul_materi,
                COALESCE(mp.nama_mapel,'-') AS nama_mapel, COALESCE(m.jenis, 1) AS jenis,
                COALESCE(l.text,'') AS text, COALESCE(l.nilai,'') AS nilai, COALESCE(l.catatan,'') AS catatan
         FROM log_materi l
         LEFT JOIN master_siswa s ON s.id_siswa = l.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LEFT JOIN kelas_materi m ON CAST(m.id_materi AS CHAR CHARACTER SET utf8mb4) COLLATE utf8mb4_general_ci = l.id_materi
         LEFT JOIN master_mapel mp ON mp.id_mapel = l.id_mapel
         ORDER BY l.id_log DESC LIMIT 200",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LogMateriRow {
            id_log: get_i32(&r, "id_log"),
            log_time: get_str(&r, "log_time"),
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nama_siswa: get_str(&r, "nama_siswa"),
            nama_kelas: get_str(&r, "nama_kelas"),
            judul_materi: get_str(&r, "judul_materi"),
            nama_mapel: get_str(&r, "nama_mapel"),
            jenis: get_i32(&r, "jenis"),
            text: get_str(&r, "text"),
            nilai: get_str(&r, "nilai"),
            catatan: get_str(&r, "catatan"),
        })
        .collect())
}

pub async fn save_nilai_materi(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveNilaiMateriRequest,
) -> AppResult<()> {
    if role == UserRole::Guru {
        let Some(my_gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        let row = sqlx::query(
            "SELECT m.id_guru
             FROM log_materi l
             LEFT JOIN kelas_materi m ON CAST(m.id_materi AS CHAR CHARACTER SET utf8mb4) COLLATE utf8mb4_general_ci = l.id_materi
             WHERE l.id_log = ? LIMIT 1",
        )
        .bind(req.id_log)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Log materi/tugas tidak ditemukan.".into()))?;
        if get_opt_i32(&row, "id_guru") != Some(my_gid) {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak menilai materi/tugas milik guru lain.".into(),
            ));
        }
    }
    sqlx::query("UPDATE log_materi SET nilai = ?, catatan = ? WHERE id_log = ?")
        .bind(req.nilai.trim())
        .bind(req.catatan.trim())
        .bind(req.id_log)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_elearning_rekap_siswa(
    pool: &MySqlPool,
    id_kelas: Option<i32>,
) -> AppResult<Vec<ElearningRekapRow>> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let kf = id_kelas.unwrap_or(0);

    let rows = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nama, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                (SELECT COUNT(*) FROM log_materi lm WHERE lm.id_siswa = s.id_siswa) AS jml_hadir,
                (SELECT COUNT(*) FROM log_materi lm WHERE lm.id_siswa = s.id_siswa AND lm.nilai IS NOT NULL AND lm.nilai != '') AS jml_tugas,
                CAST(COALESCE((SELECT AVG(CAST(lm.nilai AS DECIMAL(5,2))) FROM log_materi lm WHERE lm.id_siswa = s.id_siswa AND lm.nilai REGEXP '^[0-9]+(\\.[0-9]+)?$'), 0) AS DOUBLE) AS rata
         FROM kelas_siswa ks
         INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
         INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE ks.id_tp = ? AND ks.id_smt = ?
           AND (? = 0 OR ks.id_kelas = ?)
         ORDER BY mk.nama_kelas ASC, s.nama ASC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(kf)
    .bind(kf)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let rata: f64 = r
                .try_get::<f64, _>("rata")
                .or_else(|_| r.try_get::<String, _>("rata").map(|s| s.parse().unwrap_or(0.0)))
                .unwrap_or(0.0);
            ElearningRekapRow {
                id_siswa: get_i32(&r, "id_siswa"),
                nis: get_str(&r, "nis"),
                nama: get_str(&r, "nama"),
                nama_kelas: get_str(&r, "nama_kelas"),
                jumlah_hadir: get_i64(&r, "jml_hadir"),
                jumlah_tugas_selesai: get_i64(&r, "jml_tugas"),
                rata_nilai: (rata * 100.0).round() / 100.0,
            }
        })
        .collect())
}

// === 4. RAPOR & BUKU INDUK ===

pub async fn get_rapor_payload(
    pool: &MySqlPool,
    id_kelas: Option<i32>,
    id_mapel: Option<i32>,
) -> AppResult<RaporPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let st_row = sqlx::query(
        "SELECT * FROM rapor_admin_setting WHERE id_tp = ? AND id_smt = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_optional(pool)
    .await?;

    let setting = st_row.map(|r| RaporAdminSettingDto {
        id_setting: get_i32(&r, "id_setting"),
        kkm_tunggal: get_i32(&r, "kkm_tunggal") == 1,
        kkm: get_i32(&r, "kkm"),
        bobot_ph: get_i32(&r, "bobot_ph"),
        bobot_pts: get_i32(&r, "bobot_pts"),
        bobot_pas: get_i32(&r, "bobot_pas"),
        bobot_absen: get_i32(&r, "bobot_absen"),
        tgl_rapor_akhir: get_str(&r, "tgl_rapor_akhir"),
        tgl_rapor_pts: get_str(&r, "tgl_rapor_pts"),
    });

    let kelas_list = list_kelas_active(pool).await?;
    let mapel_payload = get_datamapel(pool).await?;

    let kkm_rows = sqlx::query(
        "SELECT k.id_kkm, COALESCE(k.id_kelas,0) AS id_kelas, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                COALESCE(k.id_mapel,0) AS id_mapel, COALESCE(m.nama_mapel,'-') AS nama_mapel,
                COALESCE(k.kkm, 75) AS kkm, COALESCE(k.bobot_ph, 40) AS bobot_ph,
                COALESCE(k.bobot_pts, 30) AS bobot_pts, COALESCE(k.bobot_pas, 30) AS bobot_pas,
                COALESCE(k.bobot_absen, 0) AS bobot_absen
         FROM rapor_kkm k
         LEFT JOIN master_kelas mk ON mk.id_kelas = k.id_kelas
         LEFT JOIN master_mapel m ON m.id_mapel = k.id_mapel
         WHERE k.id_tp = ? AND k.id_smt = ?
         ORDER BY mk.nama_kelas ASC, m.nama_mapel ASC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_all(pool)
    .await?;

    let kkm_list = kkm_rows
        .into_iter()
        .map(|r| RaporKkmRow {
            id_kkm: get_i32(&r, "id_kkm"),
            id_kelas: get_i32(&r, "id_kelas"),
            nama_kelas: get_str(&r, "nama_kelas"),
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            kkm: get_i32(&r, "kkm"),
            bobot_ph: get_i32(&r, "bobot_ph"),
            bobot_pts: get_i32(&r, "bobot_pts"),
            bobot_pas: get_i32(&r, "bobot_pas"),
            bobot_absen: get_i32(&r, "bobot_absen"),
        })
        .collect();

    let kf = id_kelas.unwrap_or(0);
    let mf = id_mapel.unwrap_or(0);

    let nilai_rows = if kf > 0 || mf > 0 {
        sqlx::query(
            "SELECT n.id_nilai_akhir, COALESCE(n.id_siswa,0) AS id_siswa, COALESCE(s.nis,'-') AS nis,
                    COALESCE(s.nama,'-') AS nama_siswa, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                    COALESCE(n.id_mapel,0) AS id_mapel, COALESCE(m.nama_mapel,'-') AS nama_mapel,
                    COALESCE(n.nilai, 0) AS nilai, COALESCE(n.akhir, 0) AS akhir, COALESCE(n.predikat, 'B') AS predikat
             FROM rapor_nilai_akhir n
             LEFT JOIN master_siswa s ON s.id_siswa = n.id_siswa
             LEFT JOIN master_kelas mk ON mk.id_kelas = n.id_kelas
             LEFT JOIN master_mapel m ON m.id_mapel = n.id_mapel
             WHERE n.id_tp = ? AND n.id_smt = ?
               AND (? = 0 OR n.id_kelas = ?)
               AND (? = 0 OR n.id_mapel = ?)
             ORDER BY s.nama ASC LIMIT 200",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kf)
        .bind(kf)
        .bind(mf)
        .bind(mf)
        .fetch_all(pool)
        .await?
    } else {
        vec![]
    };

    let nilai_list = nilai_rows
        .into_iter()
        .map(|r| RaporNilaiAkhirRow {
            id_nilai_akhir: get_i32(&r, "id_nilai_akhir"),
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nama_siswa: get_str(&r, "nama_siswa"),
            nama_kelas: get_str(&r, "nama_kelas"),
            id_mapel: get_i32(&r, "id_mapel"),
            nama_mapel: get_str(&r, "nama_mapel"),
            nilai: get_i32(&r, "nilai"),
            akhir: get_i32(&r, "akhir"),
            predikat: get_str(&r, "predikat"),
        })
        .collect();

    Ok(RaporPayload {
        setting,
        kelas_list,
        mapel_list: mapel_payload.mapel_list,
        kkm_list,
        nilai_list,
    })
}

pub async fn save_rapor_setting(
    pool: &MySqlPool,
    req: &RaporAdminSettingDto,
) -> AppResult<()> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let existing: Option<(i32,)> = sqlx::query_as(
        "SELECT id_setting FROM rapor_admin_setting WHERE id_tp = ? AND id_smt = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_optional(pool)
    .await?;

    let kt = if req.kkm_tunggal { 1 } else { 0 };
    if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE rapor_admin_setting
             SET kkm_tunggal = ?, kkm = ?, bobot_ph = ?, bobot_pts = ?, bobot_pas = ?,
                 bobot_absen = ?, tgl_rapor_akhir = ?, tgl_rapor_pts = ?
             WHERE id_setting = ?",
        )
        .bind(kt)
        .bind(req.kkm)
        .bind(req.bobot_ph)
        .bind(req.bobot_pts)
        .bind(req.bobot_pas)
        .bind(req.bobot_absen)
        .bind(&req.tgl_rapor_akhir)
        .bind(&req.tgl_rapor_pts)
        .bind(id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO rapor_admin_setting
             (id_tp, id_smt, kkm_tunggal, kkm, bobot_ph, bobot_pts, bobot_pas, bobot_absen, tgl_rapor_akhir, tgl_rapor_pts)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kt)
        .bind(req.kkm)
        .bind(req.bobot_ph)
        .bind(req.bobot_pts)
        .bind(req.bobot_pas)
        .bind(req.bobot_absen)
        .bind(&req.tgl_rapor_akhir)
        .bind(&req.tgl_rapor_pts)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn save_rapor_kkm(pool: &MySqlPool, req: &SaveRaporKkmRequest) -> AppResult<()> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let existing: Option<(i32,)> = sqlx::query_as(
        "SELECT id_kkm FROM rapor_kkm WHERE id_tp = ? AND id_smt = ? AND id_kelas = ? AND id_mapel = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(req.id_kelas)
    .bind(req.id_mapel)
    .fetch_optional(pool)
    .await?;

    if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE rapor_kkm SET kkm = ?, bobot_ph = ?, bobot_pts = ?, bobot_pas = ?, bobot_absen = ? WHERE id_kkm = ?",
        )
        .bind(req.kkm)
        .bind(req.bobot_ph)
        .bind(req.bobot_pts)
        .bind(req.bobot_pas)
        .bind(req.bobot_absen)
        .bind(id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO rapor_kkm (kkm, bobot_ph, bobot_pts, bobot_pas, bobot_absen, beban_jam, id_tp, id_smt, jenis, id_kelas, id_mapel)
             VALUES (?, ?, ?, ?, ?, 2, ?, ?, 1, ?, ?)",
        )
        .bind(req.kkm)
        .bind(req.bobot_ph)
        .bind(req.bobot_pts)
        .bind(req.bobot_pas)
        .bind(req.bobot_absen)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.id_kelas)
        .bind(req.id_mapel)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn save_rapor_nilai(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveRaporNilaiRequest,
) -> AppResult<()> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        // Cek apakah guru adalah Wali Kelas atau pengampu mapel/kelas tersebut di periode aktif
        let jg = sqlx::query(
            "SELECT COALESCE(id_kelas, 0) AS id_kelas, COALESCE(id_jabatan, 0) AS id_jabatan,
                    COALESCE(mapel_kelas, '') AS mapel_kelas
             FROM jabatan_guru
             WHERE id_guru = ? AND id_tp = ? AND id_smt = ? LIMIT 1",
        )
        .bind(gid)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .fetch_optional(pool)
        .await?;
        let allowed = if let Some(r) = jg {
            let is_wali_of_class =
                get_i32(&r, "id_jabatan") == 4 && get_i32(&r, "id_kelas") == req.id_kelas;
            let raw_mk = get_str(&r, "mapel_kelas");
            let teaches_mapel = raw_mk.contains(&format!("\"{}\"", req.id_mapel))
                || raw_mk.contains(&format!(":{}", req.id_mapel));
            is_wali_of_class || teaches_mapel
        } else {
            false
        };
        if !allowed {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak mengubah nilai rapor untuk kelas/mapel ini.".into(),
            ));
        }
    }

    let existing: Option<(i32,)> = sqlx::query_as(
        "SELECT id_nilai_akhir FROM rapor_nilai_akhir WHERE id_tp = ? AND id_smt = ? AND id_kelas = ? AND id_mapel = ? AND id_siswa = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(req.id_kelas)
    .bind(req.id_mapel)
    .bind(req.id_siswa)
    .fetch_optional(pool)
    .await?;

    if let Some((id,)) = existing {
        sqlx::query("UPDATE rapor_nilai_akhir SET nilai = ?, akhir = ?, predikat = ? WHERE id_nilai_akhir = ?")
            .bind(req.nilai)
            .bind(req.akhir)
            .bind(req.predikat.trim())
            .bind(id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO rapor_nilai_akhir (id_mapel, id_kelas, id_siswa, id_tp, id_smt, nilai, akhir, predikat)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.id_mapel)
        .bind(req.id_kelas)
        .bind(req.id_siswa)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.nilai)
        .bind(req.akhir)
        .bind(req.predikat.trim())
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn list_buku_induk(pool: &MySqlPool, search: &str) -> AppResult<Vec<BukuIndukRow>> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));
    let q = search.trim();
    let pat = format!("%{q}%");

    let rows = sqlx::query(
        "SELECT bi.id_siswa, bi.uid, s.nis, s.nisn, s.nama, COALESCE(s.jenis_kelamin,'-') AS jk,
                COALESCE(bi.rombel_awal,'-') AS rombel_awal, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                COALESCE(bi.status, 1) AS status, bi.tahun_lulus,
                COALESCE(bi.no_ijazah,'') AS no_ijazah, COALESCE(bi.kelas_akhir,'') AS kelas_akhir
         FROM buku_induk bi
         INNER JOIN master_siswa s ON s.id_siswa = bi.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.nisn LIKE ?)
         ORDER BY bi.id_siswa ASC LIMIT 300",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| BukuIndukRow {
            id_siswa: get_i32(&r, "id_siswa"),
            uid: get_str(&r, "uid"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            jenis_kelamin: get_str(&r, "jk"),
            rombel_awal: get_str(&r, "rombel_awal"),
            nama_kelas: get_str(&r, "nama_kelas"),
            status: get_i32(&r, "status"),
            tahun_lulus: get_opt_i32(&r, "tahun_lulus"),
            no_ijazah: get_str(&r, "no_ijazah"),
            kelas_akhir: get_str(&r, "kelas_akhir"),
        })
        .collect())
}

// === 5. DATABASE MANAGER & CONVERTER ===

pub async fn get_db_manager_payload(pool: &MySqlPool) -> AppResult<DbManagerPayload> {
    let db_name: (String,) = sqlx::query_as("SELECT CAST(DATABASE() AS CHAR)")
        .fetch_one(pool)
        .await?;

    let meta_rows = sqlx::query(
        "SELECT CAST(table_name AS CHAR) AS tbl,
                CAST(ROUND((COALESCE(data_length, 0) + COALESCE(index_length, 0)) / 1024, 1) AS DOUBLE) AS size_kb
         FROM information_schema.tables
         WHERE table_schema = DATABASE()
         ORDER BY table_name ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut tables = Vec::with_capacity(meta_rows.len());
    let mut total_rows = 0i64;
    for mr in meta_rows {
        let tbl = get_str(&mr, "tbl");
        if !tbl.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let size_kb: f64 = mr
            .try_get::<f64, _>("size_kb")
            .or_else(|_| mr.try_get::<String, _>("size_kb").map(|s| s.parse().unwrap_or(0.0)))
            .unwrap_or(0.0);
        let q = format!("SELECT COUNT(*) FROM `{tbl}`");
        let cnt: (i64,) = sqlx::query_as(&q).fetch_one(pool).await?;
        total_rows += cnt.0;
        tables.push(DbTableStat {
            table_name: tbl,
            row_count: cnt.0,
            data_kb: size_kb,
        });
    }

    let inline_b64: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_soal
         WHERE soal LIKE '%data:image/%'
            OR opsi_a LIKE '%data:image/%'
            OR opsi_b LIKE '%data:image/%'
            OR opsi_c LIKE '%data:image/%'
            OR opsi_d LIKE '%data:image/%'
            OR opsi_e LIKE '%data:image/%'",
    )
    .fetch_one(pool)
    .await?;

    Ok(DbManagerPayload {
        database_name: db_name.0,
        total_tables: tables.len(),
        total_rows,
        inline_base64_soal_count: inline_b64.0,
        tables,
    })
}

fn escape_sql_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\0' => out.push_str("\\0"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

fn bytes_to_sql_hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "''".to_string();
    }
    let mut s = String::with_capacity(2 + bytes.len() * 2);
    s.push_str("0x");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02X}");
    }
    s
}

fn format_mysql_cell(row: &sqlx::mysql::MySqlRow, idx: usize) -> String {
    match row.try_get_raw(idx) {
        Ok(raw) if raw.is_null() => return "NULL".to_string(),
        Err(_) => return "NULL".to_string(),
        _ => {}
    }

    let type_name = row.column(idx).type_info().name().to_ascii_uppercase();
    if matches!(
        type_name.as_str(),
        "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "BIGINT" | "YEAR"
    ) {
        if let Ok(v) = row.try_get::<i64, _>(idx) {
            return v.to_string();
        }
        if let Ok(v) = row.try_get::<u64, _>(idx) {
            return v.to_string();
        }
    }
    if matches!(type_name.as_str(), "FLOAT" | "DOUBLE") {
        if let Ok(v) = row.try_get::<f64, _>(idx) {
            if v.is_finite() {
                return v.to_string();
            }
        }
    }
    if matches!(
        type_name.as_str(),
        "BLOB" | "TINYBLOB" | "MEDIUMBLOB" | "LONGBLOB" | "BINARY" | "VARBINARY"
    ) {
        if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
            return bytes_to_sql_hex(&bytes);
        }
    }
    if let Ok(s) = row.try_get::<String, _>(idx) {
        return escape_sql_str(&s);
    }
    if let Ok(dt) = row.try_get::<NaiveDateTime, _>(idx) {
        return escape_sql_str(&dt.format("%Y-%m-%d %H:%M:%S").to_string());
    }
    if let Ok(d) = row.try_get::<NaiveDate, _>(idx) {
        return escape_sql_str(&d.format("%Y-%m-%d").to_string());
    }
    if let Ok(t) = row.try_get::<NaiveTime, _>(idx) {
        return escape_sql_str(&t.format("%H:%M:%S").to_string());
    }
    if let Ok(v) = row.try_get::<i64, _>(idx) {
        return v.to_string();
    }
    if let Ok(v) = row.try_get::<u64, _>(idx) {
        return v.to_string();
    }
    if let Ok(v) = row.try_get::<f64, _>(idx) {
        if v.is_finite() {
            return v.to_string();
        }
    }
    if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        if let Ok(utf8) = String::from_utf8(bytes.clone()) {
            return escape_sql_str(&utf8);
        }
        return bytes_to_sql_hex(&bytes);
    }
    "NULL".to_string()
}

/// Menghasilkan dump `.sql` lengkap secara read-only 100% pure Rust (tanpa ketergantungan `mysqldump`).
pub async fn generate_sql_backup(pool: &MySqlPool) -> AppResult<String> {
    let db_name: (String,) = sqlx::query_as("SELECT CAST(DATABASE() AS CHAR)")
        .fetch_one(pool)
        .await?;
    let tbl_rows = sqlx::query(
        "SELECT CAST(table_name AS CHAR) AS tbl
         FROM information_schema.tables
         WHERE table_schema = DATABASE() AND table_type = 'BASE TABLE'
         ORDER BY table_name ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut sql = String::with_capacity(512 * 1024);
    sql.push_str(&format!(
        "-- CBT Rust Full SQL Backup (Non-Destructive Read-Only Export)\n\
         -- Database: `{}`\n\
         -- Generated: {}\n\n\
         SET SQL_MODE = \"NO_AUTO_VALUE_ON_ZERO\";\n\
         SET FOREIGN_KEY_CHECKS = 0;\n\
         SET NAMES utf8mb4;\n\n",
        db_name.0,
        Local::now().format("%Y-%m-%d %H:%M:%S")
    ));

    for tr in tbl_rows {
        let tbl = get_str(&tr, "tbl");
        if !tbl.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let create_row = sqlx::query(&format!("SHOW CREATE TABLE `{tbl}`"))
            .fetch_one(pool)
            .await?;
        let create_sql = create_row
            .try_get::<String, usize>(1)
            .or_else(|_| {
                create_row
                    .try_get::<Vec<u8>, usize>(1)
                    .map(|b| String::from_utf8_lossy(&b).to_string())
            })
            .unwrap_or_default();

        sql.push_str(&format!(
            "-- --------------------------------------------------------\n\
             -- Struktur tabel `{tbl}`\n\
             -- --------------------------------------------------------\n\
             DROP TABLE IF EXISTS `{tbl}`;\n\
             {create_sql};\n\n"
        ));

        let rows = sqlx::query(&format!("SELECT * FROM `{tbl}`"))
            .fetch_all(pool)
            .await?;
        if rows.is_empty() {
            continue;
        }

        let col_names: Vec<String> = rows[0]
            .columns()
            .iter()
            .map(|c| format!("`{}`", c.name()))
            .collect();
        let col_header = col_names.join(", ");

        for chunk in rows.chunks(100) {
            sql.push_str(&format!("INSERT INTO `{tbl}` ({col_header}) VALUES\n"));
            for (r_idx, row) in chunk.iter().enumerate() {
                sql.push('(');
                let col_len = row.columns().len();
                for c_idx in 0..col_len {
                    if c_idx > 0 {
                        sql.push_str(", ");
                    }
                    sql.push_str(&format_mysql_cell(row, c_idx));
                }
                if r_idx + 1 < chunk.len() {
                    sql.push_str("),\n");
                } else {
                    sql.push_str(");\n");
                }
            }
            sql.push('\n');
        }
    }

    sql.push_str("SET FOREIGN_KEY_CHECKS = 1;\n");
    Ok(sql)
}

async fn replace_data_uris_in_html(
    html: &str,
    id_soal: i32,
    col_tag: &str,
    uploads_root: &Path,
) -> AppResult<(String, usize, usize)> {
    if !html.contains("data:image/") {
        return Ok((html.to_string(), 0, 0));
    }
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0usize;
    let mut converted = 0usize;
    let mut skipped = 0usize;
    let mut idx = 0usize;
    let target_dir = uploads_root.join("bank_soal");

    while let Some(rel_pos) = html[cursor..].find("data:image/") {
        let start = cursor + rel_pos;
        out.push_str(&html[cursor..start]);

        let rest = &html[start..];
        let end_rel = rest
            .find(|c: char| matches!(c, '"' | '\'' | ')' | '<' | '>' | ' ' | '\n' | '\r' | '\t'))
            .unwrap_or(rest.len());
        let uri = &rest[..end_rel];

        let mut replaced = false;
        if let Some(b64_marker) = uri.find(";base64,") {
            let b64_raw = &uri[b64_marker + 8..];
            let cleaned: String = b64_raw.chars().filter(|c| !c.is_whitespace()).collect();
            if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(cleaned) {
                if let Some(ext) = crate::image_upload::detect_image_ext(&decoded) {
                    tokio::fs::create_dir_all(&target_dir)
                        .await
                        .map_err(|e| AppError::Internal(format!("Gagal membuat folder bank_soal: {e}")))?;
                    idx += 1;
                    let fname = format!("b64_{id_soal}_{col_tag}_{idx}.{ext}");
                    let full_path = target_dir.join(&fname);
                    tokio::fs::write(&full_path, &decoded)
                        .await
                        .map_err(|e| AppError::Internal(format!("Gagal menulis gambar base64: {e}")))?;
                    out.push_str(&format!("/uploads/bank_soal/{fname}"));
                    converted += 1;
                    replaced = true;
                }
            }
        }
        if !replaced {
            out.push_str(uri);
            skipped += 1;
        }
        cursor = start + end_rel;
    }
    out.push_str(&html[cursor..]);
    Ok((out, converted, skipped))
}

/// Konversi seluruh gambar `data:image/...;base64,...` pada `cbt_soal` menjadi file fisik di `uploads/bank_soal/`.
pub async fn convert_base64_soals(
    pool: &MySqlPool,
    uploads_root: &Path,
) -> AppResult<Base64ConvertResult> {
    let rows = sqlx::query(
        "SELECT id_soal, COALESCE(soal,'') AS soal, COALESCE(opsi_a,'') AS opsi_a,
                COALESCE(opsi_b,'') AS opsi_b, COALESCE(opsi_c,'') AS opsi_c,
                COALESCE(opsi_d,'') AS opsi_d, COALESCE(opsi_e,'') AS opsi_e
         FROM cbt_soal
         WHERE soal LIKE '%data:image/%'
            OR opsi_a LIKE '%data:image/%'
            OR opsi_b LIKE '%data:image/%'
            OR opsi_c LIKE '%data:image/%'
            OR opsi_d LIKE '%data:image/%'
            OR opsi_e LIKE '%data:image/%'",
    )
    .fetch_all(pool)
    .await?;

    let scanned_soals = rows.len();
    let mut converted_soals = 0usize;
    let mut converted_images = 0usize;
    let mut skipped_images = 0usize;

    let mut tx = pool.begin().await?;
    for r in rows {
        let id_soal = get_i32(&r, "id_soal");
        let (s_new, c0, k0) =
            replace_data_uris_in_html(&get_str(&r, "soal"), id_soal, "soal", uploads_root).await?;
        let (a_new, c1, k1) =
            replace_data_uris_in_html(&get_str(&r, "opsi_a"), id_soal, "a", uploads_root).await?;
        let (b_new, c2, k2) =
            replace_data_uris_in_html(&get_str(&r, "opsi_b"), id_soal, "b", uploads_root).await?;
        let (c_new, c3, k3) =
            replace_data_uris_in_html(&get_str(&r, "opsi_c"), id_soal, "c", uploads_root).await?;
        let (d_new, c4, k4) =
            replace_data_uris_in_html(&get_str(&r, "opsi_d"), id_soal, "d", uploads_root).await?;
        let (e_new, c5, k5) =
            replace_data_uris_in_html(&get_str(&r, "opsi_e"), id_soal, "e", uploads_root).await?;

        let row_conv = c0 + c1 + c2 + c3 + c4 + c5;
        let row_skip = k0 + k1 + k2 + k3 + k4 + k5;
        skipped_images += row_skip;
        if row_conv > 0 {
            sqlx::query(
                "UPDATE cbt_soal
                 SET soal = ?, opsi_a = ?, opsi_b = ?, opsi_c = ?, opsi_d = ?, opsi_e = ?
                 WHERE id_soal = ?",
            )
            .bind(&s_new)
            .bind(&a_new)
            .bind(&b_new)
            .bind(&c_new)
            .bind(&d_new)
            .bind(&e_new)
            .bind(id_soal)
            .execute(&mut *tx)
            .await?;
            converted_soals += 1;
            converted_images += row_conv;
        }
    }
    tx.commit().await?;

    Ok(Base64ConvertResult {
        scanned_soals,
        converted_soals,
        converted_images,
        skipped_images,
    })
}

pub async fn update_guru_self_foto(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
    rel_path: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE master_guru SET foto = ? WHERE id_user = ? OR username = ?")
        .bind(rel_path)
        .bind(user_id as i32)
        .bind(username)
        .execute(pool)
        .await?;
    sqlx::query("UPDATE users SET foto = ? WHERE id = ?")
        .bind(rel_path)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn safe_clear_transient_logs(
    pool: &MySqlPool,
    req: &SafeClearLogRequest,
) -> AppResult<u64> {
    if req.confirm_phrase.trim() != "HAPUS-LOG-LAMA" {
        return Err(AppError::BadRequest(
            "Konfirmasi ditolak: ketik tepat 'HAPUS-LOG-LAMA'.".into(),
        ));
    }
    let affected = match req.target.as_str() {
        "login_attempts" => {
            sqlx::query("DELETE FROM login_attempts")
                .execute(pool)
                .await?
                .rows_affected()
        }
        "log_old" => {
            sqlx::query("DELETE FROM log WHERE log_time < DATE_SUB(NOW(), INTERVAL 30 DAY)")
                .execute(pool)
                .await?
                .rows_affected()
        }
        _ => {
            return Err(AppError::BadRequest(
                "Target pembersihan hanya diizinkan untuk login_attempts atau log (>30 hari) demi keamanan data ujian."
                    .into(),
            ));
        }
    };
    Ok(affected)
}
