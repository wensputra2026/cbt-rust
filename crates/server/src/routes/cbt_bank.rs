use crate::auth::middleware::{extract_client_ip, extract_user_agent, RequireAdminOrGuru};
use crate::db::{auth_repo, cbt_bank_repo};
use crate::docx_parser::{build_bank_soals_docx, build_docx_preview};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::cbt::{
    AktivasiPayload, BankDetailPayload, BankSoalPayload, BulkActivateRequest,
    DocxImportCommitResult, DocxImportPreview, JadwalPayload, ReorderSoalsRequest,
    SaveBankSoalRequest, SaveJadwalRequest, SaveSelectedSoalsRequest, SaveSoalRequest,
    TambahSoalRequest, TambahSoalResult, UploadMediaResult,
};
use cbt_shared::master::BulkIdsRequest;
use chrono::Local;
use rand::Rng;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use validator::Validate;

pub async fn extract_docx_upload(mut multipart: Multipart) -> AppResult<(String, Vec<u8>, String)> {
    let mut filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut mode = "replace".to_string();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal membaca multipart upload: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "mode" {
            if let Ok(txt) = field.text().await {
                if !txt.trim().is_empty() {
                    mode = txt.trim().to_ascii_lowercase();
                }
            }
        } else if name == "file" || name == "upload_file" || file_bytes.is_none() {
            if let Some(fname) = field.file_name() {
                filename = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca berkas .docx: {e}")))?;
            if !data.is_empty() {
                file_bytes = Some(data.to_vec());
            }
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Berkas Word (.docx) wajib diunggah.".into()))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err(AppError::BadRequest(
            "Ukuran berkas .docx melebihi batas maksimal 20 MB.".into(),
        ));
    }
    if bytes.len() < 4 || &bytes[0..2] != b"PK" {
        return Err(AppError::BadRequest(
            "Format berkas tidak valid. Harap unggah file Microsoft Word (.docx), bukan .doc lama."
                .into(),
        ));
    }
    if !filename.is_empty() && !filename.to_ascii_lowercase().ends_with(".docx") {
        return Err(AppError::BadRequest(
            "Ekstensi file harus .docx (format Office Open XML).".into(),
        ));
    }
    if filename.is_empty() {
        filename = "import.docx".into();
    }
    Ok((filename, bytes, mode))
}

// === BANK SOAL ===

#[derive(Debug, Deserialize)]
pub struct BankListQuery {
    pub id_tp: Option<i32>,
    pub id_smt: Option<i32>,
}

pub async fn get_bank_list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BankListQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<BankSoalPayload>>> {
    let data = cbt_bank_repo::get_bank_soal_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_tp,
        q.id_smt,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_bank(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveBankSoalRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = cbt_bank_repo::save_bank_soal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(id, "Bank soal berhasil disimpan.")))
}

pub async fn post_delete_banks(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let deleted = cbt_bank_repo::delete_bank_soal_ids(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req.ids,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        deleted,
        format!("{deleted} bank soal berhasil dihapus."),
    )))
}

pub async fn get_bank_detail(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<BankDetailPayload>>> {
    let detail = cbt_bank_repo::get_bank_detail(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
    )
    .await?;
    Ok(Json(ApiResponse::ok(detail, "OK")))
}

pub async fn post_save_selected_soals(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveSelectedSoalsRequest>,
) -> AppResult<Json<ApiResponse<usize>>> {
    let updated = cbt_bank_repo::save_selected_soals(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        &req,
    )
    .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Menyimpan {updated} soal terpilih pada bank soal ID {id_bank}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        updated,
        format!("{updated} soal terpilih berhasil disimpan."),
    )))
}

pub async fn post_reorder_soals(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<ReorderSoalsRequest>,
) -> AppResult<Json<ApiResponse<usize>>> {
    let count = cbt_bank_repo::reorder_soals(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("Urutan {count} nomor soal berhasil diperbarui."),
    )))
}

pub async fn post_copy_bank(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<i32>>> {
    let new_id = cbt_bank_repo::copy_bank_soal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
    )
    .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menyalin bank soal ID {id_bank} menjadi ID {new_id}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        new_id,
        "Bank soal berhasil disalin ke periode aktif.",
    )))
}

pub async fn get_bank_export_docx(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let detail = cbt_bank_repo::get_bank_detail(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
    )
    .await?;
    let safe_name = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect()
    };
    let filename = format!(
        "Soal_{}_{}_Kls_{}.docx",
        safe_name(&detail.bank.bank_kode),
        safe_name(&detail.bank.nama_mapel),
        safe_name(&detail.bank.bank_level)
    );
    let bytes = build_bank_soals_docx(&detail).map_err(AppError::Internal)?;
    Ok((
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

pub async fn post_tambah_soal(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<TambahSoalRequest>,
) -> AppResult<Json<ApiResponse<TambahSoalResult>>> {
    let created = cbt_bank_repo::tambah_soal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        req.jenis,
    )
    .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!(
            "Menambah slot soal nomor {} jenis {} pada bank ID {}",
            created.nomor_soal, created.jenis, id_bank
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        created,
        "Slot butir soal baru berhasil ditambahkan.",
    )))
}

