use crate::db::auth_repo::{get_active_period, get_school_setting};
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::AppResult;
use cbt_shared::dashboard::{
    ActivityLogItem, AdminDashboardData, KpiBox, SiswaDashboardData, SiswaExamCard,
    TodayExamScheduleRow, TokenInfo,
};
use cbt_shared::legacy_codec::extract_kelas_ids;
use chrono::Local;
use sqlx::MySqlPool;

pub async fn get_token_info(pool: &MySqlPool) -> AppResult<TokenInfo> {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let row = sqlx::query(
        "SELECT token, auto, jarak, COALESCE(updated, '') AS updated FROM cbt_token LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    if let Some(r) = row {
        Ok(TokenInfo {
            token: get_str(&r, "token"),
            auto: get_i64(&r, "auto") == 1,
            jarak_menit: get_i32(&r, "jarak"),
            updated: get_str(&r, "updated"),
            server_now: now,
        })
    } else {
        Ok(TokenInfo {
            token: "------".to_string(),
            auto: false,
            jarak_menit: 15,
            updated: now.clone(),
            server_now: now,
        })
    }
}

pub async fn get_running_texts(pool: &MySqlPool) -> AppResult<Vec<String>> {
    let rows = sqlx::query("SELECT COALESCE(text, '') AS text FROM running_text ORDER BY id_text ASC")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| get_str(&r, "text"))
        .filter(|s| !s.trim().is_empty())
        .collect())
}

