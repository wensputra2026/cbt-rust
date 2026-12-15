use crate::master::{KelasItem, MapelItem, SiswaDetail, SiswaSimpleItem};
use serde::{Deserialize, Serialize};

// === 1. PROFIL GURU & PROFIL SISWA ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruProfileDto {
    pub id_guru: i32,
    pub nip: String,
    pub nama_guru: String,
    pub kode_guru: Option<String>,
    pub username: String,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub jenis_kelamin: Option<String>,
    pub agama: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tgl_lahir: Option<String>,
    pub alamat_jalan: Option<String>,
    pub nuptk: Option<String>,
    pub jenis_ptk: Option<String>,
    pub tgs_tambahan: Option<String>,
    pub status_aktif: Option<String>,
    pub foto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGuruProfileRequest {
    pub nama_guru: String,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tgl_lahir: Option<String>,
    pub agama: Option<String>,
    pub alamat_jalan: Option<String>,
    pub nuptk: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaCatatanItem {
    pub id_catatan: i32,
    pub tgl: String,
    pub text: String,
    pub level: String,
    pub cat_type: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaSelfPayload {
    pub detail: SiswaDetail,
    pub catatan: Vec<SiswaCatatanItem>,
    pub pustaka: Vec<LibraryItem>,
}

// === 2. WALI KELAS ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KelasStrukturDto {
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub ketua: Option<i32>,
    pub wakil_ketua: Option<i32>,
    pub sekretaris_1: Option<i32>,
    pub sekretaris_2: Option<i32>,
    pub bendahara_1: Option<i32>,
    pub bendahara_2: Option<i32>,
    pub sie_keamanan: Option<i32>,
    pub sie_kebersihan: Option<i32>,
    pub anggota: Vec<SiswaSimpleItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveKelasStrukturRequest {
    pub id_kelas: i32,
    pub ketua: Option<i32>,
    pub wakil_ketua: Option<i32>,
    pub sekretaris_1: Option<i32>,
    pub sekretaris_2: Option<i32>,
    pub bendahara_1: Option<i32>,
    pub bendahara_2: Option<i32>,
    pub sie_keamanan: Option<i32>,
    pub sie_kebersihan: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaliCatatanRow {
    pub id_catatan: i32,
    pub cat_type: i32,
    pub level: String,
    pub tgl: String,
    pub id_siswa: Option<i32>,
    pub nama_siswa: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveWaliCatatanRequest {
    pub id_kelas: i32,
    pub cat_type: i32, // 1 = catatan kelas, 2 = catatan siswa
    pub level: String, // "1" positif, "2" peringatan
    pub id_siswa: Option<i32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaliPayload {
    pub kelas_list: Vec<KelasItem>,
    pub selected_kelas: Option<KelasItem>,
    pub siswa_list: Vec<SiswaSimpleItem>,
    pub struktur: Option<KelasStrukturDto>,
    pub catatan_list: Vec<WaliCatatanRow>,
}

// === 3. E-LEARNING & KBM ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JadwalMapelRow {
    pub id_jadwal: i32,
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub id_hari: i32,
    pub nama_hari: String,
    pub jam_ke: i32,
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub dari: String,
    pub sampai: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveJadwalMapelRequest {
    pub id_jadwal: Option<i32>,
    pub id_kelas: i32,
    pub id_hari: i32,
    pub jam_ke: i32,
    pub id_mapel: i32,
    pub dari: String,
    pub sampai: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElearningJadwalPayload {
    pub kelas_list: Vec<KelasItem>,
    pub mapel_list: Vec<MapelItem>,
    pub rows: Vec<JadwalMapelRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateriTugasItem {
    pub id_materi: i32,
    pub jenis: i32, // 1 = materi, 2 = tugas
    pub kode_materi: String,
    pub judul_materi: String,
    pub isi_materi: String,
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub nama_guru: String,
    pub link_file: String,
    pub youtube: String,
    pub status: i32,
    pub updated_on: String,
    pub jumlah_log: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveMateriTugasRequest {
    pub id_materi: Option<i32>,
    pub jenis: i32,
    pub kode_materi: String,
    pub id_mapel: i32,
    pub judul_materi: String,
    pub isi_materi: String,
    pub link_file: Option<String>,
    pub youtube: Option<String>,
    pub status: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateriPayload {
    pub mapel_list: Vec<MapelItem>,
    pub items: Vec<MateriTugasItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: i32,
    pub url: String,
    pub site_name: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveLibraryRequest {
    pub id: Option<i32>,
    pub url: String,
    pub site_name: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogMateriRow {
    pub id_log: i32,
    pub log_time: String,
    pub id_siswa: i32,
    pub nis: String,
    pub nama_siswa: String,
    pub nama_kelas: String,
    pub judul_materi: String,
    pub nama_mapel: String,
    pub jenis: i32,
    pub text: String,
    pub nilai: String,
    pub catatan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveNilaiMateriRequest {
    pub id_log: i32,
    pub nilai: String,
    pub catatan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElearningRekapRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: String,
    pub jumlah_hadir: i64,
    pub jumlah_tugas_selesai: i64,
    pub rata_nilai: f64,
}

// === 4. RAPOR & BUKU INDUK ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaporAdminSettingDto {
    pub id_setting: i32,
    pub kkm_tunggal: bool,
    pub kkm: i32,
    pub bobot_ph: i32,
    pub bobot_pts: i32,
    pub bobot_pas: i32,
    pub bobot_absen: i32,
    pub tgl_rapor_akhir: String,
    pub tgl_rapor_pts: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaporKkmRow {
    pub id_kkm: i32,
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub kkm: i32,
    pub bobot_ph: i32,
    pub bobot_pts: i32,
    pub bobot_pas: i32,
    pub bobot_absen: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveRaporKkmRequest {
    pub id_kelas: i32,
    pub id_mapel: i32,
    pub kkm: i32,
    pub bobot_ph: i32,
    pub bobot_pts: i32,
    pub bobot_pas: i32,
    pub bobot_absen: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaporNilaiAkhirRow {
    pub id_nilai_akhir: i32,
    pub id_siswa: i32,
    pub nis: String,
    pub nama_siswa: String,
    pub nama_kelas: String,
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub nilai: i32,
    pub akhir: i32,
    pub predikat: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveRaporNilaiRequest {
    pub id_kelas: i32,
    pub id_mapel: i32,
    pub id_siswa: i32,
    pub nilai: i32,
    pub akhir: i32,
    pub predikat: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaporPayload {
    pub setting: Option<RaporAdminSettingDto>,
    pub kelas_list: Vec<KelasItem>,
    pub mapel_list: Vec<MapelItem>,
    pub kkm_list: Vec<RaporKkmRow>,
    pub nilai_list: Vec<RaporNilaiAkhirRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BukuIndukRow {
    pub id_siswa: i32,
    pub uid: String,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub jenis_kelamin: String,
    pub rombel_awal: String,
    pub nama_kelas: String,
    pub status: i32,
    pub tahun_lulus: Option<i32>,
    pub no_ijazah: String,
    pub kelas_akhir: String,
}

// === 5. DATABASE MANAGER & CONVERTER ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbTableStat {
    pub table_name: String,
    pub row_count: i64,
    pub data_kb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbManagerPayload {
    pub database_name: String,
    pub total_tables: usize,
    pub total_rows: i64,
    pub inline_base64_soal_count: i64,
    pub tables: Vec<DbTableStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeClearLogRequest {
    /// "login_attempts" | "log_old"
    pub target: String,
    pub confirm_phrase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Base64ConvertResult {
    pub scanned_soals: usize,
    pub converted_soals: usize,
    pub converted_images: usize,
    pub skipped_images: usize,
}
