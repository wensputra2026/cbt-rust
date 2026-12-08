use crate::config::AppConfig;
use crate::security::hash_password;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::MySqlPool;
use std::time::Duration;

const SKEMA_SQL: &str = include_str!("../migrations/001_skema_awal.sql");

pub async fn init_db(cfg: &AppConfig) -> Result<MySqlPool, sqlx::Error> {
    let pool = MySqlPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .min_connections(cfg.db_min_connections)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .connect(&cfg.database_url)
        .await?;

    // Jalankan skema DDL secara idempoten (CREATE TABLE IF NOT EXISTS)
    for stmt in SKEMA_SQL.split(';') {
        let s = stmt.trim();
        if s.is_empty() || s.starts_with("--") && !s.contains('\n') {
            continue;
        }
        // Buang baris komentar di awal pernyataan
        let cleaned: String = s
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            continue;
        }
        sqlx::query(cleaned).execute(&pool).await?;
    }

    seed_initial_data(&pool).await?;
    Ok(pool)
}

async fn seed_initial_data(pool: &MySqlPool) -> Result<(), sqlx::Error> {
    // 1. Pengaturan sekolah default (generik — dapat diubah melalui menu Profile Sekolah)
    let defaults = [
        ("nama_sekolah", "SMA NEGERI CONTOH", "Nama resmi satuan pendidikan"),
        ("npsn", "00000000", "Nomor Pokok Sekolah Nasional"),
        ("jenjang", "SMA", "Jenjang pendidikan (SD/SMP/SMA/SMK)"),
        ("alamat_sekolah", "Jl. Pendidikan No. 1, Kabupaten / Kota", "Alamat lengkap sekolah"),
        ("kota", "Kota / Kabupaten", "Kabupaten/Kota untuk kop dokumen A4"),
        ("kepala_sekolah", "Kepala Sekolah", "Nama kepala sekolah"),
        ("nip_kepala", "-", "NIP kepala sekolah"),
        ("tahun_pelajaran_aktif", "2026/2027 Ganjil", "Label tahun pelajaran aktif"),
        ("logo_kiri_url", "", "Logo sekolah (kiri kop & favicon)"),
        ("logo_kanan_url", "", "Logo pemda/yayasan (kanan kop)"),
        ("ttd_kepala_url", "", "Gambar tanda tangan kepala sekolah"),
        ("latar_login_url", "", "Gambar latar halaman masuk"),
    ];
    for (k, v, d) in defaults {
        sqlx::query(
            "INSERT IGNORE INTO pengaturan_sekolah (kunci, nilai, deskripsi) VALUES (?, ?, ?)",
        )
        .bind(k)
        .bind(v)
        .bind(d)
        .execute(pool)
        .await?;
    }

    // 2. Tahun pelajaran aktif default
    let tp_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tahun_pelajaran")
        .fetch_one(pool)
        .await?;
    if tp_count.0 == 0 {
        sqlx::query(
            "INSERT INTO tahun_pelajaran (nama_tahun, semester, tanggal_mulai, tanggal_selesai, status_aktif)
             VALUES ('2026/2027', 'ganjil', '2026-07-13', '2026-12-19', 1)",
        )
        .execute(pool)
        .await?;
    }

    // 3. Token global default
    sqlx::query(
        "INSERT IGNORE INTO token_global (id, kode_token, otomatis, interval_menit) VALUES (1, 'GARUDA', 0, 15)",
    )
    .execute(pool)
    .await?;

    // 4. Konfigurasi sinkronisasi default
    sqlx::query(
        "INSERT IGNORE INTO konfigurasi_sinkronisasi (id, base_url, api_token, sandi_guru_bawaan, sandi_siswa_bawaan)
         VALUES (1, '', '', 'GarudaGuru2026!', 'GarudaSiswa2026!')",
    )
    .execute(pool)
    .await?;

    // 5. Jenis Ujian, Sesi, Ruang default
    for (kd, nm) in [("PH", "Penilaian Harian"), ("PTS", "Penilaian Tengah Semester"), ("PAS", "Penilaian Akhir Semester"), ("US", "Ujian Sekolah")] {
        sqlx::query("INSERT IGNORE INTO jenis_ujian (kode_jenis, nama_jenis, status_aktif) VALUES (?, ?, 1)")
            .bind(kd)
            .bind(nm)
            .execute(pool)
            .await?;
    }
    for (kd, nm, m, s) in [
        ("S1", "Sesi 1 (Pagi)", "07:30", "09:30"),
        ("S2", "Sesi 2 (Siang)", "10:00", "12:00"),
        ("S3", "Sesi 3 (Sore)", "13:00", "15:00"),
    ] {
        sqlx::query("INSERT IGNORE INTO sesi_waktu (kode_sesi, nama_sesi, waktu_mulai, waktu_selesai, status_aktif) VALUES (?, ?, ?, ?, 1)")
            .bind(kd)
            .bind(nm)
            .bind(m)
            .bind(s)
            .execute(pool)
            .await?;
    }
    for (kd, nm, lok, kap) in [
        ("R-LAB1", "Lab Komputer 1", "Gedung A Lt. 1", 36),
        ("R-LAB2", "Lab Komputer 2", "Gedung A Lt. 2", 36),
    ] {
        sqlx::query("INSERT IGNORE INTO ruang_ujian (kode_ruang, nama_ruang, lokasi, kapasitas, status_aktif) VALUES (?, ?, ?, ?, 1)")
            .bind(kd)
            .bind(nm)
            .bind(lok)
            .bind(kap)
            .execute(pool)
            .await?;
    }

    // 6. Akun bawaan Administrator & Proktor (idempoten)
    let admin_exists: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM pengguna WHERE nama_pengguna = 'admin'")
            .fetch_one(pool)
            .await?;
    if admin_exists.0 == 0 {
        let h_admin = hash_password("GarudaAdmin2026!").expect("hash admin");
        let h_proktor = hash_password("GarudaProktor2026!").expect("hash proktor");
        let h_guru = hash_password("GarudaGuru2026!").expect("hash guru");
        let h_siswa = hash_password("GarudaSiswa2026!").expect("hash siswa");

        sqlx::query(
            "INSERT INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
             VALUES ('admin', 'admin@sekolah.sch.id', ?, 'Administrator Utama', 'administrator', 1)",
        )
        .bind(&h_admin)
        .execute(pool)
        .await?;

        sqlx::query(
            "INSERT IGNORE INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
             VALUES ('proktor', 'proktor@sekolah.sch.id', ?, 'Proktor CBT Utama', 'proktor', 1)",
        )
        .bind(&h_proktor)
        .execute(pool)
        .await?;

        // Contoh mapel, jurusan, kelas, guru, siswa agar langsung siap uji coba
        sqlx::query("INSERT IGNORE INTO jurusan (kode_jurusan, nama_jurusan, keterangan, status_aktif) VALUES ('KM', 'Kurikulum Merdeka', 'Fase E & F', 1)")
            .execute(pool)
            .await?;

        let tp_id: (u64,) = sqlx::query_as("SELECT id FROM tahun_pelajaran WHERE status_aktif = 1 LIMIT 1")
            .fetch_one(pool)
            .await?;

        sqlx::query(
            "INSERT IGNORE INTO mata_pelajaran (kode_mapel, nama_mapel, kelompok, kkm, status_aktif)
             VALUES ('MTK', 'Matematika Wajib', 'Umum', 75, 1), ('KIM', 'Kimia', 'Peminatan', 75, 1)",
        )
        .execute(pool)
        .await?;

        let res_g = sqlx::query(
            "INSERT IGNORE INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
             VALUES ('guru.matematika', 'guru.mtk@sekolah.sch.id', ?, 'Siti Rahmawati, S.Pd.', 'guru', 1)",
        )
        .bind(&h_guru)
        .execute(pool)
        .await?;
        if res_g.last_insert_id() > 0 {
            let gid_res = sqlx::query(
                "INSERT IGNORE INTO guru (pengguna_id, nip, jenis_kelamin, status_kepegawaian, jabatan, status_aktif)
                 VALUES (?, '198701012015032001', 'P', 'PNS', 'Guru Mapel', 1)",
            )
            .bind(res_g.last_insert_id())
            .execute(pool)
            .await?;
            let mapel_mtk: Option<(u64,)> =
                sqlx::query_as("SELECT id FROM mata_pelajaran WHERE kode_mapel = 'MTK' LIMIT 1")
                    .fetch_optional(pool)
                    .await?;
            if let Some((mid,)) = mapel_mtk {
                let _ = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
                    .bind(gid_res.last_insert_id())
                    .bind(mid)
                    .execute(pool)
                    .await;
            }
        }

        let res_k = sqlx::query(
            "INSERT IGNORE INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, kapasitas, status_aktif)
             VALUES (?, 'X-IPA-1', 'X IPA 1', 'X', 'MIPA', 36, 1)",
        )
        .bind(tp_id.0)
        .execute(pool)
        .await?;
        let kelas_id = if res_k.last_insert_id() > 0 {
            res_k.last_insert_id()
        } else {
            let k: (u64,) = sqlx::query_as("SELECT id FROM kelas ORDER BY id ASC LIMIT 1")
                .fetch_one(pool)
                .await?;
            k.0
        };

        let res_s = sqlx::query(
            "INSERT IGNORE INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
             VALUES ('siswa.001', 'siswa.001@sekolah.sch.id', ?, 'Ahmad Fauzan Pratama', 'siswa', 1)",
        )
        .bind(&h_siswa)
        .execute(pool)
        .await?;
        if res_s.last_insert_id() > 0 {
            let _ = sqlx::query(
                "INSERT IGNORE INTO siswa (pengguna_id, kelas_id, nis, nisn, nomor_peserta, jenis_kelamin, status_aktif)
                 VALUES (?, ?, '2026001', '0091234501', '01-001-001', 'L', 1)",
            )
            .bind(res_s.last_insert_id())
            .bind(kelas_id)
            .execute(pool)
            .await;
        }
    }

    Ok(())
}
