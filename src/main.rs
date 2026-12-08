mod auth;
mod config;
mod db;
mod docx_chem;
mod excel;
mod handlers_cbt_setup;
mod handlers_cbt_setup_ext;
mod handlers_exam_ops;
mod handlers_home;
mod handlers_master;
mod handlers_master_ext;
mod handlers_sync;
mod security;
mod state;
mod templates;

use crate::config::AppConfig;
use crate::state::{spawn_autosave_worker, AppState};
use axum::http::{header, HeaderValue};
use axum::routing::{get, post};
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cbt_garuda_rust=info".into()),
        )
        .init();

    let cfg = AppConfig::from_env();
    let pool = db::init_db(&cfg)
        .await
        .expect("gagal terhubung atau menerapkan skema MySQL cbt_garuda_rust");

    let tmpl = templates::build_templates();
    let autosave_tx = spawn_autosave_worker(pool.clone());
    let state = AppState::new(cfg.clone(), pool, tmpl, autosave_tx);

    let app = Router::new()
        .merge(router_home())
        .merge(router_master())
        .merge(router_cbt_setup())
        .merge(router_exam_ops())
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(25 * 1024 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .with_state(state);

    let addr = cfg.bind_addr();
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("gagal bind alamat peladen");
    tracing::info!("CBT Garuda aktif di http://{addr}");
    axum::serve(listener, app)
        .await
        .expect("peladen berhenti tak terduga");
}

fn router_home() -> Router<std::sync::Arc<AppState>> {
    Router::new()
        .route("/static/{*path}", get(templates::serve_static))
        .nest_service("/uploads", ServeDir::new("uploads"))
        .route("/favicon.ico", get(handlers_home::get_favicon))
        .route("/", get(handlers_home::get_root))
        .route("/masuk", get(auth::get_login).post(auth::post_login))
        .route("/keluar", post(auth::post_logout))
        .route("/profil", get(auth::get_profil).post(auth::post_profil))
        .route("/profil/sesi/{id}/cabut", post(auth::post_cabut_sesi))
        .route("/dashboard", get(handlers_home::get_dashboard))
        .route("/pengumuman", get(handlers_home::get_pengumuman).post(handlers_home::post_pengumuman))
        .route("/pengumuman/{id}/hapus", post(handlers_home::post_hapus_pengumuman))
        .route("/datalogs", get(handlers_home::get_logs))
        .route("/sekolah", get(handlers_home::get_sekolah).post(handlers_home::post_sekolah))
        .route("/useradmin", get(handlers_home::get_user_admin))
        .route("/useradmin/tambah", post(handlers_home::post_tambah_admin))
        .route("/userguru", get(handlers_home::get_user_guru))
        .route("/usersiswa", get(handlers_home::get_user_siswa))
        .route("/pengguna/{id}/reset-sandi", post(handlers_home::post_reset_sandi_user))
        .route("/pengguna/{id}/status", post(handlers_home::post_status_user))
        .route("/dbmanager", get(handlers_home::get_db_manager))
        .route("/dbmanager/backup-sql", get(handlers_home::get_db_backup_sql))
        .route("/dbmanager/bersihkan-cache", post(handlers_home::post_bersihkan_cache))
        .route("/dbclear", get(handlers_home::get_db_clear).post(handlers_home::post_db_clear))
        .route("/dbconvert", get(handlers_home::get_db_convert))
}

