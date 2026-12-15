-- Migrasi Aditif (100% Non-Destruktif) untuk Kurikulum Merdeka, AI Generator + Auto-Grading, & Sync Engine
-- ATURAN: Tidak mengubah, menghapus, atau mereset satu pun dari 71 tabel legacy Garuda CBT.

CREATE TABLE IF NOT EXISTS kurmer_tujuan_pembelajaran (
    id_tp_kurmer INT AUTO_INCREMENT PRIMARY KEY,
    id_mapel     INT NOT NULL,
    level_kelas  VARCHAR(10) NOT NULL,
    fase         VARCHAR(5) NOT NULL DEFAULT 'E',
    id_tahun     INT NOT NULL,
    id_smt       INT NOT NULL,
    kode_tp      VARCHAR(30) NOT NULL,
    deskripsi_tp TEXT NOT NULL,
    kktp_min     DECIMAL(5,2) NOT NULL DEFAULT 75.00,
    aktif        TINYINT(1) NOT NULL DEFAULT 1,
    created_by   INT NULL,
    created_at   DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY uq_tp_mapel_kode (id_mapel, id_tahun, id_smt, kode_tp),
    KEY idx_tp_lookup (id_mapel, level_kelas, id_tahun, id_smt)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS cbt_soal_kurmer_meta (
    id_soal           INT NOT NULL PRIMARY KEY,
    id_tp_kurmer      INT NULL,
    level_kognitif    VARCHAR(10) NOT NULL DEFAULT 'MOTS',
    skor_maksimal     DECIMAL(6,2) NULL,
    scoring_mode      VARCHAR(30) NOT NULL DEFAULT 'default',
    rubrik_penilaian  LONGTEXT NULL,
    penjelasan_kunci  LONGTEXT NULL,
    sumber_soal       VARCHAR(20) NOT NULL DEFAULT 'manual',
    created_at        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    KEY idx_meta_tp (id_tp_kurmer)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS ai_question_drafts (
    id_draft          BIGINT AUTO_INCREMENT PRIMARY KEY,
    batch_uid         CHAR(36) NOT NULL,
    bank_id           INT NOT NULL,
    id_tp_kurmer      INT NULL,
    created_by_user   INT NOT NULL,
    jenis             INT NOT NULL,
    sub_tipe          VARCHAR(30) NULL,
    level_kognitif    VARCHAR(10) NOT NULL DEFAULT 'HOTS',
    stimulus_html     LONGTEXT NULL,
    soal_html         LONGTEXT NOT NULL,
    opsi_a            LONGTEXT NULL,
    opsi_b            LONGTEXT NULL,
    opsi_c            LONGTEXT NULL,
    opsi_d            LONGTEXT NULL,
    opsi_e            LONGTEXT NULL,
    jawaban_json      LONGTEXT NOT NULL,
    rubrik_penilaian  LONGTEXT NULL,
    penjelasan_kunci  LONGTEXT NULL,
    saran_skor_maks   DECIMAL(6,2) NOT NULL DEFAULT 10.00,
    ai_provider       VARCHAR(40) NOT NULL,
    ai_model          VARCHAR(80) NOT NULL,
    status            VARCHAR(20) NOT NULL DEFAULT 'pending_review',
    approved_soal_id  INT NULL,
    reviewed_by_user  INT NULL,
    reviewed_at       DATETIME NULL,
    created_at        DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    KEY idx_draft_bank_status (bank_id, status),
    KEY idx_draft_batch (batch_uid)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS cbt_jawaban_koreksi_detail (
    id_detail             BIGINT AUTO_INCREMENT PRIMARY KEY,
    id_cbt_siswa          INT NOT NULL,
    id_jadwal             INT NOT NULL,
    id_siswa              INT NOT NULL,
    id_soal               INT NOT NULL,
    jenis                 INT NOT NULL,
    id_tp_kurmer          INT NULL,
    skor_maksimal         DECIMAL(6,2) NOT NULL DEFAULT 0.00,
    skor_otomatis         DECIMAL(6,2) NOT NULL DEFAULT 0.00,
    skor_final            DECIMAL(6,2) NOT NULL DEFAULT 0.00,
    is_ai_graded          TINYINT(1) NOT NULL DEFAULT 0,
    ai_score              DECIMAL(6,2) NULL,
    ai_feedback           TEXT NULL,
    ai_confidence         DECIMAL(4,3) NULL,
    ai_model              VARCHAR(80) NULL,
    needs_teacher_review  TINYINT(1) NOT NULL DEFAULT 0,
    is_manual_override    TINYINT(1) NOT NULL DEFAULT 0,
    teacher_feedback      TEXT NULL,
    graded_by_user        INT NULL,
    graded_at             DATETIME NULL,
    updated_at            DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_cs_soal (id_cbt_siswa, id_soal),
    KEY idx_detail_jadwal_tp (id_jadwal, id_tp_kurmer),
    KEY idx_detail_review (id_jadwal, needs_teacher_review, is_manual_override)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS ai_grading_jobs (
    id_job          BIGINT AUTO_INCREMENT PRIMARY KEY,
    id_cbt_siswa    INT NOT NULL,
    id_jadwal       INT NOT NULL,
    id_soal         INT NULL,
    status          VARCHAR(20) NOT NULL DEFAULT 'queued',
    attempts        TINYINT NOT NULL DEFAULT 0,
    max_attempts    TINYINT NOT NULL DEFAULT 3,
    last_error      TEXT NULL,
    created_at      DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    started_at      DATETIME NULL,
    finished_at     DATETIME NULL,
    KEY idx_jobs_status (status, created_at),
    KEY idx_jobs_attempt (id_cbt_siswa)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS sync_external_map (
    id_map        BIGINT AUTO_INCREMENT PRIMARY KEY,
    source_host   VARCHAR(120) NOT NULL,
    entity_type   VARCHAR(40) NOT NULL,
    remote_id     VARCHAR(64) NOT NULL,
    natural_key   VARCHAR(160) NOT NULL,
    local_id      INT NOT NULL,
    content_hash  CHAR(64) NOT NULL,
    last_synced   DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_sync_remote (source_host, entity_type, remote_id),
    KEY idx_sync_natural (source_host, entity_type, natural_key)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS sync_job_logs (
    id_sync       BIGINT AUTO_INCREMENT PRIMARY KEY,
    source_url    VARCHAR(255) NOT NULL,
    sync_mode     VARCHAR(30) NOT NULL,
    is_dry_run    TINYINT(1) NOT NULL DEFAULT 0,
    status        VARCHAR(20) NOT NULL DEFAULT 'running',
    inserted_cnt  INT NOT NULL DEFAULT 0,
    updated_cnt   INT NOT NULL DEFAULT 0,
    skipped_cnt   INT NOT NULL DEFAULT 0,
    conflict_cnt  INT NOT NULL DEFAULT 0,
    media_cnt     INT NOT NULL DEFAULT 0,
    summary_json  LONGTEXT NULL,
    error_msg     TEXT NULL,
    triggered_by  INT NOT NULL,
    created_at    DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    finished_at   DATETIME NULL,
    KEY idx_sync_created (created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
