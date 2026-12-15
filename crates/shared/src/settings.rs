use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchoolProfile {
    pub id_setting: i32,
    pub kode_sekolah: String,
    pub sekolah: String,
    pub npsn: String,
    pub nss: String,
    pub jenjang: i32,
    pub kepsek: String,
    pub nip: String,
    pub tanda_tangan: Option<String>,
    pub alamat: String,
    pub desa: String,
    pub kecamatan: String,
    pub kota: String,
    pub provinsi: String,
    pub kode_pos: Option<i32>,
    pub telp: String,
    pub fax: String,
    pub web: String,
    pub email: String,
    pub nama_aplikasi: String,
    pub logo_kiri: Option<String>,
    pub logo_kanan: Option<String>,
    pub background: Option<String>,
    pub versi: String,
    pub ip_server: String,
    pub waktu: String,
    pub server: String,
    pub id_server: String,
    pub sekolah_id: String,
    pub satuan_pendidikan: String,
    pub anti_cheat_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveSchoolProfileRequest {
    pub kode_sekolah: String,
    #[validate(length(min = 2, max = 200, message = "Nama sekolah wajib diisi"))]
    pub sekolah: String,
    pub npsn: String,
    pub nss: String,
    pub jenjang: i32,
    pub kepsek: String,
    pub nip: String,
    pub alamat: String,
    pub desa: String,
    pub kecamatan: String,
    pub kota: String,
    pub provinsi: String,
    pub kode_pos: Option<i32>,
    pub telp: String,
    pub fax: String,
    pub web: String,
    pub email: String,
    #[validate(length(min = 1, max = 100, message = "Nama aplikasi wajib diisi"))]
    pub nama_aplikasi: String,
    pub waktu: String,
    pub server: String,
    pub satuan_pendidikan: String,
    pub anti_cheat_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostReplyItem {
    pub id_reply: i32,
    pub id_comment: i32,
    pub dari: i32,
    pub dari_nama: String,
    pub dari_group: i32,
    pub text: String,
    pub tanggal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostCommentItem {
    pub id_comment: i32,
    pub id_post: i32,
    pub dari: i32,
    pub dari_nama: String,
    pub dari_group: i32,
    pub text: String,
    pub tanggal: String,
    pub replies: Vec<PostReplyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostItem {
    pub id_post: i32,
    pub dari: i32,
    pub dari_nama: String,
    pub dari_group: i32,
    pub kepada: String,
    pub text: String,
    pub tanggal: String,
    pub comments: Vec<PostCommentItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreatePostRequest {
    #[validate(length(min = 1, max = 50, message = "Target pengumuman wajib dipilih"))]
    pub kepada: String,
    #[validate(length(min = 1, max = 5000, message = "Isi pengumuman wajib diisi"))]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateCommentRequest {
    pub id_post: i32,
    #[validate(length(min = 1, max = 2000, message = "Komentar tidak boleh kosong"))]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateReplyRequest {
    pub id_comment: i32,
    #[validate(length(min = 1, max = 2000, message = "Balasan tidak boleh kosong"))]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningTextItem {
    pub id_text: i32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct SaveRunningTextRequest {
    pub id_text: Option<i32>,
    #[validate(length(min = 1, max = 255, message = "Teks berjalan wajib diisi (maks 255 karakter)"))]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PengumumanPayload {
    pub posts: Vec<PostItem>,
    pub running_texts: Vec<RunningTextItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityLogDetailRow {
    pub id_log: i32,
    pub log_time: String,
    pub id_user: i32,
    pub username: String,
    pub nama: String,
    pub id_group: i32,
    pub name_group: String,
    pub log_type: i32,
    pub log_desc: String,
    pub address: String,
    pub agent: String,
    pub device: String,
}
