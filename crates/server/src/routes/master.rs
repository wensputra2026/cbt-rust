use crate::auth::middleware::{extract_client_ip, extract_user_agent, RequireAdmin};
use crate::db::{auth_repo, guru_repo, kelas_repo, master_repo, siswa_repo};
use crate::docx_parser::{parse_guru_docx, parse_jurusan_docx, parse_mapel_docx};
use crate::error::{AppError, AppResult};
use crate::excel_io::{
    build_siswa_list_xlsx, extract_excel_upload, parse_guru_excel, parse_jurusan_excel,
    parse_mapel_excel, parse_siswa_excel, xlsx_response,
};
use crate::routes::cbt_bank::extract_docx_upload;
use crate::state::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use cbt_shared::api::{ApiResponse, PaginatedResponse};
use cbt_shared::cbt::MasterDocxImportResult;
use cbt_shared::master::{
    BulkCreateKelasRequest, BulkIdsRequest, CopySmt1Request, CreateAlumniRequest,
    DataAlumniPayload, DataGuruPayload, DataKelasPayload, DataMapelPayload, DataTahunPayload,
    EkstraItem, GenerateAlumniRequest, GuruJabatanDetailPayload, JurusanItem, KelasDetailPayload,
    KelasItem, KenaikanKelasRequest, SaveEkstraRequest, SaveGuruRequest, SaveJabatanGuruRequest,
    SaveJabatanLevelRequest, SaveJurusanRequest, SaveKelasRequest, SaveKelompokRequest,
    SaveMapelRequest, SaveSiswaRequest, SaveTahunRequest, SiswaDetail, SiswaListRow,
    UpdateAlumniRequest,
};
use serde::Deserialize;
use std::sync::Arc;
use validator::Validate;

// === TAHUN PELAJARAN & SEMESTER ===

pub async fn get_datatahun(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DataTahunPayload>>> {
    let data = master_repo::get_datatahun(&state.db).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_create_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveTahunRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = master_repo::create_tahun(&state.db, &req.tahun).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menambah tahun pelajaran {}", req.tahun.trim()),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(id, "Tahun pelajaran berhasil ditambahkan.")))
}

pub async fn put_update_tahun(
    State(state): State<Arc<AppState>>,
    Path(id_tp): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveTahunRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    req.validate()?;
    master_repo::update_tahun(&state.db, id_tp, &req.tahun).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Tahun pelajaran diperbarui.")))
}

pub async fn post_activate_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_tp): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    master_repo::activate_tahun(&state.db, id_tp).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengaktifkan tahun pelajaran ID {id_tp}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty("Tahun pelajaran aktif diperbarui.")))
}

pub async fn post_activate_semester(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_smt): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    master_repo::activate_semester(&state.db, id_smt).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengaktifkan semester ID {id_smt}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty("Semester aktif diperbarui.")))
}

pub async fn delete_tahun(
    State(state): State<Arc<AppState>>,
    Path(id_tp): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    master_repo::delete_tahun(&state.db, id_tp).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Tahun pelajaran dihapus.")))
}

// === MATA PELAJARAN & KELOMPOK ===

pub async fn get_datamapel(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DataMapelPayload>>> {
    let data = master_repo::get_datamapel(&state.db).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_kelompok(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveKelompokRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = master_repo::save_kelompok_mapel(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Kelompok mata pelajaran disimpan.")))
}

pub async fn delete_kelompok(
    State(state): State<Arc<AppState>>,
    Path(id_kel): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    master_repo::delete_kelompok_mapel(&state.db, id_kel).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Kelompok mata pelajaran dihapus.")))
}

pub async fn post_save_mapel(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveMapelRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = master_repo::save_mapel(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Mata pelajaran disimpan.")))
}

pub async fn post_bulk_delete_mapel(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let deleted = master_repo::delete_mapel_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        deleted,
        format!("{deleted} mata pelajaran berhasil dihapus."),
    )))
}

// === JURUSAN ===

pub async fn get_jurusan(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<JurusanItem>>>> {
    let items = master_repo::list_jurusan(&state.db).await?;
    Ok(Json(ApiResponse::ok(items, "OK")))
}

pub async fn post_save_jurusan(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveJurusanRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = master_repo::save_jurusan(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Data jurusan berhasil disimpan.")))
}

pub async fn post_bulk_delete_jurusan(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let deleted = master_repo::delete_jurusan_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        deleted,
        format!("{deleted} jurusan berhasil dihapus."),
    )))
}

// === IMPORT MASTER DATA VIA WORD (.DOCX) ===

