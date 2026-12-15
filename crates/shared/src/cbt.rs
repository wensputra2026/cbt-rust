use crate::cbt_setup::{CbtJenisItem, CbtRuangItem, CbtSesiItem};
use crate::master::{
    GuruSimpleItem, JurusanItem, KelasItem, LevelKelasItem, MapelItem, SemesterItem, TahunItem,
};
use serde::{Deserialize, Serialize};
use validator::Validate;

/// Tipe soal CBT sesuai `cbt_soal.jenis`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum QuestionType {
    PilihanGanda = 1,
    PilihanGandaKompleks = 2,
    Menjodohkan = 3,
    IsianSingkat = 4,
    Esai = 5,
}

impl QuestionType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            1 => Some(Self::PilihanGanda),
            2 => Some(Self::PilihanGandaKompleks),
            3 => Some(Self::Menjodohkan),
            4 => Some(Self::IsianSingkat),
            5 => Some(Self::Esai),
            _ => None,
        }
    }
}

// === 1. BANK SOAL & SOAL (`cbt_bank_soal`, `cbt_soal`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankSoalRow {
    pub id_bank: i32,
    pub bank_kode: String,
    pub bank_nama: String,
    pub bank_level: String,
    pub bank_kelas_ids: Vec<i32>,
    pub kelas_names: Vec<String>,
    pub bank_mapel_id: Option<i32>,
    pub nama_mapel: String,
    pub bank_jurusan_id: i32,
    pub bank_guru_id: Option<i32>,
    pub nama_guru: String,
    pub opsi: i32,
    pub kkm: i32,
    pub jml_soal: i32,
    pub tampil_pg: i32,
    pub bobot_pg: i32,
    pub jml_kompleks: i32,
    pub tampil_kompleks: i32,
    pub bobot_kompleks: i32,
    pub jml_jodohkan: i32,
    pub tampil_jodohkan: i32,
    pub bobot_jodohkan: i32,
    pub jml_isian: i32,
    pub tampil_isian: i32,
    pub bobot_isian: i32,
    pub jml_esai: i32,
    pub tampil_esai: i32,
    pub bobot_esai: i32,
    pub total_tampil: i32,
    pub soal_terisi: i64,
    pub status: i32,
    pub status_soal: i32,
    pub soal_agama: String,
    pub dipakai_jadwal: i64,
    #[serde(default)]
    pub total_siswa: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuruMapelAssignment {
    pub id_mapel: i32,
    pub kelas_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankSoalPayload {
    pub banks: Vec<BankSoalRow>,
    pub jenis_list: Vec<CbtJenisItem>,
    pub mapel_list: Vec<MapelItem>,
    pub jurusan_list: Vec<JurusanItem>,
    pub kelas_list: Vec<KelasItem>,
    pub level_list: Vec<LevelKelasItem>,
    pub guru_list: Vec<GuruSimpleItem>,
    #[serde(default)]
    pub tahun_list: Vec<TahunItem>,
    #[serde(default)]
    pub semester_list: Vec<SemesterItem>,
    #[serde(default)]
    pub selected_tp_id: i32,
    #[serde(default)]
    pub selected_smt_id: i32,
    #[serde(default)]
    pub active_tp_id: i32,
    #[serde(default)]
    pub active_smt_id: i32,
    #[serde(default)]
    pub is_arsip: bool,
    #[serde(default)]
    pub guru_assignments: Vec<GuruMapelAssignment>,
    #[serde(default)]
    pub current_guru_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveBankSoalRequest {
    pub id_bank: Option<i32>,
    #[validate(length(min = 2, max = 100, message = "Kode bank soal wajib diisi"))]
    pub bank_kode: String,
    pub bank_nama: Option<String>,
    pub bank_jenis_id: Option<i32>,
    pub bank_level: String,
    pub bank_kelas_ids: Vec<i32>,
    pub bank_mapel_id: i32,
    pub bank_jurusan_id: Option<i32>,
    pub bank_guru_id: Option<i32>,
    pub opsi: i32,
    pub kkm: Option<i32>,
    pub tampil_pg: i32,
    pub bobot_pg: i32,
    pub tampil_kompleks: i32,
    pub bobot_kompleks: i32,
    pub tampil_jodohkan: i32,
    pub bobot_jodohkan: i32,
    pub tampil_isian: i32,
    pub bobot_isian: i32,
    pub tampil_esai: i32,
    pub bobot_esai: i32,
    pub status: i32,
    pub soal_agama: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoalItem {
    pub id_soal: i32,
    pub bank_id: i32,
    pub mapel_id: i32,
    pub jenis: i32,
    pub nomor_soal: i32,
    pub soal: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban: String,
    pub tampilkan: i32,
    #[serde(default)]
    pub id_tp_kurmer: Option<i32>,
    #[serde(default)]
    pub kode_tp: Option<String>,
    #[serde(default)]
    pub level_kognitif: Option<String>,
    #[serde(default)]
    pub skor_maksimal: Option<f64>,
    #[serde(default)]
    pub scoring_mode: Option<String>,
    #[serde(default)]
    pub rubrik_penilaian: Option<String>,
    #[serde(default)]
    pub penjelasan_kunci: Option<String>,
    #[serde(default)]
    pub sumber_soal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankDetailPayload {
    pub bank: BankSoalRow,
    pub soals: Vec<SoalItem>,
    pub count_pg: i64,
    pub count_kompleks: i64,
    pub count_jodohkan: i64,
    pub count_isian: i64,
    pub count_esai: i64,
    #[serde(default)]
    pub total_siswa: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSelectedSoalsRequest {
    pub jenis: i32,
    #[serde(default)]
    pub checked_ids: Vec<i32>,
    #[serde(default)]
    pub unchecked_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReorderSoalsRequest {
    pub jenis: i32,
    pub ordered_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TambahSoalRequest {
    pub jenis: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TambahSoalResult {
    pub id_soal: i32,
    pub nomor_soal: i32,
    pub jenis: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadMediaResult {
    pub url: String,
    pub rel_path: String,
    pub mime: String,
    pub filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSoalRequest {
    pub id_soal: Option<i32>,
    pub bank_id: i32,
    pub jenis: i32,
    pub nomor_soal: i32,
    pub soal: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban: String,
    pub tampilkan: i32,
    #[serde(default)]
    pub preserve_tampilkan: bool,
    #[serde(default)]
    pub id_tp_kurmer: Option<i32>,
    #[serde(default)]
    pub level_kognitif: Option<String>,
    #[serde(default)]
    pub skor_maksimal: Option<f64>,
    #[serde(default)]
    pub scoring_mode: Option<String>,
    #[serde(default)]
    pub rubrik_penilaian: Option<String>,
    #[serde(default)]
    pub penjelasan_kunci: Option<String>,
}

// === 2. JADWAL UJIAN (`cbt_jadwal`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JadwalItem {
    pub id_jadwal: i32,
    pub id_bank: i32,
    pub bank_kode: String,
    pub bank_level: String,
    pub kelas_names: Vec<String>,
    pub id_jenis: i32,
    pub kode_jenis: String,
    pub nama_mapel: String,
    pub nama_guru: String,
    pub tgl_mulai: String,
    pub tgl_selesai: String,
    pub durasi_ujian: i32,
    pub jam_ke: i32,
    pub jarak: i32,
    pub acak_soal: bool,
    pub acak_opsi: bool,
    pub hasil_tampil: bool,
    pub token: bool,
    pub status: bool,
    pub ulang: bool,
    pub reset_login: bool,
    pub pelanggaran: bool,
    pub rekap: i32,
    pub jumlah_peserta: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankReadyOption {
    pub id_bank: i32,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub bank_level: String,
    pub total_soal: i64,
    pub status_soal: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JadwalPayload {
    pub jadwals: Vec<JadwalItem>,
    pub jenis_list: Vec<CbtJenisItem>,
    pub bank_options: Vec<BankReadyOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveJadwalRequest {
    pub id_jadwal: Option<i32>,
    pub id_bank: i32,
    pub id_jenis: i32,
    #[validate(length(min = 10, max = 20, message = "Tanggal mulai wajib diisi (YYYY-MM-DD)"))]
    pub tgl_mulai: String,
    #[validate(length(min = 10, max = 20, message = "Tanggal selesai wajib diisi (YYYY-MM-DD)"))]
    pub tgl_selesai: String,
    #[validate(range(min = 1, max = 480, message = "Durasi ujian antara 1 s/d 480 menit"))]
    pub durasi_ujian: i32,
    pub jam_ke: Option<i32>,
    pub jarak: Option<i32>,
    pub acak_soal: bool,
    pub acak_opsi: bool,
    pub hasil_tampil: bool,
    pub token: bool,
    pub status: bool,
    pub ulang: bool,
    pub reset_login: bool,
    pub pelanggaran: bool,
}

// === 3. AKTIVASI PESERTA (`Cbtactivate`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AktivasiPesertaRow {
    pub id_user: u32,
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub username: String,
    pub nama_kelas: String,
    pub nomor_peserta: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AktivasiPayload {
    pub ruang_list: Vec<CbtRuangItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub siswa_rows: Vec<AktivasiPesertaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkActivateRequest {
    pub user_ids: Vec<u32>,
    pub active: bool,
}

// === 4. HARDENED CBT EXAM ENGINE (`Cbtsiswa`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamConfirmInfo {
    pub id_jadwal: i32,
    pub id_bank: i32,
    pub kode_jenis: String,
    pub nama_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub nama_guru: String,
    pub nama_kelas: String,
    pub nomor_peserta: String,
    pub nama_ruang: String,
    pub nama_sesi: String,
    pub tgl_mulai: String,
    pub tgl_selesai: String,
    pub durasi_ujian: i32,
    pub jarak_menit: i32,
    pub total_soal: usize,
    pub token_required: bool,
    pub sudah_mulai: bool,
    pub status_pengerjaan: i32,
    pub lama_ujian: String,
    pub perlu_reset_izin: bool,
    pub pengawas_names: Vec<String>,
    pub boleh_mulai: bool,
    pub alasan_ditolak: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartExamRequest {
    pub id_jadwal: i32,
    pub token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionSlotSummary {
    pub nomor_tampil: i32,
    pub id_soal: i32,
    pub jenis: i32,
    pub answered: bool,
    pub badge: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentOptionDto {
    pub alias: String,
    pub value: String,
    pub html: String,
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JodohkanStudentRow {
    pub prompt_html: String,
    pub cells: Vec<bool>,
    pub max_links: usize,
}

/// DTO soal yang dikirim ke browser siswa.
/// SECARA TIPE TIDAK MEMILIKI FIELD KUNCI JAWABAN (`SEC-06` hardened).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentQuestionDto {
    pub id_soal: i32,
    pub nomor_tampil: i32,
    pub jenis: i32,
    pub soal_html: String,
    pub opsi: Vec<StudentOptionDto>,
    pub kompleks_max: usize,
    pub jodohkan_headers: Vec<String>,
    pub jodohkan_rows: Vec<JodohkanStudentRow>,
    pub jawaban_text: String,
    pub total_soal: usize,
    pub total_terjawab: usize,
    pub remaining_seconds: i64,
    pub min_finish_remaining_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSessionState {
    pub id_jadwal: i32,
    pub id_bank: i32,
    pub kode_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub durasi_ujian: i32,
    pub jarak_menit: i32,
    pub anti_cheat_active: bool,
    pub pelanggaran_enabled: bool,
    pub slots: Vec<QuestionSlotSummary>,
    pub question: StudentQuestionDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveJawabanRequest {
    pub id_jadwal: i32,
    pub id_soal: i32,
    pub jenis: i32,
    pub pg_alias: Option<String>,
    pub kompleks_values: Option<Vec<String>>,
    pub jodohkan_cells: Option<Vec<Vec<bool>>>,
    pub text_answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveJawabanResponse {
    pub total_terjawab: usize,
    pub badge: String,
    pub answered: bool,
    pub remaining_seconds: i64,
    pub min_finish_remaining_seconds: i64,
    pub expired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogPelanggaranRequest {
    pub id_jadwal: i32,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogPelanggaranResponse {
    pub ringan: i32,
    pub sedang: i32,
    pub berat: i32,
    pub total: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishExamRequest {
    pub id_jadwal: i32,
    pub force_timeout: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishExamResponse {
    pub selesai_at: String,
    pub hasil_tampil: bool,
    pub skor_total: Option<f64>,
    pub pg_benar: Option<i32>,
    pub total_pg: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentNilaiRow {
    pub id_jadwal: i32,
    pub kode_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub mulai: String,
    pub selesai: String,
    pub lama_ujian: String,
    pub hasil_tampil: bool,
    pub skor_total: Option<f64>,
    pub pg_benar: Option<i32>,
    pub total_pg: Option<i32>,
}

// === 5. IMPORT WORD (.DOCX) BANK SOAL & MASTER DATA ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocxSoalPreviewItem {
    pub jenis: i32,
    pub nomor_soal: i32,
    pub soal_html: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban: String,
    pub kunci_summary: String,
    pub embedded_images: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocxImportPreview {
    pub filename: String,
    pub total_valid: usize,
    pub total_skipped: usize,
    pub count_pg: usize,
    pub count_kompleks: usize,
    pub count_jodohkan: usize,
    pub count_isian: usize,
    pub count_esai: usize,
    pub embedded_images_count: usize,
    pub warnings: Vec<String>,
    pub items: Vec<DocxSoalPreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocxImportCommitResult {
    pub total_parsed: usize,
    pub inserted: usize,
    pub mode: String,
    pub count_pg: usize,
    pub count_kompleks: usize,
    pub count_jodohkan: usize,
    pub count_isian: usize,
    pub count_esai: usize,
    pub saved_images: usize,
    pub status_soal_lengkap: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterDocxImportResult {
    pub filename: String,
    pub total_rows: usize,
    pub inserted: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}
