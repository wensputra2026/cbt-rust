use crate::auth::middleware::{extract_client_ip, extract_user_agent, RequireAdmin, RequireAdminOrGuru};
use crate::db::{auth_repo, cbt_setup_repo};
use crate::error::AppResult;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::cbt_setup::{
    CbtAlokasiPayload, CbtJenisItem, CbtPengawasPayload, CbtRuangItem, CbtSesiItem,
    GenerateNomorPesertaRequest, NomorPesertaPayload, ResetNomorPesertaRequest, SaveAlokasiRequest,
    SaveCbtJenisRequest, SaveCbtRuangRequest, SaveCbtSesiRequest, SaveNomorPesertaRequest,
    SavePengawasRequest, SaveSesiSiswaRequest, SaveTokenRequest, SesiSiswaPayload,
};
use cbt_shared::dashboard::TokenInfo;
use cbt_shared::master::BulkIdsRequest;
use serde::Deserialize;
use std::sync::Arc;
use validator::Validate;

// === 1. JENIS UJIAN ===

pub async fn get_jenis(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<Vec<CbtJenisItem>>>> {
    let items = cbt_setup_repo::list_cbt_jenis(&state.db).await?;
    Ok(Json(ApiResponse::ok(items, "OK")))
}

pub async fn post_save_jenis(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveCbtJenisRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = cbt_setup_repo::save_cbt_jenis(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Jenis ujian disimpan.")))
}

pub async fn post_delete_jenis(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::delete_cbt_jenis_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} jenis ujian berhasil dihapus."),
    )))
}

// === 2. SESI UJIAN ===

pub async fn get_sesi(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<Vec<CbtSesiItem>>>> {
    let items = cbt_setup_repo::list_cbt_sesi(&state.db).await?;
    Ok(Json(ApiResponse::ok(items, "OK")))
}

pub async fn post_save_sesi(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveCbtSesiRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = cbt_setup_repo::save_cbt_sesi(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Sesi ujian disimpan.")))
}

pub async fn post_delete_sesi(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::delete_cbt_sesi_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} sesi ujian berhasil dihapus."),
    )))
}

// === 3. RUANG UJIAN ===

pub async fn get_ruang(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<Vec<CbtRuangItem>>>> {
    let items = cbt_setup_repo::list_cbt_ruang(&state.db).await?;
    Ok(Json(ApiResponse::ok(items, "OK")))
}

pub async fn post_save_ruang(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveCbtRuangRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = cbt_setup_repo::save_cbt_ruang(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Ruang ujian disimpan.")))
}

pub async fn post_delete_ruang(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::delete_cbt_ruang_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} ruang ujian berhasil dihapus."),
    )))
}

// === 4. NOMOR PESERTA ===

#[derive(Debug, Deserialize)]
pub struct KelasQuery {
    pub id_kelas: Option<i32>,
}

pub async fn get_nomor_peserta(
    State(state): State<Arc<AppState>>,
    Query(q): Query<KelasQuery>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<NomorPesertaPayload>>> {
    let data = cbt_setup_repo::get_nomor_peserta_payload(&state.db, q.id_kelas).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_nomor_peserta(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveNomorPesertaRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::save_nomor_peserta(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menyimpan {count} nomor peserta ujian"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} nomor peserta berhasil disimpan."),
    )))
}

pub async fn post_generate_nomor_peserta(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<GenerateNomorPesertaRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::generate_nomor_peserta(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Generate otomatis {count} nomor peserta ujian"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} nomor peserta berhasil digenerate."),
    )))
}

pub async fn post_reset_nomor_peserta(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<ResetNomorPesertaRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::reset_nomor_peserta(&state.db, &req.kelas_ids).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} nomor peserta berhasil direset."),
    )))
}

// === 5. ATUR RUANG / SESI SISWA ===

pub async fn get_sesi_siswa(
    State(state): State<Arc<AppState>>,
    Query(q): Query<KelasQuery>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<SesiSiswaPayload>>> {
    let data = cbt_setup_repo::get_sesi_siswa_payload(&state.db, q.id_kelas).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_sesi_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveSesiSiswaRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::save_sesi_siswa(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengatur ruang & sesi {count} siswa"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        count,
        format!("Ruang & sesi {count} siswa berhasil disimpan."),
    )))
}

// === 6. ALOKASI WAKTU ===

#[derive(Debug, Deserialize)]
pub struct JadwalFilterQuery {
    pub id_jenis: Option<i32>,
    pub tanggal: Option<String>,
}

pub async fn get_alokasi(
    State(state): State<Arc<AppState>>,
    Query(q): Query<JadwalFilterQuery>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CbtAlokasiPayload>>> {
    let data =
        cbt_setup_repo::get_alokasi_payload(&state.db, q.id_jenis, q.tanggal.as_deref()).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_alokasi(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveAlokasiRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::save_alokasi(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("Alokasi waktu {count} jadwal diperbarui."),
    )))
}

// === 7. PENGAWAS ===

pub async fn get_pengawas(
    State(state): State<Arc<AppState>>,
    Query(q): Query<JadwalFilterQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<CbtPengawasPayload>>> {
    let data =
        cbt_setup_repo::get_pengawas_payload(&state.db, q.id_jenis, q.tanggal.as_deref()).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_pengawas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SavePengawasRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_setup_repo::save_pengawas(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} penugasan pengawas disimpan."),
    )))
}

// === 8. TOKEN UJIAN CSPRNG ===

pub async fn get_token_manage(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<TokenInfo>>> {
    let tok = cbt_setup_repo::get_or_rotate_token(&state.db, true).await?;
    Ok(Json(ApiResponse::ok(tok, "OK")))
}

pub async fn post_save_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveTokenRequest>,
) -> AppResult<Json<ApiResponse<TokenInfo>>> {
    let tok = cbt_setup_repo::save_token_settings(&state.db, &req).await?;
    let desc = if req.force_new {
        format!("Generate token CSPRNG baru (auto={})", req.auto)
    } else {
        format!("Memperbarui pengaturan token (auto={}, jarak={}m)", req.auto, req.jarak_menit)
    };
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &desc,
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(tok, "Token ujian berhasil diperbarui.")))
}
