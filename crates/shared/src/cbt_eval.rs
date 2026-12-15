use crate::cbt::JadwalItem;
use crate::cbt_setup::{CbtRuangItem, CbtSesiItem};
use crate::master::KelasItem;
use serde::{Deserialize, Serialize};

// === 1. STATUS PESERTA & MONITORING ANTI-CHEAT (`Cbtstatus`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusPesertaRow {
    pub id_cbt_siswa: Option<i32>,
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: String,
    pub nomor_peserta: String,
    pub nama_ruang: String,
    pub nama_sesi: String,
    /// 0 = Belum Mulai, 1 = Sedang Mengerjakan, 2 = Selesai
    pub status: i32,
    pub mulai: String,
    pub selesai: String,
    pub lama_ujian: String,
    pub reset_izin: i32,
    pub reset_waktu: i32,
    pub terjawab: usize,
    pub total_soal: usize,
    pub pelanggaran_ringan: i32,
    pub pelanggaran_sedang: i32,
    pub pelanggaran_berat: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtStatusPayload {
    pub jadwal_list: Vec<JadwalItem>,
    pub kelas_list: Vec<KelasItem>,
    pub ruang_list: Vec<CbtRuangItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub anti_cheat_global: bool,
    pub rows: Vec<StatusPesertaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusActionRequest {
    pub id_jadwal: i32,
    pub id_siswa_ids: Vec<i32>,
    /// "reset_izin" | "reset_waktu_0" | "reset_waktu_resume" | "paksa_selesai" | "hapus_ujian"
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleAntiCheatRequest {
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiCheatMonitorRow {
    pub id_cbt_siswa: i32,
    pub id_siswa: i32,
    pub id_jadwal: i32,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub nama_ruang: String,
    pub nama_sesi: String,
    pub status: i32,
    pub mulai: String,
    pub ringan: i32,
    pub sedang: i32,
    pub berat: i32,
    pub total_pelanggaran: i32,
    pub last_event: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiCheatMonitorPayload {
    pub anti_cheat_global: bool,
    pub rows: Vec<AntiCheatMonitorRow>,
}

// === 2. HASIL UJIAN & KOREKSI (`Cbtnilai`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NilaiSiswaRow {
    pub id_cbt_siswa: i32,
    pub id_siswa: i32,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: String,
    pub nomor_peserta: String,
    pub mulai: String,
    pub selesai: String,
    pub lama_ujian: String,
    pub status: i32,
    pub dikoreksi: bool,
    pub pg_benar: i32,
    pub pg_nilai: f64,
    pub kompleks_nilai: f64,
    pub jodohkan_nilai: f64,
    pub isian_nilai: f64,
    pub essai_nilai: f64,
    pub potongan: f64,
    pub skor_asli: f64,
    pub skor_total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtNilaiPayload {
    pub jadwal_list: Vec<JadwalItem>,
    pub kelas_list: Vec<KelasItem>,
    pub rows: Vec<NilaiSiswaRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KoreksiSoalDetail {
    pub id_soal: i32,
    pub nomor_soal: i32,
    pub jenis: i32,
    pub soal_html: String,
    pub kunci_text: String,
    pub jawaban_siswa_text: String,
    pub benar: bool,
    pub point_maks: f64,
    pub skor_diperoleh: f64,
    #[serde(default)]
    pub id_tp_kurmer: Option<i32>,
    #[serde(default)]
    pub kode_tp: Option<String>,
    #[serde(default)]
    pub rubrik_penilaian: Option<String>,
    #[serde(default)]
    pub is_ai_graded: bool,
    #[serde(default)]
    pub ai_score: Option<f64>,
    #[serde(default)]
    pub ai_feedback: Option<String>,
    #[serde(default)]
    pub ai_confidence: Option<f64>,
    #[serde(default)]
    pub ai_model: Option<String>,
    #[serde(default)]
    pub needs_teacher_review: bool,
    #[serde(default)]
    pub is_manual_override: bool,
    #[serde(default)]
    pub teacher_feedback: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KoreksiSiswaPayload {
    pub id_cbt_siswa: i32,
    pub id_jadwal: i32,
    pub id_siswa: i32,
    pub nis: String,
    pub nama_siswa: String,
    pub nama_kelas: String,
    pub dikoreksi: bool,
    pub pg_nilai: f64,
    pub kompleks_nilai: f64,
    pub jodohkan_nilai: f64,
    pub isian_nilai: f64,
    pub essai_nilai: f64,
    pub potongan: f64,
    pub skor_total: f64,
    pub items: Vec<KoreksiSoalDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveKoreksiRequest {
    pub id_cbt_siswa: i32,
    pub kompleks_nilai: Option<f64>,
    pub jodohkan_nilai: Option<f64>,
    pub isian_nilai: f64,
    pub essai_nilai: f64,
    pub potongan: Option<f64>,
    pub tandai_dikoreksi: bool,
}

// === 3. ANALISIS BUTIR SOAL (`Cbtanalisis`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsiDistribusi {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemAnalysisRow {
    pub id_soal: i32,
    pub nomor_soal: i32,
    pub jenis: i32,
    pub soal_preview: String,
    pub kunci: String,
    pub jumlah_peserta: usize,
    pub jumlah_benar: usize,
    pub tingkat_kesukaran: f64,
    pub kategori_kesukaran: String,
    pub daya_beda: f64,
    pub kategori_daya_beda: String,
    pub point_biserial: f64,
    pub distribusi: Vec<OpsiDistribusi>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalisisSummary {
    pub id_jadwal: i32,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub total_peserta: usize,
    pub total_soal_pg: usize,
    pub rata_rata: f64,
    pub skor_tertinggi: f64,
    pub skor_terendah: f64,
    pub std_deviasi: f64,
    pub kr20: f64,
    pub alpha_cronbach: f64,
    pub items: Vec<ItemAnalysisRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtAnalisisPayload {
    pub jadwal_list: Vec<JadwalItem>,
    pub summary: Option<AnalisisSummary>,
}

// === 4. REKAP NILAI (`Cbtrekap`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RekapJadwalRow {
    pub id_rekap: i32,
    pub id_jadwal: i32,
    pub kode_bank: String,
    pub kode_jenis: String,
    pub nama_mapel: String,
    pub nama_guru: String,
    pub tgl_mulai: String,
    pub level_bank: i32,
    pub jumlah_rekap_siswa: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RekapSiswaRow {
    pub id_rekap_siswa: i32,
    pub id_siswa: i32,
    pub nama_siswa: String,
    pub no_peserta: String,
    pub kelas: String,
    pub mulai: String,
    pub selesai: String,
    pub lama_ujian: String,
    pub pg_benar: i32,
    pub essai_nilai: f64,
    pub skor_total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbtRekapPayload {
    pub jadwal_belum_rekap: Vec<JadwalItem>,
    pub rekap_list: Vec<RekapJadwalRow>,
}

// === 5. CETAK ADMINISTRASI CBT (`Cbtcetak`) ===

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KopKartuData {
    pub header_1: String,
    pub header_2: String,
    pub header_3: String,
    pub header_4: String,
    pub tanggal: String,
    pub nip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KopAbsensiData {
    pub header_1: String,
    pub header_2: String,
    pub header_3: String,
    pub header_4: String,
    pub proktor: String,
    pub pengawas_1: String,
    pub pengawas_2: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KopBeritaData {
    pub header_1: String,
    pub header_2: String,
    pub header_3: String,
    pub header_4: String,
    pub nip1: String,
    pub nip2: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KartuPesertaRow {
    pub id_siswa: i32,
    pub nis: String,
    pub nisn: String,
    pub nama: String,
    pub username: String,
    pub nama_kelas: String,
    pub nomor_peserta: String,
    pub nama_ruang: String,
    pub nama_sesi: String,
    pub waktu_sesi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CetakPayload {
    pub school_name: String,
    pub kepsek: String,
    pub nip_kepsek: String,
    pub tahun_aktif: String,
    pub smt_aktif: String,
    pub kop_kartu: KopKartuData,
    pub kop_absensi: KopAbsensiData,
    pub kop_berita: KopBeritaData,
    pub kelas_list: Vec<KelasItem>,
    pub ruang_list: Vec<CbtRuangItem>,
    pub sesi_list: Vec<CbtSesiItem>,
    pub jadwal_list: Vec<JadwalItem>,
    pub peserta: Vec<KartuPesertaRow>,
}
