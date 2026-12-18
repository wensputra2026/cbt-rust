use crate::auth::middleware::{
    extract_client_ip, extract_user_agent, RequireAdmin, RequireAdminOrGuru, RequireSiswa,
};
use crate::db::{auth_repo, school_extra_repo};
use crate::error::{AppError, AppResult};
use crate::excel_io::{build_rapor_legger_xlsx, xlsx_response};
use crate::image_upload::{extract_image_upload, save_uploaded_image};
use crate::state::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::auth::UserRole;
use cbt_shared::school_extra::{
    Base64ConvertResult, BukuIndukRow, DbManagerPayload, ElearningJadwalPayload, ElearningRekapRow,
    GuruProfileDto, LibraryItem, LogMateriRow, MateriPayload, RaporAdminSettingDto, RaporPayload,
    SafeClearLogRequest, SaveGuruProfileRequest, SaveJadwalMapelRequest, SaveKelasStrukturRequest,
    SaveLibraryRequest, SaveMateriTugasRequest, SaveNilaiMateriRequest, SaveRaporKkmRequest,
    SaveRaporNilaiRequest, SaveWaliCatatanRequest, SiswaSelfPayload, WaliPayload,
};
use chrono::Local;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;

// === PROFIL GURU & SISWA ===

pub async fn get_guru_profile(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<GuruProfileDto>>> {
    if sess.role != UserRole::Guru {
        return Err(AppError::Forbidden(
            "Halaman profil guru hanya untuk akun Guru.".into(),
        ));
    }
    let dto =
        school_extra_repo::get_guru_self_profile(&state.db, sess.user_id, &sess.username).await?;
    Ok(Json(ApiResponse::ok(dto, "OK")))
}

pub async fn post_guru_profile(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveGuruProfileRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    if sess.role != UserRole::Guru {
        return Err(AppError::Forbidden(
            "Halaman profil guru hanya untuk akun Guru.".into(),
        ));
    }
    school_extra_repo::save_guru_self_profile(&state.db, sess.user_id, &sess.username, &req)
        .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Profil guru diperbarui.")))
}

pub async fn post_guru_self_foto(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<String>>> {
    if sess.role != UserRole::Guru {
        return Err(AppError::Forbidden(
            "Unggah foto profil guru hanya untuk akun Guru.".into(),
        ));
    }
    let (bytes, ext, _) = extract_image_upload(multipart).await?;
    let uploads_root = PathBuf::from(&state.config.rust_uploads_dir);
    let rel_path = save_uploaded_image(
        &uploads_root,
        "foto_guru",
        &format!("u_{}", sess.user_id),
        ext,
        &bytes,
    )
    .await?;
    school_extra_repo::update_guru_self_foto(&state.db, sess.user_id, &sess.username, &rel_path)
        .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        "Mengunggah foto profil sendiri",
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        rel_path,
        "Foto profil berhasil diunggah.",
    )))
}

pub async fn get_siswa_profile(
    State(state): State<Arc<AppState>>,
    RequireSiswa(sess): RequireSiswa,
) -> AppResult<Json<ApiResponse<SiswaSelfPayload>>> {
    let payload = school_extra_repo::get_siswa_self_payload(&state.db, &sess.username).await?;
    Ok(Json(ApiResponse::ok(payload, "OK")))
}

// === WALI KELAS ===

#[derive(Debug, Deserialize)]
pub struct KelasOptQuery {
    pub id_kelas: Option<i32>,
}