pub async fn post_import_mapel_docx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_docx_upload(multipart).await?;
    let rows = parse_mapel_docx(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveMapelRequest {
            id_mapel: None,
            nama_mapel: r.nama_mapel.clone(),
            kode: r.kode.clone(),
            kelompok: "A".into(),
            urutan_tampil: None,
            status: Some(1),
            mapel_agama: Some("0".into()),
        };
        match master_repo::save_mapel(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Mapel '{}' dilewati: {}", r.nama_mapel, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} mata pelajaran dari Word ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} mata pelajaran berhasil diimpor dari Word."),
    )))
}

pub async fn post_import_jurusan_docx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_docx_upload(multipart).await?;
    let rows = parse_jurusan_docx(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveJurusanRequest {
            id_jurusan: None,
            nama_jurusan: r.nama_jurusan.clone(),
            kode_jurusan: r.kode_jurusan.clone(),
            mapel_peminatan: vec![],
            status: Some(1),
        };
        match master_repo::save_jurusan(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Jurusan '{}' dilewati: {}", r.nama_jurusan, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} jurusan dari Word ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} jurusan berhasil diimpor dari Word."),
    )))
}

pub async fn post_import_guru_docx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_docx_upload(multipart).await?;
    let rows = parse_guru_docx(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveGuruRequest {
            id_guru: None,
            nip: if r.nip.is_empty() { "-".into() } else { r.nip.clone() },
            nama_guru: r.nama_guru.clone(),
            kode_guru: (!r.kode_guru.is_empty()).then_some(r.kode_guru.clone()),
            username: Some(r.username.clone()),
            password: Some(r.password.clone()),
            email: None,
            no_hp: None,
            jenis_kelamin: Some("L".into()),
            agama: None,
            tempat_lahir: None,
            tgl_lahir: None,
            alamat_jalan: None,
            status_aktif: Some("Aktif".into()),
            create_account: Some(true),
        };
        match guru_repo::save_guru(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Guru '{}' ({}) dilewati: {}", r.nama_guru, r.username, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} guru dari Word ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} data guru berhasil diimpor dari Word."),
    )))
}

// === IMPORT & EKSPOR EXCEL (.XLSX / .XLS) MASTER DATA ===

pub async fn post_import_mapel_xlsx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_excel_upload(multipart).await?;
    let rows = parse_mapel_excel(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveMapelRequest {
            id_mapel: None,
            nama_mapel: r.nama_mapel.clone(),
            kode: r.kode.clone(),
            kelompok: "A".into(),
            urutan_tampil: None,
            status: Some(1),
            mapel_agama: Some("0".into()),
        };
        match master_repo::save_mapel(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Mapel '{}' dilewati: {}", r.nama_mapel, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} mata pelajaran dari Excel ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} mata pelajaran berhasil diimpor dari Excel."),
    )))
}

pub async fn post_import_jurusan_xlsx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_excel_upload(multipart).await?;
    let rows = parse_jurusan_excel(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveJurusanRequest {
            id_jurusan: None,
            nama_jurusan: r.nama_jurusan.clone(),
            kode_jurusan: r.kode_jurusan.clone(),
            mapel_peminatan: vec![],
            status: Some(1),
        };
        match master_repo::save_jurusan(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Jurusan '{}' dilewati: {}", r.nama_jurusan, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} jurusan dari Excel ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} jurusan berhasil diimpor dari Excel."),
    )))
}

pub async fn post_import_guru_xlsx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, _) = extract_excel_upload(multipart).await?;
    let rows = parse_guru_excel(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveGuruRequest {
            id_guru: None,
            nip: if r.nip.is_empty() { "-".into() } else { r.nip.clone() },
            nama_guru: r.nama_guru.clone(),
            kode_guru: (!r.kode_guru.is_empty()).then_some(r.kode_guru.clone()),
            username: Some(r.username.clone()),
            password: Some(r.password.clone()),
            email: None,
            no_hp: None,
            jenis_kelamin: Some("L".into()),
            agama: None,
            tempat_lahir: None,
            tgl_lahir: None,
            alamat_jalan: None,
            status_aktif: Some("Aktif".into()),
            create_account: Some(true),
        };
        match guru_repo::save_guru(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Guru '{}' ({}) dilewati: {}", r.nama_guru, r.username, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} guru dari Excel ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} data guru berhasil diimpor dari Excel."),
    )))
}

