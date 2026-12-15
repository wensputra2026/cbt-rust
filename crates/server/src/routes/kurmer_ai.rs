use crate::ai::generator::{
    approve_drafts_to_bank, approve_single_draft_by_id, delete_draft, generate_ai_tp_drafts,
    generate_drafts_for_bank, generate_single_preview_for_editor, get_bank_drafts_payload,
    update_draft,
};
use crate::ai::llm_client::get_ai_provider_status;
use crate::auth::middleware::{extract_client_ip, extract_user_agent, RequireAdminOrGuru};
use crate::db::{auth_repo, kurmer_repo};
use crate::error::{AppError, AppResult};
use crate::excel_io::build_rekap_tp_xlsx;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::auth::UserRole;
use cbt_shared::kurmer_ai::{
    AiBankDraftsPayload, AiProviderStatus, AiQuestionDraftItem, AiTpDraftItem, ApproveDraftResult,
    BatchSaveTpRequest, BatchSaveTpResult, GenerateAiQuestionsRequest, GenerateAiTpRequest,
    RekapTpPayload, SaveItemOverrideRequest, SaveTpKurmerRequest, TpKurmerPayload,
    TriggerAiGradeRequest, TriggerAiGradeResult, UpdateAiDraftRequest,
};
use serde::Deserialize;
use std::sync::Arc;
use validator::Validate;

// === 1. MASTER TUJUAN PEMBELAJARAN (TP) KURIKULUM MERDEKA ===

#[derive(Debug, Deserialize)]
pub struct TpListQuery {
    pub id_mapel: Option<i32>,
    pub level_kelas: Option<String>,
}

pub async fn get_tp_kurmer(
    State(state): State<Arc<AppState>>,
    Query(q): Query<TpListQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<TpKurmerPayload>>> {
    let data = kurmer_repo::list_tp_kurmer(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_mapel,
        q.level_kelas.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_tp_kurmer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveTpKurmerRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = kurmer_repo::save_tp_kurmer(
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
        4,
        &format!("Menyimpan TP Kurikulum Merdeka '{}'", req.kode_tp.trim()),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        id,
        "Tujuan Pembelajaran berhasil disimpan.",
    )))
}

pub async fn delete_tp_kurmer(
    State(state): State<Arc<AppState>>,
    Path(id_tp_kurmer): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    kurmer_repo::delete_tp_kurmer(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_tp_kurmer,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        (),
        "Tujuan Pembelajaran berhasil dihapus.",
    )))
}

pub async fn post_generate_ai_tp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<GenerateAiTpRequest>,
) -> AppResult<Json<ApiResponse<Vec<AiTpDraftItem>>>> {
    req.validate()?;
    let drafts =
        generate_ai_tp_drafts(&state, sess.role, sess.user_id, &sess.username, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!(
            "AI menyusun {} draf TP Kurikulum Merdeka (mapel #{}, kelas {})",
            drafts.len(),
            req.id_mapel,
            req.level_kelas.trim()
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        drafts,
        "Draf Tujuan Pembelajaran dari AI siap ditinjau. Periksa/edit terlebih dahulu sebelum disimpan.",
    )))
}

pub async fn post_batch_save_tp_kurmer(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<BatchSaveTpRequest>,
) -> AppResult<Json<ApiResponse<BatchSaveTpResult>>> {
    for item in &req.items {
        item.validate()?;
    }
    let res = kurmer_repo::save_tp_kurmer_batch(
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
        4,
        &format!("Menyimpan paket {} TP Kurikulum Merdeka", res.saved_count),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    let msg = if res.skipped_duplicates.is_empty() {
        format!(
            "{} Tujuan Pembelajaran berhasil disimpan.",
            res.saved_count
        )
    } else {
        format!(
            "{} TP disimpan; {} kode dilewati karena sudah ada ({}).",
            res.saved_count,
            res.skipped_duplicates.len(),
            res.skipped_duplicates.join(", ")
        )
    };
    Ok(Json(ApiResponse::ok(res, msg)))
}

// === 2. REKAP CAPAIAN PER TP (e-RAPOR KURIKULUM MERDEKA) ===

#[derive(Debug, Deserialize)]
pub struct RekapTpQuery {
    pub id_jadwal: Option<i32>,
    pub id_kelas: Option<i32>,
}

pub async fn get_rekap_tp(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RekapTpQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<RekapTpPayload>>> {
    let data = kurmer_repo::get_rekap_tp_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
        q.id_kelas,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_rekap_tp_export_xlsx(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RekapTpQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let data = kurmer_repo::get_rekap_tp_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
        q.id_kelas,
    )
    .await?;
    let title = data
        .jadwal_list
        .iter()
        .find(|j| Some(j.id_jadwal) == q.id_jadwal)
        .map(|j| format!("REKAP CAPAIAN TP e-RAPOR — {} ({})", j.nama_mapel, j.bank_kode))
        .unwrap_or_else(|| "REKAP CAPAIAN TUJUAN PEMBELAJARAN (KURIKULUM MERDEKA)".into());
    let bytes = build_rekap_tp_xlsx(&data, &title).map_err(AppError::Internal)?;
    let filename = format!("rekap_tp_erapor_jadwal_{}.xlsx", q.id_jadwal.unwrap_or(0));
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            .parse()
            .unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{filename}\"")
            .parse()
            .unwrap(),
    );
    Ok((StatusCode::OK, headers, bytes).into_response())
}

// === 3. AI GENERATOR BANK SOAL (STAGING DRAFT -> REVIEW -> APPROVE) ===

