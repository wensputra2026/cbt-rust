use crate::auth::middleware::{
    check_rate_limit, extract_client_ip, extract_user_agent, RequireSiswa,
};
use crate::db::cbt_exam_repo;
use crate::error::AppResult;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::cbt::{
    ExamConfirmInfo, ExamSessionState, FinishExamRequest, FinishExamResponse, LogPelanggaranRequest,
    LogPelanggaranResponse, SaveJawabanRequest, SaveJawabanResponse, StartExamRequest,
    StudentNilaiRow,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
pub struct ResumeQuery {
    pub nomor: Option<i32>,
}

pub async fn get_exam_confirm(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireSiswa(sess): RequireSiswa,
) -> AppResult<Json<ApiResponse<ExamConfirmInfo>>> {
    let info = cbt_exam_repo::confirm_exam(&state.db, &sess.username, id_jadwal).await?;
    Ok(Json(ApiResponse::ok(info, "OK")))
}

pub async fn post_start_exam(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireSiswa(sess): RequireSiswa,
    Json(req): Json<StartExamRequest>,
) -> AppResult<Json<ApiResponse<ExamSessionState>>> {
    let ip = extract_client_ip(&headers);
    check_rate_limit(&state, &format!("exam_start:u:{}", sess.user_id), 20, 60)?;
    check_rate_limit(&state, &format!("exam_start:ip:{ip}"), 60, 60)?;
    let exam_state = cbt_exam_repo::start_or_resume_exam(
        &state,
        &sess.session_id,
        &sess.username,
        req.id_jadwal,
        req.token.as_deref(),
        1,
        true,
        &ip,
        &extract_user_agent(&headers),
    )
    .await?;
    Ok(Json(ApiResponse::ok(exam_state, "Ujian siap dikerjakan.")))
}

pub async fn get_exam_question(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    Query(q): Query<ResumeQuery>,
    headers: HeaderMap,
    RequireSiswa(sess): RequireSiswa,
) -> AppResult<Json<ApiResponse<ExamSessionState>>> {
    // HIGH-04: GET tidak boleh memulai attempt baru (read-only resume saja).
    let exam_state = cbt_exam_repo::start_or_resume_exam(
        &state,
        &sess.session_id,
        &sess.username,
        id_jadwal,
        None,
        q.nomor.unwrap_or(1).max(1),
        false,
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await?;
    Ok(Json(ApiResponse::ok(exam_state, "OK")))
}

pub async fn post_save_jawaban(
    State(state): State<Arc<AppState>>,
    RequireSiswa(sess): RequireSiswa,
    Json(req): Json<SaveJawabanRequest>,
) -> AppResult<Json<ApiResponse<SaveJawabanResponse>>> {
    let res =
        cbt_exam_repo::save_jawaban_atomic(&state, &sess.session_id, &sess.username, &req).await?;
    Ok(Json(ApiResponse::ok(res, "Jawaban tersimpan.")))
}

pub async fn post_log_pelanggaran(
    State(state): State<Arc<AppState>>,
    RequireSiswa(sess): RequireSiswa,
    Json(req): Json<LogPelanggaranRequest>,
) -> AppResult<Json<ApiResponse<LogPelanggaranResponse>>> {
    let res = cbt_exam_repo::record_pelanggaran(
        &state.db,
        &sess.username,
        req.id_jadwal,
        &req.kind,
        &req.detail,
    )
    .await?;
    Ok(Json(ApiResponse::ok(res, "Tercatat.")))
}

pub async fn post_finish_exam(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireSiswa(sess): RequireSiswa,
    Json(req): Json<FinishExamRequest>,
) -> AppResult<Json<ApiResponse<FinishExamResponse>>> {
    // HIGH-05: Timeout ditentukan 100% oleh server (rem_sec <= 0), bukan klaim klien force_timeout.
    let res = cbt_exam_repo::finish_exam_atomic(
        &state,
        &sess.session_id,
        &sess.username,
        req.id_jadwal,
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await?;
    Ok(Json(ApiResponse::ok(res, "Ujian telah selesai dikumpulkan.")))
}

pub async fn get_student_nilai(
    State(state): State<Arc<AppState>>,
    RequireSiswa(sess): RequireSiswa,
) -> AppResult<Json<ApiResponse<Vec<StudentNilaiRow>>>> {
    let list = cbt_exam_repo::list_student_nilai(&state.db, &sess.username).await?;
    Ok(Json(ApiResponse::ok(list, "OK")))
}
