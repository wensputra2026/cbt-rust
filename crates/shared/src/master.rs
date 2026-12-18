use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TahunItem {
    pub id_tp: i32,
    pub tahun: String,
    pub active: bool,
    pub jumlah_kelas: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemesterItem {
    pub id_smt: i32,
    pub smt: String,
    pub nama_smt: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataTahunPayload {
    pub tahun_list: Vec<TahunItem>,
    pub semester_list: Vec<SemesterItem>,
    pub jml_hari_efektif: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveTahunRequest {
    #[validate(length(min = 4, max = 20, message = "Format tahun pelajaran tidak valid"))]
    pub tahun: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KelompokMapelItem {
    pub id_kel_mapel: i32,
    pub kode_kel_mapel: String,
    pub nama_kel_mapel: String,
    pub kategori: String,
    pub id_parent: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapelItem {
    pub id_mapel: i32,
    pub nama_mapel: String,
    pub kode: String,
    pub kelompok: String,
    pub urutan: i32,
    pub urutan_tampil: Option<i32>,
    pub status: i32,
    pub deletable: i32,
    pub mapel_agama: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataMapelPayload {
    pub kelompok_utama: Vec<KelompokMapelItem>,
    pub sub_kelompok: Vec<KelompokMapelItem>,
    pub mapel_list: Vec<MapelItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveKelompokRequest {
    pub id_kel_mapel: Option<i32>,
    #[validate(length(min = 1, max = 10, message = "Kode kelompok wajib diisi (maks 10 char)"))]
    pub kode_kel_mapel: String,
    #[validate(length(min = 2, max = 100, message = "Nama kelompok wajib diisi"))]
    pub nama_kel_mapel: String,
    pub kategori: String,
    pub id_parent: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveMapelRequest {
    pub id_mapel: Option<i32>,
    #[validate(length(min = 1, max = 50, message = "Nama mapel wajib diisi"))]
    pub nama_mapel: String,
    #[validate(length(min = 1, max = 20, message = "Kode mapel wajib diisi"))]
    pub kode: String,
    pub kelompok: String,
    pub urutan_tampil: Option<i32>,
    pub status: Option<i32>,
    pub mapel_agama: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkIdsRequest {
    pub ids: Vec<i32>,
}

// === JURUSAN ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurusanItem {
    pub id_jurusan: i32,
    pub nama_jurusan: String,
    pub kode_jurusan: String,
    pub mapel_peminatan: Vec<String>,
    pub status: i32,
    pub deletable: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveJurusanRequest {
    pub id_jurusan: Option<i32>,
    #[validate(length(min = 1, max = 30, message = "Nama jurusan wajib diisi (maks 30 karakter)"))]
    pub nama_jurusan: String,
    #[validate(length(min = 1, max = 10, message = "Kode jurusan wajib diisi (maks 10 karakter)"))]
    pub kode_jurusan: String,
    #[serde(default)]
    pub mapel_peminatan: Vec<String>,
    pub status: Option<i32>,
}

// === KELAS & KENAIKAN ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelKelasItem {
    pub id_level: i32,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruSimpleItem {
    pub id_guru: i32,
    pub nip: String,
    pub nama_guru: String,
    pub kode_guru: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaSimpleItem {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub jenis_kelamin: Option<String>,
    pub nama_kelas: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KelasItem {
    pub id_kelas: i32,
    pub nama_kelas: String,
    pub kode_kelas: String,
    pub level_id: i32,
    pub jurusan_id: Option<i32>,
    pub nama_jurusan: Option<String>,
    pub guru_id: Option<i32>,
    pub wali_kelas: Option<String>,
    pub siswa_id: Option<i32>,
    pub ketua_kelas: Option<String>,
    pub jumlah_siswa: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataKelasPayload {
    pub kelas_list: Vec<KelasItem>,
    pub jurusan_list: Vec<JurusanItem>,
    pub level_list: Vec<LevelKelasItem>,
    pub guru_list: Vec<GuruSimpleItem>,
    pub tahun_list: Vec<TahunItem>,
    pub active_tp_id: i32,
    pub active_smt_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KelasDetailPayload {
    pub kelas: KelasItem,
    pub anggota: Vec<SiswaSimpleItem>,
    pub calon_siswa: Vec<SiswaSimpleItem>,
    pub guru_list: Vec<GuruSimpleItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveKelasRequest {
    pub id_kelas: Option<i32>,
    #[validate(length(min = 1, max = 30, message = "Nama kelas wajib diisi"))]
    pub nama_kelas: String,
    #[validate(length(min = 1, max = 20, message = "Kode kelas wajib diisi"))]
    pub kode_kelas: String,
    pub jurusan_id: Option<i32>,
    pub level_id: i32,
    pub guru_id: Option<i32>,
    pub siswa_id: Option<i32>,
    #[serde(default)]
    pub siswa_ids: Vec<i32>,
    #[serde(default)]
    pub sync_siswa: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkCreateKelasRequest {
    pub items: Vec<SaveKelasRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopySmt1Request {
    /// Jika kosong, salin seluruh kelas dari Semester 1 pada TP aktif ke Semester 2.
    pub kelas_ids: Option<Vec<i32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KenaikanItemRequest {
    pub id_siswa: i32,
    pub id_kelas_tujuan: Option<i32>,
    pub lulus: bool,
    pub tahun_lulus: Option<i32>,
    pub kelas_akhir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KenaikanKelasRequest {
    pub id_tp_tujuan: i32,
    pub id_smt_tujuan: i32,
    pub items: Vec<KenaikanItemRequest>,
}

// === SISWA ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaListRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub jenis_kelamin: Option<String>,
    pub username: String,
    pub id_kelas: Option<i32>,
    pub nama_kelas: Option<String>,
    pub agama: Option<String>,
    pub hp: Option<String>,
    pub tahun_masuk: Option<String>,
    pub status_induk: i32,
    pub has_account: bool,
    #[serde(default)]
    pub foto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaDetail {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub jenis_kelamin: Option<String>,
    pub username: String,
    pub kelas_awal: i32,
    pub tahun_masuk: Option<String>,
    pub sekolah_asal: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tanggal_lahir: Option<String>,
    pub agama: Option<String>,
    pub hp: Option<String>,
    pub email: Option<String>,
    pub foto: Option<String>,
    pub alamat: Option<String>,
    pub rt: Option<String>,
    pub rw: Option<String>,
    pub kelurahan: Option<String>,
    pub kecamatan: Option<String>,
    pub kabupaten: Option<String>,
    pub provinsi: Option<String>,
    pub kode_pos: Option<i32>,
    pub nama_ayah: Option<String>,
    pub pekerjaan_ayah: Option<String>,
    pub nohp_ayah: Option<String>,
    pub nama_ibu: Option<String>,
    pub pekerjaan_ibu: Option<String>,
    pub nohp_ibu: Option<String>,
    pub nama_wali: Option<String>,
    pub nohp_wali: Option<String>,
    pub nik: String,
    pub warga_negara: String,
    pub uid: String,
    pub id_kelas: Option<i32>,
    pub nama_kelas: Option<String>,
    pub status_induk: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveSiswaRequest {
    pub id_siswa: Option<i32>,
    #[validate(length(min = 1, max = 20, message = "NIS wajib diisi"))]
    pub nis: String,
    pub nisn: String,
    #[validate(length(min = 2, max = 50, message = "Nama siswa wajib diisi"))]
    pub nama: String,
    pub jenis_kelamin: Option<String>,
    #[validate(length(min = 3, max = 50, message = "Username wajib diisi"))]
    pub username: String,
    pub password: Option<String>,
    pub kelas_awal: Option<i32>,
    pub tahun_masuk: Option<String>,
    pub sekolah_asal: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tanggal_lahir: Option<String>,
    pub agama: Option<String>,
    pub hp: Option<String>,
    pub email: Option<String>,
    pub alamat: Option<String>,
    pub nama_ayah: Option<String>,
    pub nama_ibu: Option<String>,
    pub nama_wali: Option<String>,
    pub nik: Option<String>,
    pub warga_negara: Option<String>,
    pub id_kelas: Option<i32>,
    pub status_induk: Option<i32>,
    pub create_account: Option<bool>,
}

// === EKSTRAKURIKULER ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EkstraItem {
    pub id_ekstra: i32,
    pub nama_ekstra: String,
    pub kode_ekstra: String,
    pub mapel_agama: Option<String>,
    pub mapel_gabungan: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveEkstraRequest {
    pub id_ekstra: Option<i32>,
    #[validate(length(min = 1, max = 100, message = "Nama ekstrakurikuler wajib diisi"))]
    pub nama_ekstra: String,
    #[validate(length(min = 1, max = 20, message = "Kode ekstrakurikuler wajib diisi"))]
    pub kode_ekstra: String,
    pub mapel_agama: Option<String>,
    pub mapel_gabungan: Option<String>,
}

// === ALUMNI ===

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlumniRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub jenis_kelamin: Option<String>,
    #[serde(default)]
    pub foto: Option<String>,
    pub tahun_lulus: Option<i32>,
    pub kelas_akhir: Option<String>,
    pub no_ijazah: Option<String>,
    #[serde(default)]
    pub tgl_pindah: Option<String>,
    #[serde(default)]
    pub pindah_ke: Option<String>,
    #[serde(default)]
    pub alasan_pindah: Option<String>,
    pub lanjut_ke: Option<String>,
    pub bekerja_di: Option<String>,
    pub catatan_penting: Option<String>,
    pub status: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataAlumniPayload {
    pub alumnis: Vec<AlumniRow>,
    pub filter: i32,
    pub tahun_lulus_list: Vec<i32>,
    pub kelas_akhir_list: Vec<String>,
    pub tp_active_tahun: String,
    pub tp_before_tahun: Option<String>,
    pub jumlah_lulus_pending: i64,
    pub kelas_aktif_list: Vec<KelasItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateAlumniRequest {
    #[serde(default)]
    pub kelas_ids: Vec<i32>,
    #[serde(default)]
    pub tahun_lulus: i32,
    #[serde(default)]
    pub auto_from_tp_before: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateAlumniRequest {
    #[validate(length(min = 2, max = 50, message = "Nama alumni wajib diisi"))]
    pub nama: String,
    pub nis: Option<String>,
    pub nisn: Option<String>,
    #[validate(length(min = 1, max = 2, message = "Jenis kelamin wajib dipilih"))]
    pub jenis_kelamin: String,
    pub tahun_lulus: i32,
    #[validate(length(min = 1, max = 50, message = "Kelas akhir wajib diisi"))]
    pub kelas_akhir: String,
    pub no_ijazah: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAlumniRequest {
    pub id_siswa: i32,
    pub tahun_lulus: Option<i32>,
    pub no_ijazah: Option<String>,
    pub kelas_akhir: Option<String>,
    pub lanjut_ke: Option<String>,
    pub bekerja_di: Option<String>,
    pub catatan_penting: Option<String>,
}

// === GURU & JABATAN ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JabatanLevelItem {
    pub id_level: i32,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruMapelKelasEntry {
    pub id_mapel: String,
    pub nama_mapel: String,
    pub kelas_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruEkstraKelasEntry {
    pub id_ekstra: String,
    pub nama_ekstra: String,
    pub kelas_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruRow {
    pub id_guru: i32,
    pub id_user: Option<i32>,
    pub nip: String,
    pub nama_guru: String,
    pub kode_guru: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub jenis_kelamin: Option<String>,
    pub status_aktif: Option<String>,
    pub id_jabatan: Option<i32>,
    pub nama_jabatan: Option<String>,
    pub wali_kelas_id: Option<i32>,
    pub wali_kelas_nama: Option<String>,
    pub mapel_kelas: Vec<GuruMapelKelasEntry>,
    #[serde(default)]
    pub ekstra_kelas: Vec<GuruEkstraKelasEntry>,
    pub active_account: bool,
    #[serde(default)]
    pub foto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataGuruPayload {
    pub guru_list: Vec<GuruRow>,
    pub jabatan_levels: Vec<JabatanLevelItem>,
    pub kelas_list: Vec<KelasItem>,
    pub mapel_list: Vec<MapelItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignedKelasOwner {
    pub id_guru: i32,
    pub nama_guru: String,
    pub kelas_ids: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaliKelasOwner {
    pub id_kelas: i32,
    pub id_guru: i32,
    pub nama_guru: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JabatanBeforeSnapshot {
    pub id_tp: i32,
    pub tahun: String,
    pub id_smt: i32,
    pub nama_smt: String,
    pub id_jabatan: Option<i32>,
    pub nama_jabatan: Option<String>,
    pub wali_kelas_id: Option<i32>,
    pub wali_kelas_nama: Option<String>,
    pub mapel_kelas: Vec<GuruMapelKelasEntry>,
    pub ekstra_kelas: Vec<GuruEkstraKelasEntry>,
    pub kelas_before: Vec<KelasItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruJabatanDetailPayload {
    pub guru: GuruRow,
    pub jabatan_levels: Vec<JabatanLevelItem>,
    pub kelas_list: Vec<KelasItem>,
    pub mapel_list: Vec<MapelItem>,
    pub ekstra_list: Vec<EkstraItem>,
    pub mapel_terisi: std::collections::HashMap<String, Vec<AssignedKelasOwner>>,
    pub ekstra_terisi: std::collections::HashMap<String, Vec<AssignedKelasOwner>>,
    pub wali_terisi: Vec<WaliKelasOwner>,
    pub before: Option<JabatanBeforeSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveJabatanLevelRequest {
    pub id_level: Option<i32>,
    #[validate(length(min = 2, max = 50, message = "Nama level jabatan wajib diisi"))]
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveGuruRequest {
    pub id_guru: Option<i32>,
    #[validate(length(min = 1, max = 30, message = "NIP/NUPTK wajib diisi"))]
    pub nip: String,
    #[validate(length(min = 2, max = 50, message = "Nama guru wajib diisi"))]
    pub nama_guru: String,
    pub kode_guru: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub jenis_kelamin: Option<String>,
    pub agama: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tgl_lahir: Option<String>,
    pub alamat_jalan: Option<String>,
    pub status_aktif: Option<String>,
    pub create_account: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveJabatanGuruRequest {
    pub id_guru: i32,
    pub id_jabatan: i32,
    pub id_kelas: i32,
    #[serde(default)]
    pub mapel_kelas: Vec<GuruMapelKelasEntry>,
    #[serde(default)]
    pub ekstra_kelas: Vec<GuruEkstraKelasEntry>,
}
