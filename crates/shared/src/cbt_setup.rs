use crate::master::{GuruSimpleItem, KelasItem};
use serde::{Deserialize, Serialize};
use validator::Validate;

// === 1. JENIS UJIAN (`cbt_jenis`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtJenisItem {
    pub id_jenis: i32,
    pub nama_jenis: String,
    pub kode_jenis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveCbtJenisRequest {
    pub id_jenis: Option<i32>,
    #[validate(length(min = 2, max = 50, message = "Nama jenis ujian wajib diisi (maks 50 char)"))]
    pub nama_jenis: String,
    #[validate(length(min = 1, max = 10, message = "Kode jenis ujian wajib diisi (maks 10 char)"))]
    pub kode_jenis: String,
}

// === 2. SESI UJIAN (`cbt_sesi`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtSesiItem {
    pub id_sesi: i32,
    pub nama_sesi: String,
    pub kode_sesi: String,
    pub waktu_mulai: String,
    pub waktu_akhir: String,
    pub istirahat: i32,
    pub aktif: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveCbtSesiRequest {
    pub id_sesi: Option<i32>,
    #[validate(length(min = 2, max = 50, message = "Nama sesi wajib diisi"))]
    pub nama_sesi: String,
    #[validate(length(min = 1, max = 10, message = "Kode sesi wajib diisi"))]
    pub kode_sesi: String,
    #[validate(length(min = 5, max = 8, message = "Waktu mulai format HH:MM:SS"))]
    pub waktu_mulai: String,
    #[validate(length(min = 5, max = 8, message = "Waktu akhir format HH:MM:SS"))]
    pub waktu_akhir: String,
    pub istirahat: Option<i32>,
    pub aktif: Option<i32>,
}

// === 3. RUANG UJIAN (`cbt_ruang`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtRuangItem {
    pub id_ruang: i32,
    pub nama_ruang: String,
    pub kode_ruang: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveCbtRuangRequest {
    pub id_ruang: Option<i32>,
    #[validate(length(min = 2, max = 50, message = "Nama ruang wajib diisi"))]
    pub nama_ruang: String,
    #[validate(length(min = 1, max = 10, message = "Kode ruang wajib diisi"))]
    pub kode_ruang: String,
}

// === 4. NOMOR PESERTA (`cbt_nomor_peserta`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NomorPesertaRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub level_id: i32,
    pub nomor_peserta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NomorPesertaPayload {
    pub kelas_list: Vec<KelasItem>,
    pub rows: Vec<NomorPesertaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NomorPesertaEntry {
    pub id_siswa: i32,
    pub nomor_peserta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveNomorPesertaRequest {
    pub entries: Vec<NomorPesertaEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateNomorPesertaRequest {
    pub kelas_ids: Vec<i32>,
    pub prefix: String,
    pub separator: String,
    pub include_tahun: bool,
    pub include_level: bool,
    pub include_nis: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetNomorPesertaRequest {
    pub kelas_ids: Vec<i32>,
}

// === 5. ATUR RUANG & SESI SISWA (`cbt_sesi_siswa`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SesiSiswaRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub ruang_id: Option<i32>,
    pub nama_ruang: Option<String>,
    pub sesi_id: Option<i32>,
    pub nama_sesi: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SesiSiswaPayload {
    pub kelas_list: Vec<KelasItem>,
    pub ruang_list: Vec<CbtRuangItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub siswa_rows: Vec<SesiSiswaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SesiSiswaAssignment {
    pub id_siswa: i32,
    pub id_kelas: i32,
    pub id_ruang: i32,
    pub id_sesi: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSesiSiswaRequest {
    pub assignments: Vec<SesiSiswaAssignment>,
}

// === 6. ALOKASI WAKTU (`cbt_jadwal` + `cbt_pengawas`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlokasiJadwalRow {
    pub id_jadwal: i32,
    pub id_jenis: i32,
    pub kode_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub bank_level: String,
    pub tgl_mulai: String,
    pub tgl_selesai: String,
    pub durasi_ujian: i32,
    pub jam_ke: i32,
    pub jarak: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtAlokasiPayload {
    pub jenis_list: Vec<CbtJenisItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub rows: Vec<AlokasiJadwalRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlokasiEntry {
    pub id_jadwal: i32,
    pub jam_ke: i32,
    pub jarak: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveAlokasiRequest {
    pub entries: Vec<AlokasiEntry>,
}

// === 7. PENGAWAS (`cbt_pengawas`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PengawasSlotRow {
    pub id_jadwal: i32,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub tgl_mulai: String,
    pub jam_ke: i32,
    pub id_ruang: i32,
    pub nama_ruang: String,
    pub kode_ruang: String,
    pub id_sesi: i32,
    pub nama_sesi: String,
    pub guru_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtPengawasPayload {
    pub jenis_list: Vec<CbtJenisItem>,
    pub tanggal_list: Vec<String>,
    pub ruang_list: Vec<CbtRuangItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub guru_list: Vec<GuruSimpleItem>,
    pub slots: Vec<PengawasSlotRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PengawasSlotAssignment {
    pub id_jadwal: i32,
    pub id_ruang: i32,
    pub id_sesi: i32,
    pub jam_ke: i32,
    pub guru_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavePengawasRequest {
    pub slots: Vec<PengawasSlotAssignment>,
}

// === 8. TOKEN UJIAN (`cbt_token`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveTokenRequest {
    pub auto: bool,
    pub jarak_menit: i32,
    pub force_new: bool,
}