fn router_master() -> Router<std::sync::Arc<AppState>> {
    Router::new()
        .route("/datatahun", get(handlers_master::get_datatahun))
        .route("/datatahun/tambah", post(handlers_master::post_tambah_tahun))
        .route("/datatahun/ganti-semester", post(handlers_master::post_ganti_semester))
        .route("/datatahun/{id}/aktifkan", post(handlers_master::post_aktifkan_tahun))
        .route("/datatahun/{id}/edit", post(handlers_master_ext::post_edit_tahun))
        .route("/datatahun/{id}/hapus", post(handlers_master::post_hapus_tahun))
        .route("/datamapel", get(handlers_master::get_datamapel))
        .route("/datamapel/tambah", post(handlers_master::post_tambah_mapel))
        .route("/datamapel/{id}/edit", post(handlers_master_ext::post_edit_mapel))
        .route("/datamapel/{id}/aktifkan", post(handlers_master_ext::post_aktifkan_mapel))
        .route("/datamapel/{id}/hapus", post(handlers_master::post_hapus_mapel))
        .route("/datamapel/aksi-massal", post(handlers_master_ext::post_aksi_massal_mapel))
        .route("/datamapel/ekspor", get(handlers_master::get_ekspor_mapel))
        .route("/datajurusan", get(handlers_master::get_datajurusan))
        .route("/datajurusan/tambah", post(handlers_master::post_tambah_jurusan))
        .route("/datajurusan/{id}/edit", post(handlers_master_ext::post_edit_jurusan))
        .route("/datajurusan/{id}/hapus", post(handlers_master::post_hapus_jurusan))
        .route("/datajurusan/hapus-massal", post(handlers_master_ext::post_hapus_massal_jurusan))
        .route("/datakelas", get(handlers_master::get_datakelas))
        .route("/datakelas/add", get(handlers_master::get_form_kelas_baru).post(handlers_master::post_form_kelas_baru))
        .route("/datakelas/tambah", post(handlers_master::post_tambah_kelas))
        .route("/datakelas/tambah-massal", post(handlers_master::post_kelas_massal))
        .route("/datakelas/kenaikan", get(handlers_master::get_kenaikan_kelas).post(handlers_master::post_kenaikan_kelas))
        .route("/datakelas/manage", get(handlers_master::get_kenaikan_kelas))
        .route("/datakelas/{id}/detail", get(handlers_master::get_detail_kelas))
        .route("/datakelas/detail/{id}", get(handlers_master::get_detail_kelas))
        .route("/datakelas/{id}/struktur", post(handlers_master::post_simpan_struktur_kelas))
        .route("/datakelas/{id}/edit", get(handlers_master::get_edit_kelas).post(handlers_master::post_edit_kelas))
        .route("/datakelas/edit/{id}", get(handlers_master::get_edit_kelas).post(handlers_master::post_edit_kelas))
        .route("/datakelas/{id}/hapus", post(handlers_master::post_hapus_kelas))
        .route("/datasiswa", get(handlers_master::get_datasiswa))
        .route("/datasiswa/tambah", post(handlers_master::post_tambah_siswa))
        .route("/datasiswa/{id}/edit", get(handlers_master_ext::get_edit_siswa).post(handlers_master_ext::post_edit_siswa))
        .route("/datasiswa/edit/{id}", get(handlers_master_ext::get_edit_siswa).post(handlers_master_ext::post_edit_siswa))
        .route("/datasiswa/aksi-massal", post(handlers_master_ext::post_aksi_massal_siswa))
        .route("/datasiswa/ekspor", get(handlers_master::get_ekspor_siswa))
        .route("/dataguru", get(handlers_master::get_dataguru))
        .route("/dataguru/tambah", post(handlers_master::post_tambah_guru))
        .route("/dataguru/{id}/edit", get(handlers_master_ext::get_edit_guru).post(handlers_master_ext::post_edit_guru))
        .route("/dataguru/edit/{id}", get(handlers_master_ext::get_edit_guru).post(handlers_master_ext::post_edit_guru))
        .route("/dataguru/{id}/jabatan", get(handlers_master_ext::get_jabatan_guru).post(handlers_master_ext::post_jabatan_guru))
        .route("/dataguru/editJabatan/{id}", get(handlers_master_ext::get_jabatan_guru).post(handlers_master_ext::post_jabatan_guru))
        .route("/dataguru/{id}/taut-mapel", post(handlers_master::post_taut_mapel_guru))
        .route("/dataguru/{id}/hapus", post(handlers_master_ext::post_hapus_guru))
        .route("/dataguru/ekspor", get(handlers_master::get_ekspor_guru))
        .route("/dataekstra", get(handlers_master::get_dataekstra))
        .route("/dataekstra/tambah", post(handlers_master::post_tambah_ekstra))
        .route("/dataekstra/{id}/edit", post(handlers_master_ext::post_edit_ekstra))
        .route("/dataekstra/{id}/hapus", post(handlers_master_ext::post_hapus_ekstra))
        .route("/dataekstra/{id}/detail", get(handlers_master_ext::get_detail_ekstra))
        .route("/dataekstra/detail/{id}", get(handlers_master_ext::get_detail_ekstra))
        .route("/dataekstra/{id}/anggota", post(handlers_master_ext::post_anggota_ekstra))
        .route("/dataalumni", get(handlers_master::get_dataalumni))
        .route("/dataalumni/tambah", post(handlers_master_ext::post_tambah_alumni))
        .route("/dataalumni/{id}/edit", post(handlers_master_ext::post_edit_alumni))
        .route("/dataalumni/{id}/batalkan", post(handlers_master_ext::post_batalkan_alumni))
        .route("/dataalumni/{id}/hapus", post(handlers_master_ext::post_hapus_alumni))
        .route("/dataalumni/luluskan", post(handlers_master::post_luluskan_kelas))
        .route("/dataalumni/ekspor", get(handlers_master_ext::get_ekspor_alumni))
        .route("/sinkronisasi", get(handlers_sync::get_sinkronisasi))
        .route("/sinkronisasi/konfigurasi", post(handlers_sync::post_simpan_sync))
        .route("/sinkronisasi/uji", post(handlers_sync::post_uji_koneksi))
        .route("/sinkronisasi/tarik", post(handlers_sync::post_tarik_data))
        .route("/sinkronisasi/arsipkan-demo", post(handlers_sync::post_arsipkan_demo))
}

