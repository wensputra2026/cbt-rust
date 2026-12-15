pub mod auth;
pub mod cbt_bank;
pub mod cbt_eval;
pub mod cbt_exam;
pub mod cbt_setup;
pub mod dashboard;
pub mod health;
pub mod kurmer_ai;
pub mod master;
pub mod school_extra;
pub mod settings;
pub mod sync;
pub mod users;

use crate::state::AppState;
use axum::routing::{delete, get, post, put};
use axum::Router;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};

pub fn build_router(state: Arc<AppState>) -> Router {
    let api_v1 = Router::new()
        // Health
        .route("/health", get(health::get_health))
        // Auth (Modul 1)
        .route("/auth/login", post(auth::post_login))
        .route("/auth/logout", post(auth::post_logout))
        .route("/auth/me", get(auth::get_me))
        .route("/auth/change-password", post(auth::post_change_password))
        .route("/auth/public-info", get(auth::get_public_info))
        // Dashboard (Modul 2)
        .route("/dashboard/admin", get(dashboard::get_admin))
        .route("/dashboard/guru", get(dashboard::get_guru))
        .route("/dashboard/siswa", get(dashboard::get_siswa))
        .route("/dashboard/token", get(dashboard::get_token))
        // User Management (Modul 1)
        .route("/users/admin", get(users::get_admins).post(users::post_create_admin))
        .route("/users/admin/{id}/edit", post(users::post_edit_admin))
        .route("/users/admin/{id}/reset-password", post(users::post_reset_admin_login))
        .route("/users/admin/{id}/toggle", post(users::post_toggle_admin))
        .route("/users/guru", get(users::get_gurus))
        .route("/users/guru/bulk-toggle", post(users::post_bulk_toggle_guru))
        .route("/users/guru/{id}/toggle", post(users::post_toggle_guru))
        .route("/users/guru/{id}/reset-password", post(users::post_reset_guru_login))
        .route("/users/guru/{id}/reset-login", post(users::post_reset_guru_attempts))
        .route("/users/siswa", get(users::get_siswas))
        .route("/users/siswa/bulk-toggle", post(users::post_bulk_toggle_siswa))
        .route("/users/siswa/{id}/toggle", post(users::post_toggle_siswa))
        .route("/users/siswa/{id}/reset-password", post(users::post_reset_siswa_login))
        .route("/users/siswa/{id}/reset-login", post(users::post_reset_siswa_attempts))
        // Master Data (Modul 3 — Tahun, Mapel, Jurusan, Ekstra, Kelas, Siswa, Alumni, Guru)
        .route("/master/tahun", get(master::get_datatahun).post(master::post_create_tahun))
        .route("/master/tahun/{id}", put(master::put_update_tahun).delete(master::delete_tahun))
        .route("/master/tahun/{id}/activate", post(master::post_activate_tahun))
        .route("/master/semester/{id}/activate", post(master::post_activate_semester))
        .route("/master/mapel", get(master::get_datamapel).post(master::post_save_mapel))
        .route("/master/mapel/bulk-delete", post(master::post_bulk_delete_mapel))
        .route("/master/mapel/import-docx", post(master::post_import_mapel_docx))
        .route("/master/mapel/import-xlsx", post(master::post_import_mapel_xlsx))
        .route("/master/kelompok-mapel", post(master::post_save_kelompok))
        .route("/master/kelompok-mapel/{id}", delete(master::delete_kelompok))
        .route("/master/jurusan", get(master::get_jurusan).post(master::post_save_jurusan))
        .route("/master/jurusan/bulk-delete", post(master::post_bulk_delete_jurusan))
        .route("/master/jurusan/import-docx", post(master::post_import_jurusan_docx))
        .route("/master/jurusan/import-xlsx", post(master::post_import_jurusan_xlsx))
        .route("/master/ekstra", get(master::get_ekstra).post(master::post_save_ekstra))
        .route("/master/ekstra/{id}", delete(master::delete_ekstra))
        .route("/master/kelas", get(master::get_kelas).post(master::post_save_kelas))
        .route("/master/kelas/by-period", get(master::get_kelas_by_period))
        .route("/master/kelas/bulk-create", post(master::post_bulk_create_kelas))
        .route("/master/kelas/copy-smt1", post(master::post_copy_smt1))
        .route("/master/kelas/kenaikan", post(master::post_kenaikan_kelas))
        .route("/master/kelas/{id}", get(master::get_kelas_detail).delete(master::delete_kelas))
        .route("/master/siswa", get(master::get_siswa_list).post(master::post_save_siswa))
        .route("/master/siswa/bulk-delete", post(master::post_bulk_delete_siswa))
        .route("/master/siswa/import-xlsx", post(master::post_import_siswa_xlsx))
        .route("/master/siswa/export-xlsx", get(master::get_siswa_export_xlsx))
        .route("/master/siswa/{id}", get(master::get_siswa_detail))
        .route("/master/siswa/{id}/upload-foto", post(master::post_upload_siswa_foto))
        .route("/master/siswa/{id}/foto", delete(master::delete_siswa_foto))
        .route("/master/alumni", get(master::get_alumni_list))
        .route("/master/alumni/create", post(master::post_create_alumni))
        .route("/master/alumni/generate", post(master::post_generate_alumni))
        .route("/master/alumni/update", post(master::post_update_alumni))
        .route("/master/alumni/{id}/batalkan", post(master::post_batalkan_alumni))
        .route(
            "/master/alumni/{id}/delete",
            post(master::post_delete_alumni),
        )
        .route("/master/alumni/{id}", delete(master::post_delete_alumni))
        .route("/master/guru", get(master::get_guru_payload).post(master::post_save_guru))
        .route("/master/guru/import-docx", post(master::post_import_guru_docx))
        .route("/master/guru/import-xlsx", post(master::post_import_guru_xlsx))
        .route("/master/guru/jabatan", post(master::post_save_jabatan_guru))
        .route("/master/guru/level", post(master::post_save_jabatan_level))
        .route("/master/guru/level/{id}", delete(master::delete_jabatan_level))
        .route("/master/guru/{id}", delete(master::delete_guru))
        .route("/master/guru/{id}/upload-foto", post(master::post_upload_guru_foto))
        .route("/master/guru/{id}/foto", delete(master::delete_guru_foto))
        .route("/master/guru/{id}/jabatan", get(master::get_guru_jabatan_detail))
        .route(
            "/master/guru/{id}/copy-jabatan-before",
            post(master::post_copy_jabatan_before),
        )
        // Modul 4 — Pengaturan Sekolah, Pengumuman & Running Text, Log Aktivitas
        .route(
            "/settings/sekolah",
            get(settings::get_school_profile).post(settings::post_save_school_profile),
        )
        .route("/settings/sekolah/upload-image", post(settings::post_upload_school_image))
        .route("/settings/pengumuman", get(settings::get_pengumuman).post(settings::post_create_post))
        .route("/settings/pengumuman/{id}", delete(settings::delete_post))
        .route("/settings/pengumuman/comment", post(settings::post_create_comment))
        .route("/settings/pengumuman/reply", post(settings::post_create_reply))
        .route("/settings/running-text", post(settings::post_save_running_text))
        .route("/settings/running-text/{id}", delete(settings::delete_running_text))
        .route("/settings/logs", get(settings::get_logs))
        // Modul 5 — Setup CBT (Jenis, Sesi, Ruang, Nomor Peserta, Sesi Siswa, Alokasi, Pengawas, Token CSPRNG)
        .route("/cbt/jenis", get(cbt_setup::get_jenis).post(cbt_setup::post_save_jenis))
        .route("/cbt/jenis/bulk-delete", post(cbt_setup::post_delete_jenis))
        .route("/cbt/sesi", get(cbt_setup::get_sesi).post(cbt_setup::post_save_sesi))
        .route("/cbt/sesi/bulk-delete", post(cbt_setup::post_delete_sesi))
        .route("/cbt/ruang", get(cbt_setup::get_ruang).post(cbt_setup::post_save_ruang))
        .route("/cbt/ruang/bulk-delete", post(cbt_setup::post_delete_ruang))
        .route(
            "/cbt/nomor-peserta",
            get(cbt_setup::get_nomor_peserta).post(cbt_setup::post_save_nomor_peserta),
        )
        .route("/cbt/nomor-peserta/generate", post(cbt_setup::post_generate_nomor_peserta))
        .route("/cbt/nomor-peserta/reset", post(cbt_setup::post_reset_nomor_peserta))
        .route(
            "/cbt/sesi-siswa",
            get(cbt_setup::get_sesi_siswa).post(cbt_setup::post_save_sesi_siswa),
        )
        .route("/cbt/alokasi", get(cbt_setup::get_alokasi).post(cbt_setup::post_save_alokasi))
        .route(
            "/cbt/pengawas",
            get(cbt_setup::get_pengawas).post(cbt_setup::post_save_pengawas),
        )
        .route(
            "/cbt/token",
            get(cbt_setup::get_token_manage).post(cbt_setup::post_save_token),
        )
        // Modul 6-7 — Bank Soal, Jadwal Ujian, Aktivasi Peserta
        .route("/cbt/bank", get(cbt_bank::get_bank_list).post(cbt_bank::post_save_bank))
        .route("/cbt/bank/bulk-delete", post(cbt_bank::post_delete_banks))
        .route("/cbt/bank/{id}", get(cbt_bank::get_bank_detail))
        .route("/cbt/bank/{id}/save-selected", post(cbt_bank::post_save_selected_soals))
        .route("/cbt/bank/{id}/reorder-soals", post(cbt_bank::post_reorder_soals))
        .route("/cbt/bank/{id}/copy", post(cbt_bank::post_copy_bank))
        .route("/cbt/bank/{id}/tambah-soal", post(cbt_bank::post_tambah_soal))
        .route("/cbt/bank/{id}/export-docx", get(cbt_bank::get_bank_export_docx))
        .route(
            "/cbt/bank/{id}/import-docx/preview",
            post(cbt_bank::post_import_docx_preview),
        )
        .route(
            "/cbt/bank/{id}/import-docx/commit",
            post(cbt_bank::post_import_docx_commit),
        )
        .route("/cbt/soal", post(cbt_bank::post_save_soal))
        .route("/cbt/soal/upload-media", post(cbt_bank::post_upload_soal_media))
        .route("/cbt/soal/{id}", delete(cbt_bank::delete_soal))
        .route("/cbt/jadwal", get(cbt_bank::get_jadwal_list).post(cbt_bank::post_save_jadwal))
        .route("/cbt/jadwal/{id}/toggle", post(cbt_bank::post_toggle_jadwal))
        .route("/cbt/jadwal/bulk-delete", post(cbt_bank::post_delete_jadwals))
        .route("/cbt/activate", get(cbt_bank::get_aktivasi).post(cbt_bank::post_bulk_activate))
        // Modul 8 — Hardened Student CBT Exam Engine
        .route("/exam/confirm/{id_jadwal}", get(cbt_exam::get_exam_confirm))
        .route("/exam/start", post(cbt_exam::post_start_exam))
        .route("/exam/question/{id_jadwal}", get(cbt_exam::get_exam_question))
        .route("/exam/save-jawaban", post(cbt_exam::post_save_jawaban))
        .route("/exam/pelanggaran", post(cbt_exam::post_log_pelanggaran))
        .route("/exam/finish", post(cbt_exam::post_finish_exam))
        .route("/exam/nilai", get(cbt_exam::get_student_nilai))
        // Modul 9-12 — Status Peserta, Anti-Cheat, Hasil Ujian & Koreksi, Analisis, Rekap, Cetak
        .route("/cbt/status", get(cbt_eval::get_status))
        .route("/cbt/status/action", post(cbt_eval::post_status_action))
        .route("/cbt/anticheat", get(cbt_eval::get_anticheat_monitoring))
        .route("/cbt/anticheat/toggle", post(cbt_eval::post_toggle_anticheat))
        .route("/cbt/nilai", get(cbt_eval::get_nilai))
        .route("/cbt/nilai/export", get(cbt_eval::get_nilai_export_csv))
        .route("/cbt/nilai/export-xlsx", get(cbt_eval::get_nilai_export_xlsx))
        .route("/cbt/nilai/koreksi/{id}", get(cbt_eval::get_koreksi_detail))
        .route("/cbt/nilai/koreksi", post(cbt_eval::post_save_koreksi))
        .route("/cbt/analisis", get(cbt_eval::get_analisis))
        .route("/cbt/analisis/export-xlsx", get(cbt_eval::get_analisis_export_xlsx))
        .route("/cbt/rekap", get(cbt_eval::get_rekap))
        .route("/cbt/rekap/export-xlsx", get(cbt_eval::get_rekap_export_all_xlsx))
        .route("/cbt/rekap/{id}/export-xlsx", get(cbt_eval::get_rekap_export_single_xlsx))
        .route("/cbt/rekap/{id}/run", post(cbt_eval::post_run_rekap))
        .route(
            "/cbt/rekap/{id}",
            get(cbt_eval::get_rekap_siswa).delete(cbt_eval::delete_rekap),
        )
        .route("/cbt/cetak", get(cbt_eval::get_cetak))
        .route("/cbt/cetak/kop-kartu", post(cbt_eval::post_save_kop_kartu))
        .route("/cbt/cetak/kop-absensi", post(cbt_eval::post_save_kop_absensi))
        .route("/cbt/cetak/kop-berita", post(cbt_eval::post_save_kop_berita))
        // Modul 13-14 — Profil Guru/Siswa, Wali Kelas, E-Learning, Rapor, Buku Induk, Database Manager
        .route(
            "/profile/guru",
            get(school_extra::get_guru_profile).post(school_extra::post_guru_profile),
        )
        .route("/profile/guru/upload-foto", post(school_extra::post_guru_self_foto))
        .route("/profile/siswa", get(school_extra::get_siswa_profile))
        .route("/wali", get(school_extra::get_wali))
        .route("/wali/struktur", post(school_extra::post_wali_struktur))
        .route("/wali/catatan", post(school_extra::post_wali_catatan))
        .route("/wali/catatan/{id}", delete(school_extra::delete_wali_catatan))
        .route(
            "/elearning/jadwal",
            get(school_extra::get_elearning_jadwal).post(school_extra::post_elearning_jadwal),
        )
        .route("/elearning/jadwal/{id}", delete(school_extra::delete_elearning_jadwal))
        .route(
            "/elearning/materi",
            get(school_extra::get_materi_tugas).post(school_extra::post_materi_tugas),
        )
        .route("/elearning/materi/{id}", delete(school_extra::delete_materi_tugas))
        .route(
            "/elearning/perpustakaan",
            get(school_extra::get_libraries).post(school_extra::post_library),
        )
        .route("/elearning/perpustakaan/{id}", delete(school_extra::delete_library))
        .route(
            "/elearning/logs",
            get(school_extra::get_elearning_logs).post(school_extra::post_elearning_nilai),
        )
        .route("/elearning/rekap", get(school_extra::get_elearning_rekap))
        .route("/rapor", get(school_extra::get_rapor))
        .route("/rapor/setting", post(school_extra::post_rapor_setting))
        .route("/rapor/kkm", post(school_extra::post_rapor_kkm))
        .route("/rapor/nilai", post(school_extra::post_rapor_nilai))
        .route("/rapor/export-xlsx", get(school_extra::get_rapor_export_xlsx))
        .route("/bukuinduk", get(school_extra::get_buku_induk))
        .route("/db/manager", get(school_extra::get_db_manager))
        .route("/db/inventory-csv", get(school_extra::get_db_inventory_csv))
        .route("/db/backup-sql", get(school_extra::get_db_backup_sql))
        .route("/db/convert-base64", post(school_extra::post_db_convert_base64))
        .route("/db/clear-logs", post(school_extra::post_db_clear_logs))
        // Kurikulum Merdeka (TP, Rekap TP e-Rapor), AI Bank Soal Draft->Approve & AI Essay Auto-Grading
        .route(
            "/kurmer/tp",
            get(kurmer_ai::get_tp_kurmer).post(kurmer_ai::post_save_tp_kurmer),
        )
        .route("/kurmer/tp/batch", post(kurmer_ai::post_batch_save_tp_kurmer))
        .route("/kurmer/tp/ai-generate", post(kurmer_ai::post_generate_ai_tp))
        .route("/kurmer/tp/{id}", delete(kurmer_ai::delete_tp_kurmer))
        .route("/cbt/rekap-tp", get(kurmer_ai::get_rekap_tp))
        .route(
            "/cbt/rekap-tp/export-xlsx",
            get(kurmer_ai::get_rekap_tp_export_xlsx),
        )
        .route("/ai/status", get(kurmer_ai::get_ai_status))
        .route(
            "/ai/bank/{id_bank}/drafts",
            get(kurmer_ai::get_bank_ai_drafts),
        )
        .route(
            "/ai/bank/{id_bank}/generate",
            post(kurmer_ai::post_generate_ai_drafts),
        )
        .route(
            "/ai/bank/{id_bank}/assist-one",
            post(kurmer_ai::post_assist_one_soal),
        )
        .route(
            "/ai/bank/{id_bank}/drafts/approve-all",
            post(kurmer_ai::post_approve_all_drafts),
        )
        .route(
            "/ai/drafts/{id_draft}",
            put(kurmer_ai::put_update_ai_draft).delete(kurmer_ai::delete_ai_draft),
        )
        .route(
            "/ai/drafts/{id_draft}/approve",
            post(kurmer_ai::post_approve_single_draft),
        )
        .route(
            "/cbt/nilai/koreksi/item-override",
            post(kurmer_ai::post_save_item_override),
        )
        .route(
            "/cbt/nilai/koreksi/{id_cbt_siswa}/ai-regrade",
            post(kurmer_ai::post_trigger_ai_regrade),
        )
        // Idempotent Sync Engine (server.smanben.sch.id)
        .route("/sync/export", get(sync::get_sync_export))
        .route("/sync/status", get(sync::get_sync_status))
        .route("/sync/preview", post(sync::post_sync_preview))
        .route("/sync/pull", post(sync::post_sync_pull));

    let uploads_service = ServeDir::new(&state.config.rust_uploads_dir)
        .fallback(ServeDir::new(&state.config.legacy_uploads_dir));
    let index_file = format!("{}/index.html", state.config.static_dist_dir);
    let spa_service = ServeDir::new(&state.config.static_dist_dir)
        .fallback(ServeFile::new(index_file));

    Router::new()
        .route("/health", get(health::get_health))
        .route("/favicon.ico", get(health::get_favicon))
        .nest("/api/v1", api_v1)
        .nest_service("/uploads", uploads_service)
        .fallback_service(spa_service)
        .with_state(state)
}