pub async fn get_admin_dashboard(pool: &MySqlPool) -> AppResult<AdminDashboardData> {
    let setting = get_school_setting(pool).await?;
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let total_siswa: (i64,) = sqlx::query_as(
        "SELECT COUNT(DISTINCT ks.id_siswa)
         FROM kelas_siswa ks
         INNER JOIN buku_induk bi ON bi.id_siswa = ks.id_siswa AND bi.status = 1
         WHERE ks.id_tp = ? AND ks.id_smt = ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(pool)
    .await?;

    let total_rombel: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM master_kelas WHERE id_tp = ? AND id_smt = ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(pool)
    .await?;

    let total_guru: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM master_guru")
        .fetch_one(pool)
        .await?;

    let total_wali: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM jabatan_guru WHERE id_jabatan = 4 AND id_tp = ? AND id_smt = ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(pool)
    .await?;

    let total_mapel: (i64,) = if setting.jenjang == 1 {
        sqlx::query_as("SELECT COUNT(*) FROM master_mapel WHERE jenjang = 0 OR jenjang = 1")
            .fetch_one(pool)
            .await?
    } else if setting.jenjang == 2 {
        sqlx::query_as("SELECT COUNT(*) FROM master_mapel WHERE jenjang = 2 OR jenjang = 1")
            .fetch_one(pool)
            .await?
    } else {
        sqlx::query_as("SELECT COUNT(*) FROM master_mapel")
            .fetch_one(pool)
            .await?
    };

    let total_ruang: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_ruang")
        .fetch_one(pool)
        .await?;
    let total_sesi: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_sesi")
        .fetch_one(pool)
        .await?;
    let total_bank: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal")
        .fetch_one(pool)
        .await?;
    let total_jadwal: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_jadwal WHERE id_tp = ? AND id_smt = ?",
    )
    .bind(id_tp.to_string())
    .bind(id_smt.to_string())
    .fetch_one(pool)
    .await?;

    let today = Local::now().format("%Y-%m-%d").to_string();
    let jadwal_rows = sqlx::query(
        "SELECT j.id_jadwal, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                COALESCE(b.bank_kode, '-') AS bank_kode,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                j.tgl_mulai, j.tgl_selesai, j.durasi_ujian, j.jam_ke,
                (SELECT COUNT(*) FROM cbt_siswa cs WHERE cs.id_jadwal = j.id_jadwal) AS jml_mulai,
                (SELECT COUNT(*) FROM cbt_siswa cs WHERE cs.id_jadwal = j.id_jadwal AND cs.status = 2) AS jml_selesai
         FROM cbt_jadwal j
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE j.id_tp = ? AND j.id_smt = ? AND j.status = 1
           AND j.tgl_mulai <= ? AND j.tgl_selesai >= ?
         ORDER BY j.jam_ke ASC, j.id_jadwal ASC",
    )
    .bind(id_tp.to_string())
    .bind(id_smt.to_string())
    .bind(&today)
    .bind(&today)
    .fetch_all(pool)
    .await?;

    let jadwal_hari_ini = jadwal_rows
        .into_iter()
        .map(|r| TodayExamScheduleRow {
            id_jadwal: get_i32(&r, "id_jadwal"),
            kode_jenis: get_str(&r, "kode_jenis"),
            bank_kode: get_str(&r, "bank_kode"),
            nama_mapel: get_str(&r, "nama_mapel"),
            tgl_mulai: get_str(&r, "tgl_mulai"),
            tgl_selesai: get_str(&r, "tgl_selesai"),
            durasi_ujian: get_i32(&r, "durasi_ujian"),
            jam_ke: get_i32(&r, "jam_ke"),
            jumlah_mulai: get_i64(&r, "jml_mulai"),
            jumlah_selesai: get_i64(&r, "jml_selesai"),
        })
        .collect();

    let logs_staff = fetch_recent_logs(pool, false, 15).await?;
    let logs_siswa = fetch_recent_logs(pool, true, 15).await?;
    let token = get_token_info(pool).await?;
    let running_texts = get_running_texts(pool).await?;

    Ok(AdminDashboardData {
        info_boxes: vec![
            KpiBox {
                title: "Siswa".into(),
                total: total_siswa.0,
                color: "blue".into(),
                url: "/datasiswa".into(),
                icon: "users".into(),
            },
            KpiBox {
                title: "Rombel".into(),
                total: total_rombel.0,
                color: "cyan".into(),
                url: "/datakelas".into(),
                icon: "school".into(),
            },
            KpiBox {
                title: "Guru".into(),
                total: total_guru.0,
                color: "teal".into(),
                url: "/dataguru".into(),
                icon: "user-tie".into(),
            },
            KpiBox {
                title: "Wali Kelas".into(),
                total: total_wali.0,
                color: "fuchsia".into(),
                url: "/dataguru".into(),
                icon: "chalkboard".into(),
            },
            KpiBox {
                title: "Mapel".into(),
                total: total_mapel.0,
                color: "success".into(),
                url: "/datamapel".into(),
                icon: "book".into(),
            },
        ],
        ujian_boxes: vec![
            KpiBox {
                title: "Ruang".into(),
                total: total_ruang.0,
                color: "indigo".into(),
                url: "/cbtruang".into(),
                icon: "door-closed".into(),
            },
            KpiBox {
                title: "Sesi".into(),
                total: total_sesi.0,
                color: "maroon".into(),
                url: "/cbtsesi".into(),
                icon: "clock".into(),
            },
            KpiBox {
                title: "Bank Soal".into(),
                total: total_bank.0,
                color: "green".into(),
                url: "/cbtbanksoal".into(),
                icon: "folder".into(),
            },
            KpiBox {
                title: "Jadwal".into(),
                total: total_jadwal.0,
                color: "teal".into(),
                url: "/cbtjadwal".into(),
                icon: "calendar".into(),
            },
        ],
        token,
        running_texts,
        jadwal_hari_ini,
        logs_staff,
        logs_siswa,
    })
}