pub async fn get_wali(
    State(state): State<Arc<AppState>>,
    Query(q): Query<KelasOptQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<WaliPayload>>> {
    let data = school_extra_repo::get_wali_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_kelas,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_wali_struktur(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveKelasStrukturRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::save_kelas_struktur(&state.db, sess.role, sess.user_id, &sess.username, &req)
        .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Struktur kelas disimpan.")))
}

pub async fn post_wali_catatan(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveWaliCatatanRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    let id =
        school_extra_repo::save_wali_catatan(&state.db, sess.role, sess.user_id, &sess.username, &req)
            .await?;
    Ok(Json(ApiResponse::ok(id, "Catatan wali disimpan.")))
}

pub async fn delete_wali_catatan(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::delete_wali_catatan(&state.db, sess.role, sess.user_id, &sess.username, id)
        .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Catatan wali dihapus.")))
}

// === E-LEARNING & KBM ===

pub async fn get_elearning_jadwal(
    State(state): State<Arc<AppState>>,
    Query(q): Query<KelasOptQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<ElearningJadwalPayload>>> {
    let data = school_extra_repo::get_elearning_jadwal(&state.db, q.id_kelas).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_elearning_jadwal(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveJadwalMapelRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    let id = school_extra_repo::save_elearning_jadwal(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Jadwal pelajaran disimpan.")))
}

pub async fn delete_elearning_jadwal(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::delete_elearning_jadwal(&state.db, id).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Jadwal pelajaran dihapus.")))
}

#[derive(Debug, Deserialize)]
pub struct JenisQuery {
    pub jenis: Option<i32>,
}

pub async fn get_materi_tugas(
    State(state): State<Arc<AppState>>,
    Query(q): Query<JenisQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<MateriPayload>>> {
    let data = school_extra_repo::list_materi_tugas(
        &state.db,
        q.jenis.unwrap_or(1),
        sess.role,
        sess.user_id,
        &sess.username,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_materi_tugas(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveMateriTugasRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    let id = school_extra_repo::save_materi_tugas(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(id, "Materi / Tugas disimpan.")))
}

pub async fn delete_materi_tugas(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::delete_materi_tugas(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id,
    )
    .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Materi / Tugas dihapus.")))
}

pub async fn get_libraries(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<LibraryItem>>>> {
    let list = school_extra_repo::list_libraries(&state.db).await?;
    Ok(Json(ApiResponse::ok(list, "OK")))
}

pub async fn post_library(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveLibraryRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    let id = school_extra_repo::save_library(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Pustaka digital disimpan.")))
}

pub async fn delete_library(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::delete_library(&state.db, id).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Pustaka dihapus.")))
}

pub async fn get_elearning_logs(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<LogMateriRow>>>> {
    let list = school_extra_repo::list_elearning_logs(&state.db).await?;
    Ok(Json(ApiResponse::ok(list, "OK")))
}

pub async fn post_elearning_nilai(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveNilaiMateriRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::save_nilai_materi(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Nilai materi/tugas disimpan.")))
}

pub async fn get_elearning_rekap(
    State(state): State<Arc<AppState>>,
    Query(q): Query<KelasOptQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<ElearningRekapRow>>>> {
    let list = school_extra_repo::get_elearning_rekap_siswa(&state.db, q.id_kelas).await?;
    Ok(Json(ApiResponse::ok(list, "OK")))
}

// === RAPOR & BUKU INDUK ===

#[derive(Debug, Deserialize)]
pub struct RaporQuery {
    pub id_kelas: Option<i32>,
    pub id_mapel: Option<i32>,
}

pub async fn get_rapor(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RaporQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<RaporPayload>>> {
    let data = school_extra_repo::get_rapor_payload(&state.db, q.id_kelas, q.id_mapel).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_rapor_setting(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<RaporAdminSettingDto>,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::save_rapor_setting(&state.db, &req).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Pengaturan rapor disimpan.")))
}

pub async fn post_rapor_kkm(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveRaporKkmRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::save_rapor_kkm(&state.db, &req).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("KKM & bobot rapor disimpan.")))
}

pub async fn post_rapor_nilai(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveRaporNilaiRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    school_extra_repo::save_rapor_nilai(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Nilai akhir rapor disimpan.")))
}

pub async fn get_rapor_export_xlsx(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RaporQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Response> {
    let data = school_extra_repo::get_rapor_payload(&state.db, q.id_kelas, q.id_mapel).await?;
    let bytes = build_rapor_legger_xlsx(&data.nilai_list).map_err(AppError::Internal)?;
    Ok(xlsx_response("legger_rapor.xlsx", bytes))
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

pub async fn get_buku_induk(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<BukuIndukRow>>>> {
    let rows = school_extra_repo::list_buku_induk(&state.db, q.q.as_deref().unwrap_or("")).await?;
    Ok(Json(ApiResponse::ok(rows, "OK")))
}

// === DATABASE MANAGER & SAFE LOG CLEANER ===

pub async fn get_db_manager(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DbManagerPayload>>> {
    let data = school_extra_repo::get_db_manager_payload(&state.db).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_db_inventory_csv(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Response> {
    let data = school_extra_repo::get_db_manager_payload(&state.db).await?;
    let mut csv = String::from("\u{FEFF}Table Name,Row Count,Size (KB)\n");
    for t in &data.tables {
        csv.push_str(&format!("{},{},{:.1}\n", t.table_name, t.row_count, t.data_kb));
    }
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"db_inventory_cbt.csv\""),
        ],
        csv,
    )
        .into_response())
}

pub async fn post_db_clear_logs(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SafeClearLogRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let cnt = school_extra_repo::safe_clear_transient_logs(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(
        cnt,
        format!("{cnt} baris log sementara berhasil dibersihkan."),
    )))
}

pub async fn get_db_backup_sql(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Response> {
    let sql = school_extra_repo::generate_sql_backup(&state.db).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        "Mengunduh backup lengkap SQL database",
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    let fname = format!("cbt_backup_{}.sql", Local::now().format("%Y%m%d_%H%M%S"));
    let disp = format!("attachment; filename=\"{fname}\"");
    let mut resp = (StatusCode::OK, sql).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/sql; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&disp) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(resp)
}

pub async fn post_db_convert_base64(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Base64ConvertResult>>> {
    let uploads_root = PathBuf::from(&state.config.rust_uploads_dir);
    let res = school_extra_repo::convert_base64_soals(&state.db, &uploads_root).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!(
            "Konversi Base64 soal: {} soal diproses, {} gambar disimpan ke file",
            res.converted_soals, res.converted_images
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    let msg = if res.converted_images == 0 {
        "Tidak ada gambar Base64 baru yang perlu dikonversi.".to_string()
    } else {
        format!(
            "Berhasil mengonversi {} gambar pada {} soal ke file fisik (/uploads/bank_soal/).",
            res.converted_images, res.converted_soals
        )
    };
    Ok(Json(ApiResponse::ok(res, msg)))
}
