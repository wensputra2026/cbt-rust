use crate::cbt::JadwalItem;
use crate::master::{KelasItem, MapelItem};
use serde::{Deserialize, Serialize};
use validator::Validate;

// === 1. TUJUAN PEMBELAJARAN (TP) KURIKULUM MERDEKA & META SOAL ===

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TujuanPembelajaranItem {
    pub id_tp_kurmer: i32,
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub level_kelas: String,
    pub fase: String,
    pub id_tahun: i32,
    pub id_smt: i32,
    pub kode_tp: String,
    pub deskripsi_tp: String,
    pub kktp_min: f64,
    pub aktif: bool,
    pub jumlah_soal: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveTpKurmerRequest {
    pub id_tp_kurmer: Option<i32>,
    pub id_mapel: i32,
    #[validate(length(min = 1, max = 10, message = "Tingkat kelas wajib diisi"))]
    pub level_kelas: String,
    #[validate(length(min = 1, max = 5, message = "Fase wajib diisi (mis. E atau F)"))]
    pub fase: String,
    #[validate(length(min = 2, max = 30, message = "Kode TP wajib diisi (mis. BIO.E.1)"))]
    pub kode_tp: String,
    #[validate(length(min = 5, max = 2000, message = "Deskripsi TP minimal 5 karakter"))]
    pub deskripsi_tp: String,
    pub kktp_min: Option<f64>,
    pub aktif: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpKurmerPayload {
    pub tp_list: Vec<TujuanPembelajaranItem>,
    pub mapel_list: Vec<MapelItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct GenerateAiTpRequest {
    pub id_mapel: i32,
    #[validate(length(min = 1, max = 10, message = "Tingkat kelas wajib dipilih"))]
    pub level_kelas: String,
    #[validate(length(min = 1, max = 5, message = "Fase wajib dipilih (mis. E atau F)"))]
    pub fase: String,
    #[serde(default)]
    pub topik_atau_cp: String,
    pub jumlah_tp: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiTpDraftItem {
    pub kode_tp: String,
    pub deskripsi_tp: String,
    pub kktp_min: f64,
    #[serde(default)]
    pub alasan_singkat: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSaveTpRequest {
    pub items: Vec<SaveTpKurmerRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSaveTpResult {
    pub saved_count: usize,
    pub skipped_duplicates: Vec<String>,
    pub created_ids: Vec<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SoalKurmerMetaDto {
    pub id_soal: i32,
    pub id_tp_kurmer: Option<i32>,
    pub kode_tp: Option<String>,
    pub deskripsi_tp: Option<String>,
    pub level_kognitif: String,
    pub skor_maksimal: Option<f64>,
    pub scoring_mode: String,
    pub rubrik_penilaian: Option<String>,
    pub penjelasan_kunci: Option<String>,
    pub sumber_soal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSoalKurmerMetaRequest {
    pub id_soal: i32,
    pub id_tp_kurmer: Option<i32>,
    pub level_kognitif: Option<String>,
    pub skor_maksimal: Option<f64>,
    pub scoring_mode: Option<String>,
    pub rubrik_penilaian: Option<String>,
    pub penjelasan_kunci: Option<String>,
}

// === 2. REKAP CAPAIAN PER TP KURIKULUM MERDEKA (e-RAPOR) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TpColumnSummary {
    pub id_tp_kurmer: i32,
    pub kode_tp: String,
    pub deskripsi_tp: String,
    pub kktp_min: f64,
    pub jumlah_soal: usize,
    pub rata_rata_kelas: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaTpScore {
    pub id_tp_kurmer: i32,
    pub kode_tp: String,
    pub skor_diperoleh: f64,
    pub skor_maksimal: f64,
    pub persentase: f64,
    pub tuntas: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaRekapTpRow {
    pub id_cbt_siswa: i32,
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: String,
    pub skor_total: f64,
    pub dikoreksi: bool,
    pub ai_pending_count: i64,
    pub needs_review_count: i64,
    pub tp_scores: Vec<SiswaTpScore>,
    pub deskripsi_erapor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RekapTpPayload {
    pub jadwal_list: Vec<JadwalItem>,
    pub kelas_list: Vec<KelasItem>,
    pub tp_columns: Vec<TpColumnSummary>,
    pub rows: Vec<SiswaRekapTpRow>,
    pub unmapped_soal_count: usize,
}

// === 3. AI GENERATOR BANK SOAL (DRAFT -> REVIEW GURU -> APPROVE) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderStatus {
    pub provider: String,
    pub model_generator: String,
    pub model_grader: String,
    pub configured: bool,
    pub confidence_threshold: f64,
    pub queued_jobs: i64,
    pub running_jobs: i64,
    pub failed_jobs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct GenerateAiQuestionsRequest {
    pub id_tp_kurmer: Option<i32>,
    #[validate(length(min = 10, max = 12000, message = "Materi/stimulus minimal 10 karakter"))]
    pub materi_stimulus: String,
    pub level_kognitif: String,
    pub jml_pg: u8,
    pub jml_kompleks: u8,
    pub jml_jodohkan: u8,
    pub jml_benar_salah: u8,
    pub jml_isian: u8,
    pub jml_esai: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiQuestionDraftItem {
    pub id_draft: i64,
    pub batch_uid: String,
    pub bank_id: i32,
    pub id_tp_kurmer: Option<i32>,
    pub kode_tp: Option<String>,
    pub jenis: i32,
    pub sub_tipe: Option<String>,
    pub level_kognitif: String,
    pub stimulus_html: Option<String>,
    pub soal_html: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban_json: String,
    pub rubrik_penilaian: Option<String>,
    pub penjelasan_kunci: Option<String>,
    pub saran_skor_maks: f64,
    pub ai_provider: String,
    pub ai_model: String,
    pub status: String,
    pub approved_soal_id: Option<i32>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAiDraftRequest {
    pub id_tp_kurmer: Option<i32>,
    pub level_kognitif: Option<String>,
    pub soal_html: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban_json: String,
    pub rubrik_penilaian: Option<String>,
    pub penjelasan_kunci: Option<String>,
    pub saran_skor_maks: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveDraftResult {
    pub approved_count: usize,
    pub created_soal_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiBankDraftsPayload {
    pub status: AiProviderStatus,
    pub tp_options: Vec<TujuanPembelajaranItem>,
    pub drafts: Vec<AiQuestionDraftItem>,
}

// === 4. AI AUTO-GRADING & TEACHER OVERRIDE ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveItemOverrideRequest {
    pub id_cbt_siswa: i32,
    pub id_soal: i32,
    pub skor_final: f64,
    pub teacher_feedback: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerAiGradeRequest {
    pub id_soal: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerAiGradeResult {
    pub queued_jobs: usize,
    pub message: String,
}

// === 5. IDEMPOTENT SYNC ENGINE (https://server.smanben.sch.id) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequest {
    pub source_url: String,
    /// "cbt_rust_api" | "legacy_ci3" | "json_snapshot"
    pub mode: String,
    pub api_token: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub entities: Vec<String>,
    #[serde(default = "default_true")]
    pub sync_media: bool,
    pub raw_snapshot_json: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncEntityStats {
    pub entity: String,
    pub remote_count: usize,
    pub inserted: usize,
    pub updated: usize,
    pub skipped: usize,
    pub conflicts: usize,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRunResult {
    pub id_sync: i64,
    pub is_dry_run: bool,
    pub source_url: String,
    pub mode: String,
    pub total_inserted: usize,
    pub total_updated: usize,
    pub total_skipped: usize,
    pub total_conflicts: usize,
    pub media_downloaded: usize,
    pub entities: Vec<SyncEntityStats>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncLogRow {
    pub id_sync: i64,
    pub source_url: String,
    pub sync_mode: String,
    pub is_dry_run: bool,
    pub status: String,
    pub inserted_cnt: i32,
    pub updated_cnt: i32,
    pub skipped_cnt: i32,
    pub conflict_cnt: i32,
    pub media_cnt: i32,
    pub error_msg: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncPagePayload {
    pub default_url: String,
    pub has_local_token: bool,
    pub logs: Vec<SyncLogRow>,
}