pub async fn post_upload_soal_media(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
    mut multipart: Multipart,
) -> AppResult<Json<ApiResponse<UploadMediaResult>>> {
    let mut orig_name = String::new();
    let mut content_type = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal membaca multipart media: {e}")))?
    {
        if let Some(fname) = field.file_name() {
            orig_name = fname.to_string();
        }
        if let Some(ct) = field.content_type() {
            content_type = ct.to_string();
        }
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::BadRequest(format!("Gagal membaca berkas media: {e}")))?;
        if !data.is_empty() {
            file_bytes = Some(data.to_vec());
            break;
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Pilih file gambar/audio/video untuk diunggah.".into()))?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::BadRequest(
            "Ukuran file media maksimal 10 MB.".into(),
        ));
    }

    let ext = std::path::Path::new(&orig_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (safe_ext, mime) = match ext.as_str() {
        "jpg" | "jpeg" => ("jpg", "image/jpeg"),
        "png" => ("png", "image/png"),
        "gif" => ("gif", "image/gif"),
        "webp" => ("webp", "image/webp"),
        "mp3" => ("mp3", "audio/mpeg"),
        "ogg" => ("ogg", "audio/ogg"),
        "wav" => ("wav", "audio/wav"),
        "mp4" => ("mp4", "video/mp4"),
        "webm" => ("webm", "video/webm"),
        _ => {
            return Err(AppError::BadRequest(
                "Format file tidak didukung. Gunakan jpg, png, gif, webp, mp3, ogg, wav, mp4, atau webm."
                    .into(),
            ));
        }
    };

    // Validasi magic bytes dasar untuk gambar agar mencegah unggahan polyglot/script
    let magic_ok = match safe_ext {
        "png" => bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]),
        "jpg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "gif" => bytes.starts_with(b"GIF8"),
        "webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        _ => true,
    };
    if !magic_ok {
        return Err(AppError::BadRequest(
            "Isi berkas gambar tidak cocok dengan ekstensinya.".into(),
        ));
    }

    let rand_hex: String = {
        let mut rng = rand::thread_rng();
        let v: u32 = rng.gen_range(0..=u32::MAX);
        format!("{v:08x}")
    };
    let stamp = Local::now().format("%Y%m%d%H%M%S");
    let fname = format!("file_{stamp}_{rand_hex}.{safe_ext}");
    let dir = PathBuf::from(&state.config.rust_uploads_dir).join("bank_soal");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menyiapkan folder upload bank_soal: {e}")))?;
    let dest = dir.join(&fname);
    tokio::fs::write(&dest, &bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menyimpan berkas media: {e}")))?;

    let rel_path = format!("uploads/bank_soal/{fname}");
    let url = format!("/{rel_path}");
    let final_mime = if content_type.is_empty() {
        mime.to_string()
    } else {
        content_type
    };
    Ok(Json(ApiResponse::ok(
        UploadMediaResult {
            url,
            rel_path,
            mime: final_mime,
            filename: fname,
        },
        "Media soal berhasil diunggah.",
    )))
}

pub async fn post_save_soal(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveSoalRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    let id = cbt_bank_repo::save_soal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(id, "Butir soal berhasil disimpan.")))
}

pub async fn delete_soal(
    State(state): State<Arc<AppState>>,
    Path(id_soal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_bank_repo::delete_soal(&state.db, sess.role, sess.user_id, &sess.username, id_soal).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Butir soal dihapus.")))
}

pub async fn post_import_docx_preview(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<DocxImportPreview>>> {
    let _ = cbt_bank_repo::verify_bank_write_access(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
    )
    .await?;
    let (filename, bytes, _) = extract_docx_upload(multipart).await?;
    let preview = tokio::task::spawn_blocking(move || build_docx_preview(filename, &bytes))
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menjalankan parser .docx: {e}")))?
        .map_err(AppError::BadRequest)?;
    Ok(Json(ApiResponse::ok(
        preview,
        "Preview file Word (.docx) berhasil dibaca.",
    )))
}

pub async fn post_import_docx_commit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<DocxImportCommitResult>>> {
    let (filename, bytes, mode) = extract_docx_upload(multipart).await?;
    let replace_existing = mode != "append";
    let uploads_root = PathBuf::from(&state.config.rust_uploads_dir);

    let res = cbt_bank_repo::import_docx_soals_into_bank(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        &bytes,
        replace_existing,
        &uploads_root,
    )
    .await?;

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!(
            "Mengimpor {} soal dari Word ({}) ke Bank ID {}",
            res.inserted, filename, id_bank
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        res,
        "Impor soal dari file Word (.docx) berhasil disimpan.",
    )))
}

// === JADWAL UJIAN ===

pub async fn get_jadwal_list(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<JadwalPayload>>> {
    let data = cbt_bank_repo::get_jadwal_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_jadwal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveJadwalRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = cbt_bank_repo::save_jadwal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menyimpan jadwal ujian ID {id}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(id, "Jadwal ujian berhasil disimpan.")))
}

pub async fn post_toggle_jadwal(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<bool>>> {
    let active = cbt_bank_repo::toggle_jadwal_status(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_jadwal,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        active,
        if active {
            "Jadwal ujian diaktifkan."
        } else {
            "Jadwal ujian dinonaktifkan."
        },
    )))
}

pub async fn post_delete_jadwals(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let deleted = cbt_bank_repo::delete_jadwal_ids(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req.ids,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        deleted,
        format!("{deleted} jadwal ujian berhasil dihapus."),
    )))
}

// === AKTIVASI PESERTA ===

#[derive(Debug, Deserialize)]
pub struct RuangSesiQuery {
    pub id_ruang: Option<i32>,
    pub id_sesi: Option<i32>,
}

pub async fn get_aktivasi(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RuangSesiQuery>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<AktivasiPayload>>> {
    let data = cbt_bank_repo::get_aktivasi_payload(&state.db, q.id_ruang, q.id_sesi).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_bulk_activate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<BulkActivateRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_bank_repo::bulk_activate_peserta(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!(
            "{} {} peserta ujian",
            if req.active { "Mengaktifkan" } else { "Menonaktifkan" },
            count
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} akun peserta berhasil diperbarui."),
    )))
}
