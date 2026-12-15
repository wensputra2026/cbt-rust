use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    Admin,
    Guru,
    Siswa,
}

impl UserRole {
    pub fn from_group_id(id: u32) -> Option<Self> {
        match id {
            1 => Some(Self::Admin),
            2 => Some(Self::Guru),
            3 => Some(Self::Siswa),
            _ => None,
        }
    }

    pub fn group_id(&self) -> u32 {
        match self {
            Self::Admin => 1,
            Self::Guru => 2,
            Self::Siswa => 3,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Guru => "guru",
            Self::Siswa => "siswa",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub user_id: u32,
    pub username: String,
    pub nama_lengkap: String,
    pub role: UserRole,
    pub foto: Option<String>,
    pub id_guru: Option<i32>,
    pub id_jabatan: Option<i32>,
    pub is_wali_kelas: bool,
    pub id_siswa: Option<i32>,
    pub nis: Option<String>,
    pub nama_kelas: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchoolSettingSummary {
    pub nama_aplikasi: String,
    pub sekolah: String,
    pub jenjang: i32,
    pub logo_kiri: Option<String>,
    pub logo_kanan: Option<String>,
    pub anti_cheat_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivePeriod {
    pub id_tp: i32,
    pub tahun: String,
    pub id_smt: i32,
    pub smt: String,
    pub nama_smt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionBootstrap {
    pub user: AuthUser,
    pub csrf_token: String,
    pub setting: SchoolSettingSummary,
    pub active_period: Option<ActivePeriod>,
    pub default_cbt_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(length(min = 3, max = 50, message = "Username harus 3–50 karakter"))]
    pub username: String,
    #[validate(length(min = 4, max = 100, message = "Password harus 4–100 karakter"))]
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct ChangePasswordRequest {
    #[validate(length(min = 4, max = 100, message = "Password lama wajib diisi"))]
    pub old_password: String,
    #[validate(length(min = 6, max = 100, message = "Password baru minimal 6 karakter"))]
    pub new_password: String,
    #[validate(length(min = 6, max = 100, message = "Konfirmasi password minimal 6 karakter"))]
    pub confirm_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminUserRow {
    pub id: u32,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub active: bool,
    pub foto: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateAdminRequest {
    #[validate(length(min = 3, max = 50, message = "Username harus 3–50 karakter"))]
    pub username: String,
    #[validate(length(min = 2, max = 50, message = "Nama depan minimal 2 karakter"))]
    pub first_name: String,
    pub last_name: Option<String>,
    pub email: Option<String>,
    #[validate(length(min = 6, max = 100, message = "Password minimal 6 karakter"))]
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct EditAdminInfoRequest {
    #[validate(length(min = 2, max = 50, message = "Nama depan minimal 2 karakter"))]
    pub first_name: String,
    pub last_name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct ResetUserLoginRequest {
    pub username: Option<String>,
    #[validate(length(min = 4, max = 100, message = "Password baru minimal 4 karakter"))]
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuruUserRow {
    pub id_guru: i32,
    pub id_user: Option<i32>,
    pub nip: String,
    pub nama_guru: String,
    pub username: Option<String>,
    pub active: bool,
    #[serde(default)]
    pub login_attempts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiswaUserRow {
    pub id_siswa: i32,
    pub id_user: Option<u32>,
    pub nis: String,
    pub nama: String,
    pub nama_kelas: Option<String>,
    pub username: String,
    pub active: bool,
    pub status_induk: i32,
    #[serde(default)]
    pub login_attempts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleActiveRequest {
    pub active: bool,
    #[serde(default)]
    pub id_kelas: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkToggleActiveResponse {
    pub affected: u64,
    pub created: u64,
}