pub async fn post_import_siswa_xlsx(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<MasterDocxImportResult>>> {
    let (filename, bytes, id_kelas) = extract_excel_upload(multipart).await?;
    let rows = parse_siswa_excel(&bytes).map_err(AppError::BadRequest)?;
    let total_rows = rows.len();
    let mut inserted = 0usize;
    let mut skipped = 0usize;
    let mut warnings = Vec::new();

    for r in rows {
        let req = SaveSiswaRequest {
            id_siswa: None,
            nis: r.nis.clone(),
            nisn: r.nisn.clone(),
            nama: r.nama.clone(),
            jenis_kelamin: Some(r.jenis_kelamin),
            username: r.username.clone(),
            password: Some(r.password),
            kelas_awal: Some(r.kelas_awal),
            tahun_masuk: r.tahun_masuk,
            sekolah_asal: r.sekolah_asal,
            tempat_lahir: r.tempat_lahir,
            tanggal_lahir: r.tanggal_lahir,
            agama: r.agama,
            hp: r.hp,
            email: r.email,
            alamat: r.alamat,
            nama_ayah: r.nama_ayah,
            nama_ibu: r.nama_ibu,
            nama_wali: r.nama_wali,
            nik: None,
            warga_negara: Some("WNI".into()),
            id_kelas,
            status_induk: Some(1),
            create_account: Some(true),
        };
        match siswa_repo::save_siswa(&state.db, &req).await {
            Ok(_) => inserted += 1,
            Err(e) => {
                skipped += 1;
                warnings.push(format!("Siswa '{}' ({}) dilewati: {}", r.nama, r.nis, e));
            }
        }
    }

    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Import {} siswa dari Excel ({})", inserted, filename),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;

    Ok(Json(ApiResponse::ok(
        MasterDocxImportResult {
            filename,
            total_rows,
            inserted,
            skipped,
            warnings,
        },
        format!("{inserted} data siswa berhasil diimpor dari Excel."),
    )))
}

pub async fn get_siswa_export_xlsx(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SiswaQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Response> {
    let (items, _) = siswa_repo::list_siswa(
        &state.db,
        q.q.as_deref().unwrap_or(""),
        q.id_kelas,
        q.status,
        1,
        5000,
    )
    .await?;
    let bytes = build_siswa_list_xlsx(&items).map_err(AppError::Internal)?;
    Ok(xlsx_response("data_siswa.xlsx", bytes))
}

// === EKSTRAKURIKULER ===

pub async fn get_ekstra(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<EkstraItem>>>> {
    let items = master_repo::list_ekstra(&state.db).await?;
    Ok(Json(ApiResponse::ok(items, "OK")))
}

pub async fn post_save_ekstra(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveEkstraRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = master_repo::save_ekstra(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Ekstrakurikuler berhasil disimpan.")))
}

pub async fn delete_ekstra(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    master_repo::delete_ekstra(&state.db, id).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Ekstrakurikuler dihapus.")))
}

// === KELAS & KENAIKAN ===

#[derive(Debug, Deserialize)]
pub struct PeriodQuery {
    pub id_tp: Option<i32>,
    pub id_smt: Option<i32>,
}

pub async fn get_kelas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DataKelasPayload>>> {
    let payload = kelas_repo::get_datakelas_payload(&state.db).await?;
    Ok(Json(ApiResponse::ok(payload, "OK")))
}

pub async fn get_kelas_by_period(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PeriodQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<KelasItem>>>> {
    let id_tp = q.id_tp.unwrap_or(0);
    let id_smt = q.id_smt.unwrap_or(1);
    let list = kelas_repo::list_kelas_by_period(&state.db, id_tp, id_smt).await?;
    Ok(Json(ApiResponse::ok(list, "OK")))
}

pub async fn get_kelas_detail(
    State(state): State<Arc<AppState>>,
    Path(id_kelas): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<KelasDetailPayload>>> {
    let detail = kelas_repo::get_kelas_detail(&state.db, id_kelas).await?;
    Ok(Json(ApiResponse::ok(detail, "OK")))
}

pub async fn post_save_kelas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveKelasRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = kelas_repo::save_kelas(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Data kelas berhasil disimpan.")))
}

pub async fn post_bulk_create_kelas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkCreateKelasRequest>,
) -> AppResult<Json<ApiResponse<usize>>> {
    let mut created = 0usize;
    for item in &req.items {
        item.validate()?;
        kelas_repo::save_kelas(&state.db, item).await?;
        created += 1;
    }
    Ok(Json(ApiResponse::ok(
        created,
        format!("{created} kelas berhasil dibuat."),
    )))
}

pub async fn delete_kelas(
    State(state): State<Arc<AppState>>,
    Path(id_kelas): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    kelas_repo::delete_kelas(&state.db, id_kelas).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Kelas berhasil dihapus.")))
}

pub async fn post_copy_smt1(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<CopySmt1Request>,
) -> AppResult<Json<ApiResponse<(u64, u64)>>> {
    let res = kelas_repo::copy_kelas_from_smt1(&state.db, req.kelas_ids.as_deref()).await?;
    Ok(Json(ApiResponse::ok(
        res,
        format!("Berhasil menyalin {} kelas dan {} siswa dari Semester 1.", res.0, res.1),
    )))
}

pub async fn post_kenaikan_kelas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<KenaikanKelasRequest>,
) -> AppResult<Json<ApiResponse<(u64, u64)>>> {
    let res = kelas_repo::process_kenaikan_kelas(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(
        res,
        format!("Kenaikan diproses: {} siswa naik kelas, {} siswa lulus.", res.0, res.1),
    )))
}

// === SISWA ===

#[derive(Debug, Deserialize)]
pub struct SiswaQuery {
    pub q: Option<String>,
    pub id_kelas: Option<i32>,
    pub status: Option<i32>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn get_siswa_list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SiswaQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<PaginatedResponse<SiswaListRow>>>> {
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(25).clamp(1, 200);
    let (mut items, total) = siswa_repo::list_siswa(
        &state.db,
        q.q.as_deref().unwrap_or(""),
        q.id_kelas,
        q.status,
        page,
        per_page,
    )
    .await?;
    for item in &mut items {
        item.foto = siswa_repo::resolve_siswa_foto_url(
            item.foto.as_deref(),
            &state.config.rust_uploads_dir,
            &state.config.legacy_uploads_dir,
        );
    }
    let total_pages = (total.div_ceil(per_page as u64)).max(1) as u32;
    Ok(Json(ApiResponse::ok(
        PaginatedResponse {
            items,
            total,
            page,
            per_page,
            total_pages,
        },
        "OK",
    )))
}

pub async fn get_siswa_detail(
    State(state): State<Arc<AppState>>,
    Path(id_siswa): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<SiswaDetail>>> {
    let mut detail = siswa_repo::get_siswa_detail(&state.db, id_siswa).await?;
    detail.foto = siswa_repo::resolve_siswa_foto_url(
        detail.foto.as_deref(),
        &state.config.rust_uploads_dir,
        &state.config.legacy_uploads_dir,
    );
    Ok(Json(ApiResponse::ok(detail, "OK")))
}

pub async fn post_save_siswa(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveSiswaRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = siswa_repo::save_siswa(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Data siswa berhasil disimpan.")))
}

pub async fn post_bulk_delete_siswa(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<BulkIdsRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let deleted = siswa_repo::delete_siswa_ids(&state.db, &req.ids).await?;
    Ok(Json(ApiResponse::ok(
        deleted,
        format!("{deleted} siswa berhasil dihapus."),
    )))
}

// === ALUMNI ===

#[derive(Debug, Deserialize)]
pub struct AlumniQuery {
    pub filter: Option<i32>,
    pub tahun: Option<i32>,
    pub tahun_lulus: Option<i32>,
    pub kelas: Option<String>,
    pub q: Option<String>,
}

pub async fn get_alumni_list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AlumniQuery>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DataAlumniPayload>>> {
    let filter = q.filter.unwrap_or(2);
    let tahun = q.tahun.or(q.tahun_lulus);
    let payload = siswa_repo::get_dataalumni_payload(
        &state.db,
        filter,
        tahun,
        q.kelas.as_deref(),
        q.q.as_deref().unwrap_or(""),
    )
    .await?;
    Ok(Json(ApiResponse::ok(payload, "OK")))
}

pub async fn post_create_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<CreateAlumniRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = siswa_repo::create_alumni(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menambahkan data alumni manual: {} (ID {})", req.nama, id),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(id, "Data alumni berhasil ditambahkan.")))
}

pub async fn post_generate_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<GenerateAlumniRequest>,
) -> AppResult<Json<ApiResponse<u64>>> {
    let count = siswa_repo::generate_alumni(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Generate data alumni: {count} siswa diluluskan"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        count,
        format!("{count} siswa berhasil diluluskan ke Data Alumni."),
    )))
}

pub async fn post_update_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<UpdateAlumniRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    siswa_repo::update_alumni(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Memperbarui data kelulusan alumni siswa ID {}", req.id_siswa),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty("Data kelulusan alumni berhasil diperbarui.")))
}

pub async fn post_batalkan_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    siswa_repo::batalkan_alumni(&state.db, id_siswa).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Membatalkan status alumni siswa ID {id_siswa} (diaktifkan kembali)"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Data alumni berhasil diaktifkan kembali, silakan masukkan kembali ke dalam kelas.",
    )))
}

