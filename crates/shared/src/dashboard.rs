use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiBox {
    pub title: String,
    pub total: i64,
    pub color: String,
    pub url: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenInfo {
    pub token: String,
    pub auto: bool,
    pub jarak_menit: i32,
    pub updated: String,
    pub server_now: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayExamScheduleRow {
    pub id_jadwal: i32,
    pub kode_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub tgl_mulai: String,
    pub tgl_selesai: String,
    pub durasi_ujian: i32,
    pub jam_ke: i32,
    pub jumlah_mulai: i64,
    pub jumlah_selesai: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityLogItem {
    pub id_log: i32,
    pub log_time: String,
    pub username: String,
    pub nama: String,
    pub id_group: i32,
    pub name_group: String,
    pub log_type: i32,
    pub log_desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDashboardData {
    pub info_boxes: Vec<KpiBox>,
    pub ujian_boxes: Vec<KpiBox>,
    pub token: TokenInfo,
    pub running_texts: Vec<String>,
    pub jadwal_hari_ini: Vec<TodayExamScheduleRow>,
    pub logs_staff: Vec<ActivityLogItem>,
    pub logs_siswa: Vec<ActivityLogItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaExamCard {
    pub id_jadwal: i32,
    pub kode_jenis: String,
    pub bank_kode: String,
    pub nama_mapel: String,
    pub tgl_mulai: String,
    pub tgl_selesai: String,
    pub durasi_ujian: i32,
    pub status_pengerjaan: i32, // 0=belum, 1=mengerjakan, 2=selesai
    pub token_required: bool,
    pub hasil_tampil: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaDashboardData {
    pub nis: String,
    pub nama: String,
    pub agama: Option<String>,
    pub nama_kelas: Option<String>,
    pub nomor_peserta: Option<String>,
    pub nama_ruang: Option<String>,
    pub nama_sesi: Option<String>,
    pub waktu_sesi: Option<String>,
    pub running_texts: Vec<String>,
    pub jadwal_hari_ini: Vec<SiswaExamCard>,
    pub jadwal_sebelumnya: Vec<SiswaExamCard>,
}
