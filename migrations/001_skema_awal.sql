-- CBT Garuda Rust — Skema Basis Data Terpadu & Terindeks untuk 2.000+ Siswa Simultan

CREATE TABLE IF NOT EXISTS pengguna (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    nama_pengguna VARCHAR(120) NOT NULL,
    email VARCHAR(160) NULL,
    kata_sandi VARCHAR(255) NOT NULL,
    nama_lengkap VARCHAR(160) NOT NULL,
    peran ENUM('administrator','proktor','guru','siswa') NOT NULL DEFAULT 'siswa',
    foto_url VARCHAR(255) NOT NULL DEFAULT '',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    terakhir_masuk_pada DATETIME NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    diperbarui_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_pengguna_username (nama_pengguna),
    KEY idx_pengguna_email (email),
    KEY idx_pengguna_peran_aktif (peran, status_aktif)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS sesi_pengguna (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    token_hash CHAR(64) NOT NULL,
    pengguna_id BIGINT UNSIGNED NOT NULL,
    alamat_ip VARCHAR(64) NOT NULL DEFAULT '',
    agen_pengguna VARCHAR(255) NOT NULL DEFAULT '',
    kedaluwarsa_pada DATETIME NOT NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_sesi_token (token_hash),
    KEY idx_sesi_pengguna (pengguna_id),
    KEY idx_sesi_exp (kedaluwarsa_pada),
    CONSTRAINT fk_sesi_pengguna FOREIGN KEY (pengguna_id) REFERENCES pengguna(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS pengaturan_sekolah (
    kunci VARCHAR(80) NOT NULL,
    nilai TEXT NOT NULL,
    deskripsi VARCHAR(255) NOT NULL DEFAULT '',
    diperbarui_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (kunci)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS log_aktivitas (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    pengguna_id BIGINT UNSIGNED NULL,
    nama_pengguna VARCHAR(120) NOT NULL DEFAULT '',
    peran VARCHAR(32) NOT NULL DEFAULT '',
    aksi VARCHAR(80) NOT NULL,
    entitas VARCHAR(80) NOT NULL DEFAULT '',
    keterangan TEXT NOT NULL,
    alamat_ip VARCHAR(64) NOT NULL DEFAULT '',
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_log_waktu (dibuat_pada),
    KEY idx_log_pengguna (pengguna_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS pengumuman (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    judul VARCHAR(180) NOT NULL,
    isi TEXT NOT NULL,
    target_peran ENUM('semua','guru','siswa') NOT NULL DEFAULT 'semua',
    penting TINYINT(1) NOT NULL DEFAULT 0,
    dibuat_oleh BIGINT UNSIGNED NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_pengumuman_target (target_peran, dibuat_pada)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS tahun_pelajaran (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    nama_tahun VARCHAR(20) NOT NULL,
    semester ENUM('ganjil','genap') NOT NULL DEFAULT 'ganjil',
    tanggal_mulai DATE NULL,
    tanggal_selesai DATE NULL,
    status_aktif TINYINT(1) NOT NULL DEFAULT 0,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_tp_semester (nama_tahun, semester),
    KEY idx_tp_aktif (status_aktif)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS jurusan (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_jurusan VARCHAR(30) NOT NULL,
    nama_jurusan VARCHAR(120) NOT NULL,
    keterangan VARCHAR(255) NOT NULL DEFAULT '',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_jurusan_kode (kode_jurusan)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS mata_pelajaran (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_mapel VARCHAR(40) NOT NULL,
    nama_mapel VARCHAR(160) NOT NULL,
    kelompok VARCHAR(80) NOT NULL DEFAULT 'Umum',
    kkm INT NOT NULL DEFAULT 75,
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_mapel_kode (kode_mapel),
    KEY idx_mapel_aktif (status_aktif, nama_mapel)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS guru (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    pengguna_id BIGINT UNSIGNED NOT NULL,
    nip VARCHAR(40) NULL,
    nuptk VARCHAR(40) NULL,
    jenis_kelamin ENUM('L','P') NOT NULL DEFAULT 'L',
    status_kepegawaian VARCHAR(60) NOT NULL DEFAULT 'ASN',
    jabatan VARCHAR(80) NOT NULL DEFAULT 'Guru Mapel',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_guru_pengguna (pengguna_id),
    KEY idx_guru_nip (nip),
    KEY idx_guru_nuptk (nuptk),
    CONSTRAINT fk_guru_pengguna FOREIGN KEY (pengguna_id) REFERENCES pengguna(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS guru_mata_pelajaran (
    guru_id BIGINT UNSIGNED NOT NULL,
    mata_pelajaran_id BIGINT UNSIGNED NOT NULL,
    PRIMARY KEY (guru_id, mata_pelajaran_id),
    CONSTRAINT fk_gmp_guru FOREIGN KEY (guru_id) REFERENCES guru(id) ON DELETE CASCADE,
    CONSTRAINT fk_gmp_mapel FOREIGN KEY (mata_pelajaran_id) REFERENCES mata_pelajaran(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS kelas (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    tahun_pelajaran_id BIGINT UNSIGNED NOT NULL,
    kode_kelas VARCHAR(40) NOT NULL,
    nama_kelas VARCHAR(120) NOT NULL,
    tingkat VARCHAR(10) NOT NULL DEFAULT 'X',
    jurusan_id BIGINT UNSIGNED NULL,
    jurusan VARCHAR(100) NOT NULL DEFAULT 'Umum',
    wali_kelas_guru_id BIGINT UNSIGNED NULL,
    kapasitas INT NOT NULL DEFAULT 36,
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_kelas_tp_kode (tahun_pelajaran_id, kode_kelas),
    KEY idx_kelas_tp_aktif (tahun_pelajaran_id, status_aktif),
    KEY idx_kelas_wali (wali_kelas_guru_id),
    CONSTRAINT fk_kelas_tp FOREIGN KEY (tahun_pelajaran_id) REFERENCES tahun_pelajaran(id) ON DELETE RESTRICT,
    CONSTRAINT fk_kelas_jurusan FOREIGN KEY (jurusan_id) REFERENCES jurusan(id) ON DELETE SET NULL,
    CONSTRAINT fk_kelas_wali FOREIGN KEY (wali_kelas_guru_id) REFERENCES guru(id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS siswa (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    pengguna_id BIGINT UNSIGNED NOT NULL,
    kelas_id BIGINT UNSIGNED NULL,
    nis VARCHAR(40) NOT NULL,
    nisn VARCHAR(40) NULL,
    nomor_peserta VARCHAR(60) NULL,
    jenis_kelamin ENUM('L','P') NOT NULL DEFAULT 'L',
    ruang_ujian VARCHAR(80) NOT NULL DEFAULT '',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_siswa_pengguna (pengguna_id),
    UNIQUE KEY uq_siswa_nis (nis),
    KEY idx_siswa_nisn (nisn),
    KEY idx_siswa_nopes (nomor_peserta),
    KEY idx_siswa_kelas_aktif (kelas_id, status_aktif),
    CONSTRAINT fk_siswa_pengguna FOREIGN KEY (pengguna_id) REFERENCES pengguna(id) ON DELETE CASCADE,
    CONSTRAINT fk_siswa_kelas FOREIGN KEY (kelas_id) REFERENCES kelas(id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS ekstrakurikuler (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_ekstra VARCHAR(30) NOT NULL,
    nama_ekstra VARCHAR(120) NOT NULL,
    pembina_guru_id BIGINT UNSIGNED NULL,
    jadwal VARCHAR(120) NOT NULL DEFAULT '',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    UNIQUE KEY uq_ekstra_kode (kode_ekstra),
    CONSTRAINT fk_ekstra_pembina FOREIGN KEY (pembina_guru_id) REFERENCES guru(id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS anggota_ekstrakurikuler (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    ekstrakurikuler_id BIGINT UNSIGNED NOT NULL,
    siswa_id BIGINT UNSIGNED NOT NULL,
    jabatan VARCHAR(60) NOT NULL DEFAULT 'Anggota',
    PRIMARY KEY (id),
    UNIQUE KEY uq_ae (ekstrakurikuler_id, siswa_id),
    CONSTRAINT fk_ae_ekstra FOREIGN KEY (ekstrakurikuler_id) REFERENCES ekstrakurikuler(id) ON DELETE CASCADE,
    CONSTRAINT fk_ae_siswa FOREIGN KEY (siswa_id) REFERENCES siswa(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS alumni (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    nis VARCHAR(40) NOT NULL,
    nisn VARCHAR(40) NOT NULL DEFAULT '',
    nama_lengkap VARCHAR(160) NOT NULL,
    kelas_terakhir VARCHAR(80) NOT NULL DEFAULT '',
    jurusan_terakhir VARCHAR(80) NOT NULL DEFAULT '',
    tahun_lulus INT NOT NULL,
    status_lanjut VARCHAR(120) NOT NULL DEFAULT '',
    nomor_telepon VARCHAR(40) NOT NULL DEFAULT '',
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_alumni_tahun (tahun_lulus)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS struktur_kelas (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kelas_id BIGINT UNSIGNED NULL,
    jabatan VARCHAR(60) NOT NULL,
    siswa_id BIGINT UNSIGNED NOT NULL,
    urutan INT NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    KEY idx_sk_kelas (kelas_id),
    CONSTRAINT fk_sk_kelas FOREIGN KEY (kelas_id) REFERENCES kelas(id) ON DELETE CASCADE,
    CONSTRAINT fk_sk_siswa FOREIGN KEY (siswa_id) REFERENCES siswa(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS catatan_wali_kelas (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kelas_id BIGINT UNSIGNED NULL,
    siswa_id BIGINT UNSIGNED NOT NULL,
    tahun_pelajaran_id BIGINT UNSIGNED NULL,
    kategori VARCHAR(40) NOT NULL DEFAULT 'Pembinaan',
    catatan TEXT NOT NULL,
    dibuat_oleh BIGINT UNSIGNED NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_cwk_kelas (kelas_id),
    CONSTRAINT fk_cwk_kelas FOREIGN KEY (kelas_id) REFERENCES kelas(id) ON DELETE CASCADE,
    CONSTRAINT fk_cwk_siswa FOREIGN KEY (siswa_id) REFERENCES siswa(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS jenis_ujian (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_jenis VARCHAR(30) NOT NULL,
    nama_jenis VARCHAR(120) NOT NULL,
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    UNIQUE KEY uq_jenis_kode (kode_jenis)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS sesi_waktu (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_sesi VARCHAR(30) NOT NULL,
    nama_sesi VARCHAR(120) NOT NULL,
    waktu_mulai VARCHAR(10) NOT NULL DEFAULT '07:30',
    waktu_selesai VARCHAR(10) NOT NULL DEFAULT '09:30',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    UNIQUE KEY uq_sesi_kode (kode_sesi)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS ruang_ujian (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_ruang VARCHAR(30) NOT NULL,
    nama_ruang VARCHAR(120) NOT NULL,
    lokasi VARCHAR(120) NOT NULL DEFAULT '',
    kapasitas INT NOT NULL DEFAULT 36,
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    UNIQUE KEY uq_ruang_kode (kode_ruang)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS sesi_ruang_siswa (
    siswa_id BIGINT UNSIGNED NOT NULL,
    ruang_ujian_id BIGINT UNSIGNED NULL,
    sesi_waktu_id BIGINT UNSIGNED NULL,
    PRIMARY KEY (siswa_id),
    CONSTRAINT fk_srs_siswa FOREIGN KEY (siswa_id) REFERENCES siswa(id) ON DELETE CASCADE,
    CONSTRAINT fk_srs_ruang FOREIGN KEY (ruang_ujian_id) REFERENCES ruang_ujian(id) ON DELETE SET NULL,
    CONSTRAINT fk_srs_sesi FOREIGN KEY (sesi_waktu_id) REFERENCES sesi_waktu(id) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS bank_soal (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_bank VARCHAR(50) NOT NULL,
    judul_bank VARCHAR(180) NOT NULL,
    mata_pelajaran_id BIGINT UNSIGNED NOT NULL,
    tingkat VARCHAR(16) NOT NULL DEFAULT 'X',
    pembuat_id BIGINT UNSIGNED NOT NULL,
    deskripsi TEXT NOT NULL,
    status_publikasi ENUM('draf','aktif','arsip') NOT NULL DEFAULT 'draf',
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_bank_kode (kode_bank),
    KEY idx_bank_mapel (mata_pelajaran_id),
    KEY idx_bank_pembuat (pembuat_id),
    CONSTRAINT fk_bank_mapel FOREIGN KEY (mata_pelajaran_id) REFERENCES mata_pelajaran(id) ON DELETE RESTRICT,
    CONSTRAINT fk_bank_pembuat FOREIGN KEY (pembuat_id) REFERENCES pengguna(id) ON DELETE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS soal (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    bank_soal_id BIGINT UNSIGNED NOT NULL,
    nomor_urut INT NOT NULL DEFAULT 1,
    tipe_soal ENUM('pg','pg_kompleks','benar_salah','menjodohkan','isian_singkat','esai') NOT NULL DEFAULT 'pg',
    tingkat_kesulitan ENUM('mudah','sedang','sulit') NOT NULL DEFAULT 'sedang',
    bobot DOUBLE NOT NULL DEFAULT 1.0,
    pertanyaan MEDIUMTEXT NOT NULL,
    opsi_json MEDIUMTEXT NOT NULL,
    kunci_jawaban TEXT NOT NULL,
    pembahasan MEDIUMTEXT NOT NULL,
    media_url VARCHAR(255) NOT NULL DEFAULT '',
    status_aktif TINYINT(1) NOT NULL DEFAULT 1,
    PRIMARY KEY (id),
    KEY idx_soal_bank (bank_soal_id, nomor_urut),
    CONSTRAINT fk_soal_bank FOREIGN KEY (bank_soal_id) REFERENCES bank_soal(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS jadwal_ujian (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kode_ujian VARCHAR(50) NOT NULL,
    judul_ujian VARCHAR(180) NOT NULL,
    bank_soal_id BIGINT UNSIGNED NOT NULL,
    jenis_ujian_id BIGINT UNSIGNED NULL,
    tahun_pelajaran_id BIGINT UNSIGNED NOT NULL,
    durasi_menit INT NOT NULL DEFAULT 90,
    waktu_mulai DATETIME NOT NULL,
    waktu_selesai DATETIME NOT NULL,
    token_ujian VARCHAR(20) NOT NULL DEFAULT 'GARUDA',
    acak_soal TINYINT(1) NOT NULL DEFAULT 1,
    acak_opsi TINYINT(1) NOT NULL DEFAULT 1,
    tampilkan_nilai TINYINT(1) NOT NULL DEFAULT 1,
    maks_pelanggaran INT NOT NULL DEFAULT 5,
    status_ujian ENUM('draf','terjadwal','berlangsung','selesai') NOT NULL DEFAULT 'terjadwal',
    dibuat_oleh BIGINT UNSIGNED NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uq_jadwal_kode (kode_ujian),
    KEY idx_jadwal_tp_status (tahun_pelajaran_id, status_ujian),
    CONSTRAINT fk_jadwal_bank FOREIGN KEY (bank_soal_id) REFERENCES bank_soal(id) ON DELETE RESTRICT,
    CONSTRAINT fk_jadwal_jenis FOREIGN KEY (jenis_ujian_id) REFERENCES jenis_ujian(id) ON DELETE SET NULL,
    CONSTRAINT fk_jadwal_tp FOREIGN KEY (tahun_pelajaran_id) REFERENCES tahun_pelajaran(id) ON DELETE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS alokasi_waktu (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    jadwal_ujian_id BIGINT UNSIGNED NOT NULL,
    tanggal_pelaksanaan DATE NOT NULL,
    jam_ke INT NOT NULL DEFAULT 1,
    keterangan VARCHAR(180) NOT NULL DEFAULT '',
    PRIMARY KEY (id),
    CONSTRAINT fk_alokasi_jadwal FOREIGN KEY (jadwal_ujian_id) REFERENCES jadwal_ujian(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS pengawas_ruang (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    jadwal_ujian_id BIGINT UNSIGNED NOT NULL,
    ruang_ujian_id BIGINT UNSIGNED NOT NULL,
    sesi_waktu_id BIGINT UNSIGNED NULL,
    guru_id BIGINT UNSIGNED NOT NULL,
    keterangan VARCHAR(180) NOT NULL DEFAULT '',
    PRIMARY KEY (id),
    CONSTRAINT fk_pengawas_jadwal FOREIGN KEY (jadwal_ujian_id) REFERENCES jadwal_ujian(id) ON DELETE CASCADE,
    CONSTRAINT fk_pengawas_ruang FOREIGN KEY (ruang_ujian_id) REFERENCES ruang_ujian(id) ON DELETE CASCADE,
    CONSTRAINT fk_pengawas_guru FOREIGN KEY (guru_id) REFERENCES guru(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS token_global (
    id INT NOT NULL DEFAULT 1,
    kode_token VARCHAR(20) NOT NULL DEFAULT 'GARUDA',
    otomatis TINYINT(1) NOT NULL DEFAULT 0,
    interval_menit INT NOT NULL DEFAULT 15,
    diperbarui_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS peserta_ujian (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    jadwal_ujian_id BIGINT UNSIGNED NOT NULL,
    siswa_id BIGINT UNSIGNED NOT NULL,
    status_peserta ENUM('belum_mulai','sedang_mengerjakan','selesai','diblokir') NOT NULL DEFAULT 'belum_mulai',
    waktu_mulai DATETIME NULL,
    waktu_selesai DATETIME NULL,
    sisa_detik INT NOT NULL DEFAULT 5400,
    urutan_soal_json TEXT NULL,
    jumlah_pelanggaran INT NOT NULL DEFAULT 0,
    nilai_otomatis DOUBLE NOT NULL DEFAULT 0,
    nilai_esai DOUBLE NOT NULL DEFAULT 0,
    nilai_akhir DOUBLE NOT NULL DEFAULT 0,
    terakhir_aktif_pada DATETIME NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_pu_jadwal_siswa (jadwal_ujian_id, siswa_id),
    KEY idx_pu_jadwal_status (jadwal_ujian_id, status_peserta),
    KEY idx_pu_siswa (siswa_id),
    CONSTRAINT fk_pu_jadwal FOREIGN KEY (jadwal_ujian_id) REFERENCES jadwal_ujian(id) ON DELETE CASCADE,
    CONSTRAINT fk_pu_siswa FOREIGN KEY (siswa_id) REFERENCES siswa(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS jawaban_peserta (
    peserta_ujian_id BIGINT UNSIGNED NOT NULL,
    soal_id BIGINT UNSIGNED NOT NULL,
    jawaban MEDIUMTEXT NOT NULL,
    ragu_ragu TINYINT(1) NOT NULL DEFAULT 0,
    skor_manual DOUBLE NULL,
    diperbarui_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (peserta_ujian_id, soal_id),
    CONSTRAINT fk_jp_pu FOREIGN KEY (peserta_ujian_id) REFERENCES peserta_ujian(id) ON DELETE CASCADE,
    CONSTRAINT fk_jp_soal FOREIGN KEY (soal_id) REFERENCES soal(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS log_pelanggaran (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    peserta_ujian_id BIGINT UNSIGNED NOT NULL,
    jadwal_ujian_id BIGINT UNSIGNED NOT NULL,
    siswa_id BIGINT UNSIGNED NOT NULL,
    jenis VARCHAR(60) NOT NULL,
    keterangan VARCHAR(255) NOT NULL DEFAULT '',
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_lp_jadwal (jadwal_ujian_id, dibuat_pada),
    CONSTRAINT fk_lp_pu FOREIGN KEY (peserta_ujian_id) REFERENCES peserta_ujian(id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS konfigurasi_sinkronisasi (
    id INT NOT NULL DEFAULT 1,
    base_url VARCHAR(255) NOT NULL DEFAULT 'https://server.smanben.sch.id',
    api_token VARCHAR(255) NOT NULL DEFAULT '',
    sandi_guru_bawaan VARCHAR(120) NOT NULL DEFAULT 'SmanbenGuru2026!',
    sandi_siswa_bawaan VARCHAR(120) NOT NULL DEFAULT 'SmanbenSiswa2026!',
    terakhir_uji_pada DATETIME NULL,
    status_uji VARCHAR(255) NOT NULL DEFAULT '',
    terakhir_sinkron_pada DATETIME NULL,
    diperbarui_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS log_sinkronisasi (
    id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    kategori VARCHAR(40) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'berhasil',
    jumlah_diproses INT NOT NULL DEFAULT 0,
    jumlah_baru INT NOT NULL DEFAULT 0,
    jumlah_diperbarui INT NOT NULL DEFAULT 0,
    ringkasan TEXT NOT NULL,
    pelaku_id BIGINT UNSIGNED NULL,
    dibuat_pada DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_ls_waktu (dibuat_pada)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