pub async fn post_delete_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    siswa_repo::delete_alumni(&state.db, id_siswa).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        3,
        &format!("Menonaktifkan/menghapus data alumni siswa ID {id_siswa} (status buku_induk = 0)"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Data alumni berhasil dihapus (dinonaktifkan).",
    )))
}

// === GURU & JABATAN ===

pub async fn get_guru_payload(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<DataGuruPayload>>> {
    let data = guru_repo::get_dataguru_payload(&state.db).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn post_save_guru(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveGuruRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = guru_repo::save_guru(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Data guru berhasil disimpan.")))
}

pub async fn delete_guru(
    State(state): State<Arc<AppState>>,
    Path(id_guru): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    guru_repo::delete_guru(&state.db, id_guru).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Data guru dihapus.")))
}

pub async fn get_guru_jabatan_detail(
    State(state): State<Arc<AppState>>,
    Path(id_guru): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<GuruJabatanDetailPayload>>> {
    let detail = guru_repo::get_guru_jabatan_detail(&state.db, id_guru).await?;
    Ok(Json(ApiResponse::ok(detail, "OK")))
}

pub async fn post_save_jabatan_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveJabatanGuruRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    guru_repo::save_jabatan_guru(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengedit jabatan guru ID {}", req.id_guru),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Jabatan & penugasan mapel/ekstra guru berhasil disimpan.",
    )))
}

pub async fn post_copy_jabatan_before(
    State(state): State<Arc<AppState>>,
    Path(id_guru): Path<i32>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    guru_repo::copy_jabatan_from_before(&state.db, id_guru).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Menyalin jabatan guru ID {id_guru} dari semester sebelumnya"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Jabatan & mapel dari semester sebelumnya berhasil disalin.",
    )))
}

