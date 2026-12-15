use crate::auth::middleware::{RequireAdmin, RequireAdminOrGuru};
use crate::db::cbt_eval_repo;
use crate::error::{AppError, AppResult};
use crate::excel_io::{
    build_analisis_xlsx, build_nilai_cbt_xlsx, build_rekap_all_xlsx, build_rekap_single_xlsx,
    xlsx_response,
};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::cbt_eval::{
    AntiCheatMonitorPayload, CbtAnalisisPayload, CbtNilaiPayload, CbtRekapPayload,
    CbtStatusPayload, CetakPayload, KopAbsensiData, KopBeritaData, KopKartuData,
    KoreksiSiswaPayload, RekapSiswaRow, SaveKoreksiRequest, StatusActionRequest,
    ToggleAntiCheatRequest,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
pub struct StatusFilterQuery {
    pub id_jadwal: Option<i32>,
    pub id_ruang: Option<i32>,
    pub id_sesi: Option<i32>,
    pub id_kelas: Option<i32>,
}

pub async fn get_status(
    State(state): State<Arc<AppState>>,
    Query(q): Query<StatusFilterQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CbtStatusPayload>>> {
    let data = cbt_eval_repo::get_status_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
        q.id_ruang,
        q.id_sesi,
        q.id_kelas,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

fn csv_safe_cell(raw: &str) -> String {
    let trimmed_start = raw.trim_start();
    let needs_quote_prefix = trimmed_start
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let prefixed = if needs_quote_prefix {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    prefixed.replace('"', "\"\"")
}

pub async fn post_status_action(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<StatusActionRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = cbt_eval_repo::apply_status_action(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        count,
        format!("Aksi berhasil diterapkan ke {count} peserta."),
    )))
}

#[derive(Debug, Deserialize)]
pub struct ScopeQuery {
    pub scope: Option<String>,
}

pub async fn get_anticheat_monitoring(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ScopeQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<AntiCheatMonitorPayload>>> {
    let data = cbt_eval_repo::get_anticheat_monitor(&state.db, q.scope.as_deref().unwrap_or("today")).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_toggle_anticheat(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<ToggleAntiCheatRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_eval_repo::toggle_anticheat_global(&state.db, req.active).await?;
    Ok(Json(ApiResponse::<()>::ok_empty(if req.active {
        "Anti-Cheat Global diaktifkan."
    } else {
        "Anti-Cheat Global dinonaktifkan."
    })))
}

// === NILAI & KOREKSI ===

#[derive(Debug, Deserialize)]
pub struct NilaiFilterQuery {
    pub id_jadwal: Option<i32>,
    pub id_kelas: Option<i32>,
}

pub async fn get_nilai(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NilaiFilterQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CbtNilaiPayload>>> {
    let data = cbt_eval_repo::get_nilai_payload(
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

pub async fn get_nilai_export_csv(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NilaiFilterQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let data = cbt_eval_repo::get_nilai_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
        q.id_kelas,
    )
    .await?;

    let mut csv = String::from("\u{FEFF}No,NIS,Nama Siswa,Kelas,No. Peserta,PG Benar,Nilai PG,Kompleks,Jodohkan,Isian,Esai,Potongan,Skor Akhir\n");
    for (i, r) in data.rows.iter().enumerate() {
        csv.push_str(&format!(
            "{},\"{}\",\"{}\",\"{}\",\"{}\",{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}\n",
            i + 1,
            csv_safe_cell(&r.nis),
            csv_safe_cell(&r.nama),
            csv_safe_cell(&r.nama_kelas),
            csv_safe_cell(&r.nomor_peserta),
            r.pg_benar,
            r.pg_nilai,
            r.kompleks_nilai,
            r.jodohkan_nilai,
            r.isian_nilai,
            r.essai_nilai,
            r.potongan,
            r.skor_total
        ));
    }

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"hasil_ujian_cbt.csv\""),
        ],
        csv,
    )
        .into_response())
}

pub async fn get_nilai_export_xlsx(
    State(state): State<Arc<AppState>>,
    Query(q): Query<NilaiFilterQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let data = cbt_eval_repo::get_nilai_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
        q.id_kelas,
    )
    .await?;
    let title = q
        .id_jadwal
        .and_then(|id| data.jadwal_list.iter().find(|j| j.id_jadwal == id))
        .map(|j| format!("HASIL UJIAN {} — {} ({})", j.kode_jenis, j.bank_kode, j.nama_mapel))
        .unwrap_or_else(|| "HASIL UJIAN CBT".to_string());
    let bytes = build_nilai_cbt_xlsx(&data.rows, &title).map_err(AppError::Internal)?;
    Ok(xlsx_response("hasil_ujian_cbt.xlsx", bytes))
}

pub async fn get_koreksi_detail(
    State(state): State<Arc<AppState>>,
    Path(id_cbt_siswa): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<KoreksiSiswaPayload>>> {
    let data = cbt_eval_repo::get_koreksi_siswa(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_cbt_siswa,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_koreksi(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<SaveKoreksiRequest>,
) -> AppResult<Json<ApiResponse<f64>>> {
    let skor = cbt_eval_repo::save_koreksi(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        &req,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        skor,
        format!("Koreksi disimpan. Skor akhir: {skor:.2}"),
    )))
}

// === ANALISIS BUTIR SOAL ===

#[derive(Debug, Deserialize)]
pub struct JadwalIdQuery {
    pub id_jadwal: Option<i32>,
}

pub async fn get_analisis(
    State(state): State<Arc<AppState>>,
    Query(q): Query<JadwalIdQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CbtAnalisisPayload>>> {
    let data = cbt_eval_repo::get_analisis_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_analisis_export_xlsx(
    State(state): State<Arc<AppState>>,
    Query(q): Query<JadwalIdQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let data = cbt_eval_repo::get_analisis_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_jadwal,
    )
    .await?;
    let summary = data
        .summary
        .ok_or_else(|| AppError::BadRequest("Pilih jadwal ujian untuk mengekspor analisis butir.".into()))?;
    let fname = format!("analisis_butir_{}.xlsx", summary.bank_kode);
    let bytes = build_analisis_xlsx(&summary).map_err(AppError::Internal)?;
    Ok(xlsx_response(&fname, bytes))
}

// === REKAP NILAI ===

pub async fn get_rekap(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CbtRekapPayload>>> {
    let data =
        cbt_eval_repo::get_rekap_payload(&state.db, sess.role, sess.user_id, &sess.username)
            .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_run_rekap(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<u64>>> {
    let cnt = cbt_eval_repo::run_rekap_jadwal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_jadwal,
    )
    .await?;
    Ok(Json(ApiResponse::ok(
        cnt,
        format!("Berhasil merekap {cnt} data peserta ujian."),
    )))
}

pub async fn get_rekap_siswa(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<Vec<RekapSiswaRow>>>> {
    let rows = cbt_eval_repo::list_rekap_siswa(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_jadwal,
    )
    .await?;
    Ok(Json(ApiResponse::ok(rows, "OK")))
}

pub async fn get_rekap_export_single_xlsx(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let payload =
        cbt_eval_repo::get_rekap_payload(&state.db, sess.role, sess.user_id, &sess.username)
            .await?;
    let meta = payload
        .rekap_list
        .into_iter()
        .find(|r| r.id_jadwal == id_jadwal)
        .ok_or_else(|| AppError::NotFound("Data rekap jadwal tidak ditemukan.".into()))?;
    let srows = cbt_eval_repo::list_rekap_siswa(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_jadwal,
    )
    .await?;
    let fname = format!("rekap_cbt_{}.xlsx", meta.kode_bank);
    let bytes = build_rekap_single_xlsx(&meta, &srows).map_err(AppError::Internal)?;
    Ok(xlsx_response(&fname, bytes))
}

pub async fn get_rekap_export_all_xlsx(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Response> {
    let payload =
        cbt_eval_repo::get_rekap_payload(&state.db, sess.role, sess.user_id, &sess.username)
            .await?;
    let mut sheets = Vec::with_capacity(payload.rekap_list.len());
    for meta in payload.rekap_list {
        let srows = cbt_eval_repo::list_rekap_siswa(
            &state.db,
            sess.role,
            sess.user_id,
            &sess.username,
            meta.id_jadwal,
        )
        .await?;
        sheets.push((meta, srows));
    }
    let bytes = build_rekap_all_xlsx(&sheets).map_err(AppError::Internal)?;
    Ok(xlsx_response("rekap_semua_ujian_cbt.xlsx", bytes))
}

pub async fn delete_rekap(
    State(state): State<Arc<AppState>>,
    Path(id_jadwal): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_eval_repo::delete_rekap_jadwal(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        id_jadwal,
    )
    .await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Rekap jadwal dihapus.")))
}

// === CETAK ADMINISTRASI CBT ===

#[derive(Debug, Deserialize)]
pub struct CetakQuery {
    pub id_kelas: Option<i32>,
    pub id_ruang: Option<i32>,
    pub id_sesi: Option<i32>,
}

pub async fn get_cetak(
    State(state): State<Arc<AppState>>,
    Query(q): Query<CetakQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<CetakPayload>>> {
    let data = cbt_eval_repo::get_cetak_payload(
        &state.db,
        sess.role,
        sess.user_id,
        &sess.username,
        q.id_kelas,
        q.id_ruang,
        q.id_sesi,
    )
    .await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_kop_kartu(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<KopKartuData>,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_eval_repo::save_kop_kartu(&state.db, &req).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Kop Kartu Peserta disimpan.")))
}

pub async fn post_save_kop_absensi(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<KopAbsensiData>,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_eval_repo::save_kop_absensi(&state.db, &req).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Kop Daftar Hadir disimpan.")))
}

pub async fn post_save_kop_berita(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<KopBeritaData>,
) -> AppResult<Json<ApiResponse<()>>> {
    cbt_eval_repo::save_kop_berita(&state.db, &req).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Kop Berita Acara disimpan.")))
}