pub async fn get_ai_status(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<AiProviderStatus>>> {
    let st = get_ai_provider_status(&state).await?;
    Ok(Json(ApiResponse::ok(st, "OK")))
}

pub async fn get_bank_ai_drafts(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<AiBankDraftsPayload>>> {
    let data =
        get_bank_drafts_payload(&state, sess.role, sess.user_id, &sess.username, id_bank).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_generate_ai_drafts(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<GenerateAiQuestionsRequest>,
) -> AppResult<Json<ApiResponse<Vec<AiQuestionDraftItem>>>> {
    req.validate()?;
    let created = generate_drafts_for_bank(
        &state,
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
        &format!(
            "AI menghasilkan {} draft soal untuk bank #{} (menunggu review guru)",
            created.len(),
            id_bank
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        created,
        "Draft soal AI berhasil dibuat. Tinjau dan setujui terlebih dahulu sebelum masuk Bank Soal.",
    )))
}

pub async fn post_assist_one_soal(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<GenerateAiQuestionsRequest>,
) -> AppResult<Json<ApiResponse<AiQuestionDraftItem>>> {
    req.validate()?;
    let preview = generate_single_preview_for_editor(
        &state,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        preview,
        "Draf soal AI dimuat ke editor. Periksa lalu klik 'Simpan Soal' untuk menyetujui & menyimpan ke Bank Soal.",
    )))
}

pub async fn put_update_ai_draft(
    State(state): State<Arc<AppState>>,
    Path(id_draft): Path<i64>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<UpdateAiDraftRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    update_draft(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_draft,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        (),
        "Perubahan draft soal AI berhasil disimpan.",
    )))
}

pub async fn delete_ai_draft(
    State(state): State<Arc<AppState>>,
    Path(id_draft): Path<i64>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    delete_draft(&state.db, sess.role, sess.user_id, &sess.username, id_draft).await?;
    Ok(Json(ApiResponse::ok((), "Draft soal AI ditolak dan dihapus.")))
}

pub async fn post_approve_single_draft(
    State(state): State<Arc<AppState>>,
    Path(id_draft): Path<i64>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<ApproveDraftResult>>> {
    let res = approve_single_draft_by_id(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_draft,
    )
    .await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Menyetujui draft AI #{id_draft} masuk ke Bank Soal"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        res,
        "Draft disetujui dan disimpan ke Bank Soal aktif.",
    )))
}

pub async fn post_approve_all_drafts(
    State(state): State<Arc<AppState>>,
    Path(id_bank): Path<i32>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<ApproveDraftResult>>> {
    let res = approve_drafts_to_bank(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_bank,
        None,
    )
    .await?;
    let count = res.approved_count;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Approve All {count} draft AI ke bank soal #{id_bank}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        res,
        format!("{count} draft disetujui dan dipindahkan ke Bank Soal aktif."),
    )))
}

// === 4. KOREKSI PER BUTIR, TEACHER MANUAL OVERRIDE & AI RE-GRADE ===

async fn verify_attempt_access(
    state: &AppState,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_cbt_siswa: i32,
) -> AppResult<i32> {
    let row = sqlx::query(
        "SELECT cs.id_jadwal, b.bank_guru_id
         FROM cbt_siswa cs
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         WHERE cs.id_cbt_siswa = ? LIMIT 1",
    )
    .bind(id_cbt_siswa)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let gid = crate::db::cbt_bank_repo::resolve_guru_id_for_user(&state.db, user_id, username)
            .await?
            .ok_or_else(|| AppError::Forbidden("Akun guru belum terhubung.".into()))?;
        if crate::db::get_opt_i32(&row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak mengoreksi pengerjaan siswa pada bank soal guru lain.".into(),
            ));
        }
    }
    Ok(crate::db::get_i32(&row, "id_jadwal"))
}

pub async fn post_save_item_override(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveItemOverrideRequest>,
) -> AppResult<Json<ApiResponse<f64>>> {
    let _ = verify_attempt_access(
        &state,
        sess.role,
        sess.user_id,
        &sess.username,
        req.id_cbt_siswa,
    )
    .await?;
    let total = kurmer_repo::save_item_manual_override(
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
        4,
        &format!(
            "Teacher override skor butir soal #{} pada attempt #{} -> {:.2}",
            req.id_soal, req.id_cbt_siswa, req.skor_final
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        total,
        format!("Skor butir soal disimpan & dikunci guru. Nilai akhir baru: {total:.2}"),
    )))
}

pub async fn post_trigger_ai_regrade(
    State(state): State<Arc<AppState>>,
    Path(id_cbt_siswa): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<TriggerAiGradeRequest>,
) -> AppResult<Json<ApiResponse<TriggerAiGradeResult>>> {
    let id_jadwal = verify_attempt_access(
        &state,
        sess.role,
        sess.user_id,
        &sess.username,
        id_cbt_siswa,
    )
    .await?;

    let status = get_ai_provider_status(&state).await?;
    if !status.configured {
        return Err(AppError::BadRequest(
            "Layanan AI belum dikonfigurasi. Lengkapi AI_API_KEY di .env atau gunakan AI_PROVIDER=ollama."
                .into(),
        ));
    }

    let _job_id = kurmer_repo::enqueue_ai_grading_job(
        &state.db,
        id_cbt_siswa,
        id_jadwal,
        req.id_soal.filter(|&v| v > 0),
    )
    .await?;
    state.ai_grading_notify.notify_one();

    let res = TriggerAiGradeResult {
        queued_jobs: 1,
        message: "Antrean koreksi esai AI telah dijadwalkan di latar belakang. Muat ulang dalam beberapa detik untuk melihat hasil.".into(),
    };
    Ok(Json(ApiResponse::ok(res, "Antrean AI Auto-Grading dijadwalkan.")))
}