pub async fn get_guru_dashboard(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
) -> AppResult<AdminDashboardData> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let guru_row = sqlx::query(
        "SELECT id_guru FROM master_guru WHERE id_user = ? OR username = ? LIMIT 1",
    )
    .bind(user_id as i32)
    .bind(username)
    .fetch_optional(pool)
    .await?;
    let id_guru = guru_row.map(|r| get_i32(&r, "id_guru")).unwrap_or(0);

    let total_bank: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_guru_id = ?")
            .bind(id_guru)
            .fetch_one(pool)
            .await?;

    let total_jadwal: (i64,) = sqlx::query_as(
        "SELECT COUNT(*)
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         WHERE j.id_tp = ? AND j.id_smt = ? AND b.bank_guru_id = ?",
    )
    .bind(id_tp.to_string())
    .bind(id_smt.to_string())
    .bind(id_guru)
    .fetch_one(pool)
    .await?;

    let total_rekap: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_rekap_jadwal WHERE id_guru = ?",
    )
    .bind(id_guru)
    .fetch_one(pool)
    .await?;

    let total_rombel: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM master_kelas WHERE id_tp = ? AND id_smt = ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(pool)
    .await?;

    let total_siswa: (i64,) = sqlx::query_as(
        "SELECT COUNT(DISTINCT ks.id_siswa)
         FROM kelas_siswa ks
         INNER JOIN buku_induk bi ON bi.id_siswa = ks.id_siswa AND bi.status = 1
         WHERE ks.id_tp = ? AND ks.id_smt = ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(pool)
    .await?;

    let today = Local::now().format("%Y-%m-%d").to_string();
    let jadwal_rows = sqlx::query(
        "SELECT j.id_jadwal, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                COALESCE(b.bank_kode, '-') AS bank_kode,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                j.tgl_mulai, j.tgl_selesai, j.durasi_ujian, j.jam_ke,
                (SELECT COUNT(*) FROM cbt_siswa cs FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE cs.id_jadwal = j.id_jadwal) AS jml_mulai,
                0 AS jml_selesai
         FROM cbt_jadwal j
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank AND b.bank_guru_id = ?
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE j.id_tp = ? AND j.id_smt = ? AND j.status = 1
           AND j.tgl_mulai <= ? AND j.tgl_selesai >= ?
         ORDER BY j.jam_ke ASC, j.id_jadwal ASC",
    )
    .bind(id_guru)
    .bind(id_tp.to_string())
    .bind(id_smt.to_string())
    .bind(&today)
    .bind(&today)
    .fetch_all(pool)
    .await?;

    let jadwal_hari_ini = jadwal_rows
        .into_iter()
        .map(|r| TodayExamScheduleRow {
            id_jadwal: get_i32(&r, "id_jadwal"),
            kode_jenis: get_str(&r, "kode_jenis"),
            bank_kode: get_str(&r, "bank_kode"),
            nama_mapel: get_str(&r, "nama_mapel"),
            tgl_mulai: get_str(&r, "tgl_mulai"),
            tgl_selesai: get_str(&r, "tgl_selesai"),
            durasi_ujian: get_i32(&r, "durasi_ujian"),
            jam_ke: get_i32(&r, "jam_ke"),
            jumlah_mulai: get_i64(&r, "jml_mulai"),
            jumlah_selesai: get_i64(&r, "jml_selesai"),
        })
        .collect();

    let own_logs_rows = sqlx::query(
        "SELECT l.id_log, DATE_FORMAT(l.log_time, '%Y-%m-%d %H:%i:%s') AS log_time,
                COALESCE(u.username, '-') AS username,
                TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))) AS nama,
                l.id_group, l.name_group, l.log_type, l.log_desc
         FROM log l
         LEFT JOIN users u ON u.id = l.id_user
         WHERE l.id_user = ?
         ORDER BY l.id_log DESC
         LIMIT 15",
    )
    .bind(user_id as i64)
    .fetch_all(pool)
    .await?;

    let logs_staff = own_logs_rows
        .into_iter()
        .map(|r| {
            let uname = get_str(&r, "username");
            let nama_raw = get_str(&r, "nama");
            ActivityLogItem {
                id_log: get_i32(&r, "id_log"),
                log_time: get_str(&r, "log_time"),
                username: uname.clone(),
                nama: if nama_raw.is_empty() { uname } else { nama_raw },
                id_group: get_i32(&r, "id_group"),
                name_group: get_str(&r, "name_group"),
                log_type: get_i32(&r, "log_type"),
                log_desc: get_str(&r, "log_desc"),
            }
        })
        .collect();

    let token = get_token_info(pool).await?;
    let running_texts = get_running_texts(pool).await?;

    Ok(AdminDashboardData {
        info_boxes: vec![
            KpiBox {
                title: "Siswa Aktif".into(),
                total: total_siswa.0,
                color: "blue".into(),
                url: "/cbtstatus".into(),
                icon: "users".into(),
            },
            KpiBox {
                title: "Rombel".into(),
                total: total_rombel.0,
                color: "cyan".into(),
                url: "/cbtjadwal".into(),
                icon: "school".into(),
            },
            KpiBox {
                title: "Bank Soal Saya".into(),
                total: total_bank.0,
                color: "green".into(),
                url: "/cbtbanksoal".into(),
                icon: "folder".into(),
            },
            KpiBox {
                title: "Jadwal Saya".into(),
                total: total_jadwal.0,
                color: "teal".into(),
                url: "/cbtjadwal".into(),
                icon: "calendar".into(),
            },
            KpiBox {
                title: "Arsip Rekap".into(),
                total: total_rekap.0,
                color: "fuchsia".into(),
                url: "/cbtrekap".into(),
                icon: "award".into(),
            },
        ],
        ujian_boxes: vec![
            KpiBox {
                title: "Bank Soal".into(),
                total: total_bank.0,
                color: "green".into(),
                url: "/cbtbanksoal".into(),
                icon: "folder".into(),
            },
            KpiBox {
                title: "Jadwal".into(),
                total: total_jadwal.0,
                color: "teal".into(),
                url: "/cbtjadwal".into(),
                icon: "calendar".into(),
            },
            KpiBox {
                title: "Hasil Ujian".into(),
                total: total_jadwal.0,
                color: "indigo".into(),
                url: "/cbtnilai".into(),
                icon: "file-text".into(),
            },
            KpiBox {
                title: "Rekap Nilai".into(),
                total: total_rekap.0,
                color: "maroon".into(),
                url: "/cbtrekap".into(),
                icon: "award".into(),
            },
        ],
        token,
        running_texts,
        jadwal_hari_ini,
        logs_staff,
        logs_siswa: vec![],
    })
}