fn router_cbt_setup() -> Router<std::sync::Arc<AppState>> {
    Router::new()
        .route("/cbtjenis", get(handlers_cbt_setup::get_cbtjenis).post(handlers_cbt_setup::post_cbtjenis))
        .route("/cbtjenis/{id}/edit", post(handlers_cbt_setup_ext::post_edit_cbtjenis))
        .route("/cbtjenis/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_cbtjenis))
        .route("/cbtjenis/hapus-massal", post(handlers_cbt_setup_ext::post_hapus_massal_cbtjenis))
        .route("/cbtsesi", get(handlers_cbt_setup::get_cbtsesi).post(handlers_cbt_setup::post_cbtsesi))
        .route("/cbtsesi/{id}/edit", post(handlers_cbt_setup_ext::post_edit_cbtsesi))
        .route("/cbtsesi/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_cbtsesi))
        .route("/cbtsesi/hapus-massal", post(handlers_cbt_setup_ext::post_hapus_massal_cbtsesi))
        .route("/cbtruang", get(handlers_cbt_setup::get_cbtruang).post(handlers_cbt_setup::post_cbtruang))
        .route("/cbtruang/{id}/edit", post(handlers_cbt_setup_ext::post_edit_cbtruang))
        .route("/cbtruang/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_cbtruang))
        .route("/cbtruang/hapus-massal", post(handlers_cbt_setup_ext::post_hapus_massal_cbtruang))
        .route("/cbtnomorpeserta", get(handlers_cbt_setup::get_cbtnomorpeserta))
        .route("/cbtnomorpeserta/generate", post(handlers_cbt_setup::post_generate_nopes))
        .route("/cbtnomorpeserta/reset", post(handlers_cbt_setup_ext::post_reset_nopes))
        .route("/cbtnomorpeserta/{id}/edit", post(handlers_cbt_setup_ext::post_edit_nopes_siswa))
        .route("/cbtnomorpeserta/ekspor", get(handlers_cbt_setup_ext::get_ekspor_nopes))
        .route("/cbtsesisiswa", get(handlers_cbt_setup::get_cbtsesisiswa).post(handlers_cbt_setup::post_cbtsesisiswa))
        .route("/cbtsesisiswa/simpan-per-siswa", post(handlers_cbt_setup_ext::post_simpan_sesi_per_siswa))
        .route("/cbtsesisiswa/reset", post(handlers_cbt_setup_ext::post_reset_sesisiswa))
        .route("/cbtalokasi", get(handlers_cbt_setup::get_cbtalokasi).post(handlers_cbt_setup::post_cbtalokasi))
        .route("/cbtalokasi/{id}/edit", post(handlers_cbt_setup_ext::post_edit_cbtalokasi))
        .route("/cbtalokasi/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_cbtalokasi))
        .route("/cbtpengawas", get(handlers_cbt_setup::get_cbtpengawas).post(handlers_cbt_setup::post_cbtpengawas))
        .route("/cbtpengawas/otomatis", post(handlers_cbt_setup_ext::post_pengawas_otomatis))
        .route("/cbtpengawas/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_cbtpengawas))
        .route("/cbttoken", get(handlers_cbt_setup::get_cbttoken))
        .route("/cbttoken/generate", post(handlers_cbt_setup::post_generate_token))
        .route("/cbttoken/simpan", post(handlers_cbt_setup_ext::post_simpan_token_config))
        .route("/cbttoken/api/auto", post(handlers_cbt_setup_ext::post_token_auto_api))
        .route("/cbtbanksoal", get(handlers_cbt_setup::get_cbtbanksoal))
        .route("/cbtbanksoal/tambah", post(handlers_cbt_setup::post_tambah_bank))
        .route("/cbtbanksoal/{id}/edit", post(handlers_cbt_setup_ext::post_edit_bank))
        .route("/cbtbanksoal/{id}/salin", post(handlers_cbt_setup_ext::post_salin_bank))
        .route("/cbtbanksoal/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_bank))
        .route("/cbtbanksoal/hapus-massal", post(handlers_cbt_setup_ext::post_hapus_massal_bank))
        .route("/cbtbanksoal/template-word", get(handlers_cbt_setup::get_template_word_kimia))
        .route("/cbtbanksoal/{id}", get(handlers_cbt_setup::get_detail_bank))
        .route("/cbtbanksoal/{id}/soal", post(handlers_cbt_setup::post_tambah_soal))
        .route("/cbtbanksoal/{id}/soal/{soal_id}/hapus", post(handlers_cbt_setup::post_hapus_soal))
        .route("/cbtbanksoal/{id}/impor-word", post(handlers_cbt_setup::post_impor_word))
        .route("/cbtbanksoal/{id}/ekspor", get(handlers_cbt_setup::get_ekspor_bank_excel))
        .route("/cbtjadwal", get(handlers_cbt_setup::get_cbtjadwal).post(handlers_cbt_setup::post_tambah_jadwal))
        .route("/cbtjadwal/{id}/edit", post(handlers_cbt_setup_ext::post_edit_jadwal))
        .route("/cbtjadwal/{id}/status", post(handlers_cbt_setup_ext::post_status_jadwal))
        .route("/cbtjadwal/{id}/hapus", post(handlers_cbt_setup_ext::post_hapus_jadwal))
        .route("/cbtjadwal/hapus-massal", post(handlers_cbt_setup_ext::post_hapus_massal_jadwal))
}

fn router_exam_ops() -> Router<std::sync::Arc<AppState>> {
    Router::new()
        .route("/cbtsiswa/mulai/{id}", post(handlers_exam_ops::post_mulai_ujian))
        .route("/cbtsiswa/ujian/{id}", get(handlers_exam_ops::get_ruang_ujian))
        .route("/cbtsiswa/api/simpan", post(handlers_exam_ops::post_api_simpan_jawaban))
        .route("/cbtsiswa/api/pelanggaran", post(handlers_exam_ops::post_api_pelanggaran))
        .route("/cbtsiswa/selesai/{id}", post(handlers_exam_ops::post_selesai_ujian))
        .route("/cbtsiswa/nilai", get(handlers_exam_ops::get_nilai_siswa))
        .route("/cbtstatus", get(handlers_exam_ops::get_cbtstatus))
        .route("/cbtstatus/aksi-massal", post(handlers_exam_ops::post_aksi_massal_status))
        .route("/cbtstatus/monitoring", get(handlers_exam_ops::get_monitoring_anticheat))
        .route("/cbtstatus/monitoring/{pu_id}/reset", post(handlers_exam_ops::post_reset_monitoring))
        .route("/cbtstatus/{pu_id}/{aksi}", post(handlers_exam_ops::post_aksi_peserta))
        .route("/cbtactivate", get(handlers_exam_ops::get_cbtactivate).post(handlers_exam_ops::post_cbtactivate))
        .route("/cbtactivate/{pu_id}/hapus", post(handlers_exam_ops::post_hapus_peserta_aktif))
        .route("/cbtnilai", get(handlers_exam_ops::get_cbtnilai))
        .route("/cbtnilai/ekspor", get(handlers_exam_ops::get_ekspor_nilai))
        .route("/cbtnilai/{pu_id}/esai", post(handlers_exam_ops::post_simpan_nilai_esai))
        .route("/cbtnilai/{pu_id}/detail", get(handlers_exam_ops::get_detail_nilai))
        .route("/cbtnilai/{pu_id}/koreksi-soal", post(handlers_exam_ops::post_koreksi_soal))
        .route("/cbtanalisis", get(handlers_exam_ops::get_cbtanalisis))
        .route("/cbtanalisis/ekspor", get(handlers_exam_ops::get_ekspor_analisis))
        .route("/cbtrekap", get(handlers_exam_ops::get_cbtrekap))
        .route("/cbtrekap/ekspor", get(handlers_exam_ops::get_ekspor_rekap))
        .route("/cbtcetak", get(handlers_exam_ops::get_cbtcetak))
        .route("/cbtcetak/kop", post(handlers_exam_ops::post_simpan_kop))
        .route("/walisiswa", get(handlers_exam_ops::get_walisiswa))
        .route("/walistruktur", get(handlers_exam_ops::get_walistruktur))
        .route("/walicatatan", get(handlers_exam_ops::get_walicatatan))
}