pub async fn post_save_jabatan_level(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveJabatanLevelRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = guru_repo::save_jabatan_level(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Menyimpan level jabatan ID {id}: {}", req.level.trim()),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(id, "Level jabatan berhasil disimpan.")))
}

pub async fn delete_jabatan_level(
    State(state): State<Arc<AppState>>,
    Path(id_level): Path<i32>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    guru_repo::delete_jabatan_level(&state.db, id_level).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        5,
        &format!("Menghapus level jabatan ID {id_level}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Level jabatan berhasil dihapus.",
    )))
}

// === UPLOAD FOTO SISWA & GURU ===

pub async fn post_upload_siswa_foto(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<String>>> {
    let (bytes, ext, _) = crate::image_upload::extract_image_upload(multipart).await?;
    let uploads_root = std::path::PathBuf::from(&state.config.rust_uploads_dir);
    let rel_path = crate::image_upload::save_uploaded_image(
        &uploads_root,
        "foto_siswa",
        &format!("siswa_{id_siswa}"),
        ext,
        &bytes,
    )
    .await?;
    siswa_repo::update_siswa_foto(&state.db, id_siswa, Some(&rel_path)).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengunggah foto siswa ID {id_siswa}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(rel_path, "Foto siswa berhasil diunggah.")))
}

pub async fn delete_siswa_foto(
    State(state): State<Arc<AppState>>,
    Path(id_siswa): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    siswa_repo::update_siswa_foto(&state.db, id_siswa, None).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Foto siswa dihapus.")))
}

pub async fn post_upload_guru_foto(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_guru): Path<i32>,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<String>>> {
    let (bytes, ext, _) = crate::image_upload::extract_image_upload(multipart).await?;
    let uploads_root = std::path::PathBuf::from(&state.config.rust_uploads_dir);
    let rel_path = crate::image_upload::save_uploaded_image(
        &uploads_root,
        "foto_guru",
        &format!("guru_{id_guru}"),
        ext,
        &bytes,
    )
    .await?;
    guru_repo::update_guru_foto(&state.db, id_guru, Some(&rel_path)).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengunggah foto guru ID {id_guru}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(rel_path, "Foto guru berhasil diunggah.")))
}

pub async fn delete_guru_foto(
    State(state): State<Arc<AppState>>,
    Path(id_guru): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    guru_repo::update_guru_foto(&state.db, id_guru, None).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Foto guru dihapus.")))
}