pub async fn fetch_recent_logs(
    pool: &MySqlPool,
    siswa_only: bool,
    limit: i64,
) -> AppResult<Vec<ActivityLogItem>> {
    let sql = if siswa_only {
        "SELECT l.id_log, DATE_FORMAT(l.log_time, '%Y-%m-%d %H:%i:%s') AS log_time,
                COALESCE(u.username, '-') AS username,
                TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))) AS nama,
                l.id_group, l.name_group, l.log_type, l.log_desc
         FROM log l
         LEFT JOIN users u ON u.id = l.id_user
         WHERE l.id_group = 3
         ORDER BY l.id_log DESC
         LIMIT ?"
    } else {
        "SELECT l.id_log, DATE_FORMAT(l.log_time, '%Y-%m-%d %H:%i:%s') AS log_time,
                COALESCE(u.username, '-') AS username,
                TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))) AS nama,
                l.id_group, l.name_group, l.log_type, l.log_desc
         FROM log l
         LEFT JOIN users u ON u.id = l.id_user
         WHERE l.id_group IN (1, 2)
         ORDER BY l.id_log DESC
         LIMIT ?"
    };

    let rows = sqlx::query(sql).bind(limit).fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let username = get_str(&r, "username");
            let nama_raw = get_str(&r, "nama");
            ActivityLogItem {
                id_log: get_i32(&r, "id_log"),
                log_time: get_str(&r, "log_time"),
                username: username.clone(),
                nama: if nama_raw.is_empty() {
                    username
                } else {
                    nama_raw
                },
                id_group: get_i32(&r, "id_group"),
                name_group: get_str(&r, "name_group"),
                log_type: get_i32(&r, "log_type"),
                log_desc: get_str(&r, "log_desc"),
            }
        })
        .collect())
}

pub async fn get_siswa_dashboard(
    pool: &MySqlPool,
    username: &str,
) -> AppResult<SiswaDashboardData> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let siswa = sqlx::query(
        "SELECT s.id_siswa, s.nis, s.nama, s.agama,
                ks.id_kelas, mk.nama_kelas, mk.level_id,
                np.nomor_peserta,
                r.nama_ruang, se.nama_sesi,
                CONCAT(LEFT(CAST(se.waktu_mulai AS CHAR), 5), ' - ', LEFT(CAST(se.waktu_akhir AS CHAR), 5)) AS waktu_sesi
         FROM master_siswa s
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ? AND ss.smt_id = ?
         LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ? AND np.id_smt = ?
         LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
         LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
         WHERE s.username = ?
         LIMIT 1",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(id_tp)
    .bind(id_smt)
    .bind(id_tp)
    .bind(id_smt)
    .bind(username)
    .fetch_optional(pool)
    .await?;

    let running_texts = get_running_texts(pool).await?;

    let Some(s) = siswa else {
        return Ok(SiswaDashboardData {
            nis: "-".into(),
            nama: username.into(),
            agama: None,
            nama_kelas: None,
            nomor_peserta: None,
            nama_ruang: None,
            nama_sesi: None,
            waktu_sesi: None,
            running_texts,
            jadwal_hari_ini: vec![],
            jadwal_sebelumnya: vec![],
        });
    };

    let id_siswa = get_i32(&s, "id_siswa");
    let id_kelas = get_opt_i32(&s, "id_kelas");
    let level_id = get_opt_i32(&s, "level_id");
    let agama = get_opt_str(&s, "agama");

    let mut jadwal_hari_ini = Vec::new();
    let mut jadwal_sebelumnya = Vec::new();
    let today = Local::now().format("%Y-%m-%d").to_string();

    if let (Some(kls), Some(lvl)) = (id_kelas, level_id) {
        let rows = sqlx::query(
            "SELECT j.id_jadwal, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                    b.bank_kode, b.bank_kelas, COALESCE(b.soal_agama, '-') AS soal_agama,
                    COALESCE(m.nama_mapel, '-') AS nama_mapel,
                    j.tgl_mulai, j.tgl_selesai, j.durasi_ujian, j.token, j.hasil_tampil,
                    COALESCE(cs.status, 0) AS status_pengerjaan
             FROM cbt_jadwal j
             INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
             LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
             LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
             LEFT JOIN cbt_siswa cs ON cs.id_jadwal = j.id_jadwal AND cs.id_siswa = ?
             WHERE j.id_tp = ? AND j.id_smt = ? AND j.status = 1
               AND b.status_soal = 1 AND b.bank_level = ?
               AND j.tgl_mulai <= ? AND j.tgl_selesai >= ?
             ORDER BY j.tgl_mulai DESC, j.jam_ke ASC",
        )
        .bind(id_siswa)
        .bind(id_tp.to_string())
        .bind(id_smt.to_string())
        .bind(lvl.to_string())
        .bind(&today)
        .bind(&today)
        .fetch_all(pool)
        .await?;

        for r in rows {
            let bank_kelas = get_str(&r, "bank_kelas");
            let kelas_ids = extract_kelas_ids(&bank_kelas);
            if !kelas_ids.contains(&kls) {
                continue;
            }
            let soal_agama = get_str(&r, "soal_agama");
            if soal_agama != "-" && soal_agama != "0" && Some(soal_agama.as_str()) != agama.as_deref() {
                continue;
            }
            let tgl_mulai = get_str(&r, "tgl_mulai");
            let card = SiswaExamCard {
                id_jadwal: get_i32(&r, "id_jadwal"),
                kode_jenis: get_str(&r, "kode_jenis"),
                bank_kode: get_str(&r, "bank_kode"),
                nama_mapel: get_str(&r, "nama_mapel"),
                tgl_mulai: tgl_mulai.clone(),
                tgl_selesai: get_str(&r, "tgl_selesai"),
                durasi_ujian: get_i32(&r, "durasi_ujian"),
                status_pengerjaan: get_i32(&r, "status_pengerjaan"),
                token_required: get_i64(&r, "token") == 1,
                hasil_tampil: get_i64(&r, "hasil_tampil") == 1,
            };
            if tgl_mulai == today {
                jadwal_hari_ini.push(card);
            } else {
                jadwal_sebelumnya.push(card);
            }
        }
    }

    Ok(SiswaDashboardData {
        nis: get_str(&s, "nis"),
        nama: get_str(&s, "nama"),
        agama,
        nama_kelas: get_opt_str(&s, "nama_kelas"),
        nomor_peserta: get_opt_str(&s, "nomor_peserta"),
        nama_ruang: get_opt_str(&s, "nama_ruang"),
        nama_sesi: get_opt_str(&s, "nama_sesi"),
        waktu_sesi: get_opt_str(&s, "waktu_sesi"),
        running_texts,
        jadwal_hari_ini,
        jadwal_sebelumnya,
    })
}
