use crate::auth::{check_csrf, current_user, extract_ip, forbidden_response};
use crate::excel::xlsx_response;
use crate::security::hash_password;
use crate::state::AppState;
use crate::templates::{redirect_flash, redirect_to, render_view};
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use minijinja::context;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::Arc;

// ============================================================================
// 1. EDIT TAHUN PELAJARAN (/datatahun/{id}/edit)
// ============================================================================

#[derive(Deserialize)]
pub struct EditTahunForm {
    pub _csrf: Option<String>,
    pub nama_tahun: String,
    pub semester: String,
    pub tanggal_mulai: Option<String>,
    pub tanggal_selesai: Option<String>,
}

pub async fn post_edit_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditTahunForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datatahun", "err", "Token CSRF tidak valid.");
    }
    let sem = if f.semester.eq_ignore_ascii_case("genap") { "genap" } else { "ganjil" };
    let tm = f.tanggal_mulai.as_deref().filter(|s| !s.trim().is_empty());
    let ts = f.tanggal_selesai.as_deref().filter(|s| !s.trim().is_empty());
    match sqlx::query(
        "UPDATE tahun_pelajaran SET nama_tahun=?, semester=?, tanggal_mulai=?, tanggal_selesai=? WHERE id=?",
    )
    .bind(f.nama_tahun.trim()).bind(sem).bind(tm).bind(ts).bind(id)
    .execute(&state.db).await {
        Ok(_) => redirect_flash("/datatahun", "ok", "Data tahun pelajaran berhasil diperbarui."),
        Err(e) => redirect_flash("/datatahun", "err", &format!("Gagal memperbarui tahun pelajaran: {e}")),
    }
}

// ============================================================================
// 2. EDIT, AKTIFKAN & AKSI MASSAL MAPEL (/datamapel/...)
// ============================================================================

#[derive(Deserialize)]
pub struct EditMapelForm {
    pub _csrf: Option<String>,
    pub kode_mapel: String,
    pub nama_mapel: String,
    pub kelompok: Option<String>,
    pub kkm: Option<i32>,
    pub status_aktif: Option<i8>,
}

pub async fn post_edit_mapel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditMapelForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datamapel", "err", "Token CSRF tidak valid.");
    }
    let kode = f.kode_mapel.trim().to_uppercase();
    let nama = f.nama_mapel.trim();
    let kel = f.kelompok.as_deref().unwrap_or("Umum").trim();
    let kkm = f.kkm.unwrap_or(75).clamp(0, 100);
    let st = if f.status_aktif.unwrap_or(1) == 1 { 1i8 } else { 0i8 };
    match sqlx::query(
        "UPDATE mata_pelajaran SET kode_mapel=?, nama_mapel=?, kelompok=?, kkm=?, status_aktif=? WHERE id=?",
    )
    .bind(&kode).bind(nama).bind(kel).bind(kkm).bind(st).bind(id)
    .execute(&state.db).await {
        Ok(_) => redirect_flash("/datamapel", "ok", &format!("Mata pelajaran {nama} berhasil diperbarui.")),
        Err(e) => redirect_flash("/datamapel", "err", &format!("Gagal memperbarui mapel: {e}")),
    }
}

pub async fn post_aktifkan_mapel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("UPDATE mata_pelajaran SET status_aktif = 1 WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/datamapel", "ok", "Mata pelajaran diaktifkan kembali.")
}

#[derive(Deserialize)]
pub struct BulkActionForm {
    pub _csrf: Option<String>,
    pub aksi: String,
    pub ids: Option<String>,
}

pub async fn post_aksi_massal_mapel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<BulkActionForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datamapel", "err", "Token CSRF tidak valid.");
    }
    let ids: Vec<u64> = f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if ids.is_empty() {
        return redirect_flash("/datamapel", "err", "Pilih minimal satu mata pelajaran terlebih dahulu.");
    }
    let st: i8 = if f.aksi == "aktifkan" { 1 } else { 0 };
    for id in &ids {
        let _ = sqlx::query("UPDATE mata_pelajaran SET status_aktif = ? WHERE id = ?")
            .bind(st).bind(*id).execute(&state.db).await;
    }
    redirect_flash(
        "/datamapel",
        "ok",
        &format!("{} mata pelajaran berhasil {}.", ids.len(), if st == 1 { "diaktifkan" } else { "dinonaktifkan" }),
    )
}

// ============================================================================
// 3. EDIT & HAPUS MASSAL JURUSAN (/datajurusan/...)
// ============================================================================

#[derive(Deserialize)]
pub struct EditJurusanForm {
    pub _csrf: Option<String>,
    pub kode_jurusan: String,
    pub nama_jurusan: String,
    pub keterangan: Option<String>,
}

pub async fn post_edit_jurusan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditJurusanForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datajurusan", "err", "Token CSRF tidak valid.");
    }
    match sqlx::query(
        "UPDATE jurusan SET kode_jurusan=?, nama_jurusan=?, keterangan=? WHERE id=?",
    )
    .bind(f.kode_jurusan.trim().to_uppercase())
    .bind(f.nama_jurusan.trim())
    .bind(f.keterangan.as_deref().unwrap_or("").trim())
    .bind(id)
    .execute(&state.db).await {
        Ok(_) => redirect_flash("/datajurusan", "ok", "Data jurusan berhasil diperbarui."),
        Err(e) => redirect_flash("/datajurusan", "err", &format!("Gagal memperbarui jurusan: {e}")),
    }
}

pub async fn post_hapus_massal_jurusan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<BulkActionForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datajurusan", "err", "Token CSRF tidak valid.");
    }
    let ids: Vec<u64> = f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if ids.is_empty() {
        return redirect_flash("/datajurusan", "err", "Pilih minimal satu jurusan terlebih dahulu.");
    }
    let mut terhapus = 0;
    for id in ids {
        if let Ok(r) = sqlx::query("DELETE FROM jurusan WHERE id = ?").bind(id).execute(&state.db).await {
            terhapus += r.rows_affected();
        }
    }
    redirect_flash("/datajurusan", "ok", &format!("{terhapus} jurusan berhasil dihapus."))
}

// ============================================================================
// 4. EDIT & AKSI MASSAL SISWA (/datasiswa/{id}/edit, /datasiswa/aksi-massal)
// ============================================================================

pub async fn get_edit_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }

    let row: Option<(u64, u64, String, String, String, String, String, String, String, Option<u64>, String, i8)> = sqlx::query_as(
        "SELECT s.id, u.id, u.nama_lengkap, u.nama_pengguna, COALESCE(u.email,''),
                s.nis, COALESCE(s.nisn,''), COALESCE(s.nomor_peserta,''), CAST(s.jenis_kelamin AS CHAR),
                s.kelas_id, s.ruang_ujian, s.status_aktif
         FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id
         WHERE s.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(r) = row else {
        return redirect_flash("/datasiswa", "err", "Data siswa tidak ditemukan.");
    };
    let siswa = (r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9.unwrap_or(0), r.10, r.11);

    let daftar_kelas: Vec<(u64, String, String, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas, k.tingkat, tp.nama_tahun
         FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id
         WHERE k.status_aktif = 1
         ORDER BY tp.status_aktif DESC, FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/datasiswa_edit.html",
        &format!("Edit Siswa — {}", siswa.2),
        "datasiswa",
        Some(&user),
        context! { siswa => siswa, daftar_kelas => daftar_kelas },
    ).await
}

#[derive(Deserialize)]
pub struct EditSiswaForm {
    pub _csrf: Option<String>,
    pub nama_lengkap: String,
    pub nama_pengguna: String,
    pub email: Option<String>,
    pub nis: String,
    pub nisn: Option<String>,
    pub nomor_peserta: Option<String>,
    pub jenis_kelamin: String,
    pub kelas_id: Option<u64>,
    pub ruang_ujian: Option<String>,
    pub status_aktif: Option<i8>,
    pub kata_sandi_baru: Option<String>,
}

pub async fn post_edit_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditSiswaForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let back = format!("/datasiswa/{id}/edit");
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let Some(uid) = sqlx::query_scalar::<_, u64>("SELECT pengguna_id FROM siswa WHERE id = ?")
        .bind(id).fetch_optional(&state.db).await.ok().flatten()
    else {
        return redirect_flash("/datasiswa", "err", "Siswa tidak ditemukan.");
    };

    let st = if f.status_aktif.unwrap_or(1) == 1 { 1i8 } else { 0i8 };
    let jk = if f.jenis_kelamin == "P" { "P" } else { "L" };
    let kid = f.kelas_id.filter(|v| *v > 0);

    if let Err(e) = sqlx::query(
        "UPDATE pengguna SET nama_lengkap=?, nama_pengguna=?, email=?, status_aktif=? WHERE id=?",
    )
    .bind(f.nama_lengkap.trim())
    .bind(f.nama_pengguna.trim())
    .bind(f.email.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(st).bind(uid)
    .execute(&state.db).await {
        return redirect_flash(&back, "err", &format!("Gagal memperbarui akun siswa: {e}"));
    }

    if let Some(pw) = f.kata_sandi_baru.as_deref().map(str::trim).filter(|s| s.len() >= 6) {
        if let Ok(h) = hash_password(pw) {
            let _ = sqlx::query("UPDATE pengguna SET kata_sandi = ? WHERE id = ?").bind(&h).bind(uid).execute(&state.db).await;
        }
    }

    if let Err(e) = sqlx::query(
        "UPDATE siswa SET kelas_id=?, nis=?, nisn=?, nomor_peserta=?, jenis_kelamin=?, ruang_ujian=?, status_aktif=? WHERE id=?",
    )
    .bind(kid)
    .bind(f.nis.trim())
    .bind(f.nisn.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(f.nomor_peserta.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(jk)
    .bind(f.ruang_ujian.as_deref().unwrap_or("").trim())
    .bind(st).bind(id)
    .execute(&state.db).await {
        return redirect_flash(&back, "err", &format!("Gagal memperbarui biodata siswa: {e}"));
    }

    redirect_flash("/datasiswa", "ok", &format!("Data siswa {} berhasil diperbarui.", f.nama_lengkap.trim()))
}

pub async fn post_aksi_massal_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<BulkActionForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datasiswa", "err", "Token CSRF tidak valid.");
    }
    let ids: Vec<u64> = f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if ids.is_empty() {
        return redirect_flash("/datasiswa", "err", "Centang minimal satu siswa terlebih dahulu.");
    }
    let tahun_skrg = chrono::Utc::now().format("%Y").to_string().parse::<i32>().unwrap_or(2026);
    let mut diproses = 0;

    match f.aksi.as_str() {
        "lulus" | "pindah" | "keluar" => {
            let label = match f.aksi.as_str() {
                "pindah" => "Pindah",
                "keluar" => "Keluar",
                _ => "Lulus",
            };
            for sid in &ids {
                let _ = sqlx::query(
                    "INSERT INTO alumni (nis, nisn, nama_lengkap, kelas_terakhir, jurusan_terakhir, tahun_lulus, status_lanjut)
                     SELECT s.nis, COALESCE(s.nisn,''), u.nama_lengkap, COALESCE(k.nama_kelas,'-'), COALESCE(k.jurusan,'Umum'), ?, ?
                     FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id LEFT JOIN kelas k ON k.id = s.kelas_id
                     WHERE s.id = ?",
                ).bind(tahun_skrg).bind(label).bind(*sid).execute(&state.db).await;
                let _ = sqlx::query(
                    "UPDATE siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id SET s.status_aktif = 0, u.status_aktif = 0 WHERE s.id = ?",
                ).bind(*sid).execute(&state.db).await;
                diproses += 1;
            }
            state.catat_log(Some(&user), "aksi_massal_siswa", "datasiswa", &format!("Set {label} untuk {diproses} siswa"), &extract_ip(&headers)).await;
            redirect_flash("/datasiswa", "ok", &format!("{diproses} siswa berhasil ditandai sebagai {label} dan dipindahkan ke Data Alumni."))
        }
        "aktifkan" | "nonaktifkan" => {
            let st: i8 = if f.aksi == "aktifkan" { 1 } else { 0 };
            for sid in &ids {
                let _ = sqlx::query(
                    "UPDATE siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id SET s.status_aktif = ?, u.status_aktif = ? WHERE s.id = ?",
                ).bind(st).bind(st).bind(*sid).execute(&state.db).await;
                diproses += 1;
            }
            redirect_flash("/datasiswa", "ok", &format!("{diproses} siswa berhasil {}.", if st == 1 { "diaktifkan" } else { "dinonaktifkan" }))
        }
        "hapus" => {
            for sid in &ids {
                if let Some(uid) = sqlx::query_scalar::<_, u64>("SELECT pengguna_id FROM siswa WHERE id = ?").bind(*sid).fetch_optional(&state.db).await.ok().flatten() {
                    let _ = sqlx::query("DELETE FROM pengguna WHERE id = ?").bind(uid).execute(&state.db).await;
                    diproses += 1;
                }
            }
            redirect_flash("/datasiswa", "ok", &format!("{diproses} data siswa berhasil dihapus."))
        }
        _ => redirect_flash("/datasiswa", "err", "Aksi massal tidak dikenali."),
    }
}

// ============================================================================
// 5. EDIT PROFILE & JABATAN GURU (/dataguru/{id}/edit, /dataguru/{id}/jabatan)
// ============================================================================

pub async fn get_edit_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }

    let row: Option<(u64, u64, String, String, String, String, String, String, String, String, i8)> = sqlx::query_as(
        "SELECT g.id, u.id, u.nama_lengkap, u.nama_pengguna, COALESCE(u.email,''),
                COALESCE(g.nip,''), COALESCE(g.nuptk,''), CAST(g.jenis_kelamin AS CHAR),
                g.status_kepegawaian, g.jabatan, g.status_aktif
         FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(guru) = row else {
        return redirect_flash("/dataguru", "err", "Data guru tidak ditemukan.");
    };

    render_view(
        &state,
        &headers,
        "pages/dataguru_edit.html",
        &format!("Edit Profil Guru — {}", guru.2),
        "dataguru",
        Some(&user),
        context! { guru => guru },
    ).await
}

#[derive(Deserialize)]
pub struct EditGuruForm {
    pub _csrf: Option<String>,
    pub nama_lengkap: String,
    pub nama_pengguna: String,
    pub email: Option<String>,
    pub nip: Option<String>,
    pub nuptk: Option<String>,
    pub jenis_kelamin: String,
    pub status_kepegawaian: Option<String>,
    pub jabatan: Option<String>,
    pub status_aktif: Option<i8>,
    pub kata_sandi_baru: Option<String>,
}

pub async fn post_edit_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditGuruForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let back = format!("/dataguru/{id}/edit");
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let Some(uid) = sqlx::query_scalar::<_, u64>("SELECT pengguna_id FROM guru WHERE id = ?")
        .bind(id).fetch_optional(&state.db).await.ok().flatten()
    else {
        return redirect_flash("/dataguru", "err", "Guru tidak ditemukan.");
    };
    let st = if f.status_aktif.unwrap_or(1) == 1 { 1i8 } else { 0i8 };
    let jk = if f.jenis_kelamin == "P" { "P" } else { "L" };

    if let Err(e) = sqlx::query(
        "UPDATE pengguna SET nama_lengkap=?, nama_pengguna=?, email=?, status_aktif=? WHERE id=?",
    )
    .bind(f.nama_lengkap.trim())
    .bind(f.nama_pengguna.trim())
    .bind(f.email.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(st).bind(uid)
    .execute(&state.db).await {
        return redirect_flash(&back, "err", &format!("Gagal memperbarui akun guru: {e}"));
    }

    if let Some(pw) = f.kata_sandi_baru.as_deref().map(str::trim).filter(|s| s.len() >= 6) {
        if let Ok(h) = hash_password(pw) {
            let _ = sqlx::query("UPDATE pengguna SET kata_sandi = ? WHERE id = ?").bind(&h).bind(uid).execute(&state.db).await;
        }
    }

    let _ = sqlx::query(
        "UPDATE guru SET nip=?, nuptk=?, jenis_kelamin=?, status_kepegawaian=?, jabatan=?, status_aktif=? WHERE id=?",
    )
    .bind(f.nip.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(f.nuptk.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(jk)
    .bind(f.status_kepegawaian.as_deref().unwrap_or("ASN").trim())
    .bind(f.jabatan.as_deref().unwrap_or("Guru Mapel").trim())
    .bind(st).bind(id)
    .execute(&state.db).await;

    redirect_flash("/dataguru", "ok", &format!("Profil guru {} berhasil diperbarui.", f.nama_lengkap.trim()))
}

pub async fn get_jabatan_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }

    let guru: Option<(u64, String, String, String)> = sqlx::query_as(
        "SELECT g.id, u.nama_lengkap, COALESCE(g.nip,''), g.jabatan
         FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(g) = guru else {
        return redirect_flash("/dataguru", "err", "Data guru tidak ditemukan.");
    };

    let mapel_semua: Vec<(u64, String, String, String)> = sqlx::query_as(
        "SELECT id, kode_mapel, nama_mapel, kelompok FROM mata_pelajaran WHERE status_aktif = 1 ORDER BY nama_mapel ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let mapel_ampu: Vec<u64> = sqlx::query_scalar("SELECT mata_pelajaran_id FROM guru_mata_pelajaran WHERE guru_id = ?")
        .bind(id).fetch_all(&state.db).await.unwrap_or_default();

    let kelas_aktif: Vec<(u64, String, String, Option<u64>)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas, k.tingkat, k.wali_kelas_guru_id
         FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE k.status_aktif = 1
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let wali_kelas_id = kelas_aktif.iter().find(|k| k.3 == Some(id)).map(|k| k.0).unwrap_or(0);

    let ekstra_semua: Vec<(u64, String, String, Option<u64>)> = sqlx::query_as(
        "SELECT id, kode_ekstra, nama_ekstra, pembina_guru_id FROM ekstrakurikuler WHERE status_aktif = 1 ORDER BY nama_ekstra ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let ekstra_ampu: Vec<u64> = ekstra_semua.iter().filter(|e| e.3 == Some(id)).map(|e| e.0).collect();

    render_view(
        &state,
        &headers,
        "pages/dataguru_jabatan.html",
        &format!("Edit Jabatan & Mapel — {}", g.1),
        "dataguru",
        Some(&user),
        context! {
            guru => g,
            mapel_semua => mapel_semua,
            mapel_ampu => mapel_ampu,
            kelas_aktif => kelas_aktif,
            wali_kelas_id => wali_kelas_id,
            ekstra_semua => ekstra_semua,
            ekstra_ampu => ekstra_ampu,
        },
    ).await
}

#[derive(Deserialize)]
pub struct JabatanGuruForm {
    pub _csrf: Option<String>,
    pub jabatan: String,
    pub wali_kelas_id: Option<u64>,
    pub mapel_ids: Option<String>,
    pub ekstra_ids: Option<String>,
}

pub async fn post_jabatan_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<JabatanGuruForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let back = format!("/dataguru/{id}/jabatan");
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }

    let _ = sqlx::query("UPDATE guru SET jabatan = ? WHERE id = ?")
        .bind(f.jabatan.trim()).bind(id).execute(&state.db).await;

    // Ganti penugasan mata pelajaran ampu
    let _ = sqlx::query("DELETE FROM guru_mata_pelajaran WHERE guru_id = ?").bind(id).execute(&state.db).await;
    let mapel_ids: HashSet<u64> = f.mapel_ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).filter(|v| *v > 0).collect();
    for &mid in &mapel_ids {
        let _ = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
            .bind(id).bind(mid).execute(&state.db).await;
    }

    // Perbarui Wali Kelas di tahun pelajaran aktif
    let _ = sqlx::query(
        "UPDATE kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         SET k.wali_kelas_guru_id = NULL WHERE k.wali_kelas_guru_id = ?",
    ).bind(id).execute(&state.db).await;
    if let Some(wkid) = f.wali_kelas_id.filter(|v| *v > 0) {
        let _ = sqlx::query("UPDATE kelas SET wali_kelas_guru_id = ? WHERE id = ?").bind(id).bind(wkid).execute(&state.db).await;
    }

    // Perbarui Pembina Ekstrakurikuler
    let _ = sqlx::query("UPDATE ekstrakurikuler SET pembina_guru_id = NULL WHERE pembina_guru_id = ?")
        .bind(id).execute(&state.db).await;
    let ekstra_ids: HashSet<u64> = f.ekstra_ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).filter(|v| *v > 0).collect();
    for &eid in &ekstra_ids {
        let _ = sqlx::query("UPDATE ekstrakurikuler SET pembina_guru_id = ? WHERE id = ?").bind(id).bind(eid).execute(&state.db).await;
    }

    redirect_flash(
        "/dataguru",
        "ok",
        &format!("Jabatan & {} mata pelajaran ampu guru berhasil disimpan.", mapel_ids.len()),
    )
}

pub async fn post_hapus_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query(
        "UPDATE guru g INNER JOIN pengguna u ON u.id = g.pengguna_id
         SET g.status_aktif = IF(g.status_aktif=1, 0, 1), u.status_aktif = IF(g.status_aktif=1, 0, 1)
         WHERE g.id = ?",
    ).bind(id).execute(&state.db).await;
    redirect_flash("/dataguru", "ok", "Status aktif guru berhasil diperbarui.")
}

// ============================================================================
// 6. EKSTRAKURIKULER DETAIL, EDIT, HAPUS & KELOLA ANGGOTA (/dataekstra/...)
// ============================================================================

#[derive(Deserialize)]
pub struct EditEkstraForm {
    pub _csrf: Option<String>,
    pub kode_ekstra: String,
    pub nama_ekstra: String,
    pub pembina_guru_id: Option<u64>,
    pub jadwal: Option<String>,
}

pub async fn post_edit_ekstra(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditEkstraForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/dataekstra", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query(
        "UPDATE ekstrakurikuler SET kode_ekstra=?, nama_ekstra=?, pembina_guru_id=?, jadwal=? WHERE id=?",
    )
    .bind(f.kode_ekstra.trim().to_uppercase())
    .bind(f.nama_ekstra.trim())
    .bind(f.pembina_guru_id.filter(|v| *v > 0))
    .bind(f.jadwal.as_deref().unwrap_or("").trim())
    .bind(id)
    .execute(&state.db).await;
    redirect_flash("/dataekstra", "ok", "Data ekstrakurikuler berhasil diperbarui.")
}

pub async fn post_hapus_ekstra(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM ekstrakurikuler WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/dataekstra", "ok", "Ekstrakurikuler berhasil dihapus.")
}

#[derive(Deserialize)]
pub struct EkstraDetailQuery {
    pub kelas: Option<u64>,
}

pub async fn get_detail_ekstra(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Query(q): Query<EkstraDetailQuery>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }

    let ekstra: Option<(u64, String, String, String, String)> = sqlx::query_as(
        "SELECT e.id, e.kode_ekstra, e.nama_ekstra, COALESCE(u.nama_lengkap, 'Belum ditetapkan'), e.jadwal
         FROM ekstrakurikuler e
         LEFT JOIN guru g ON g.id = e.pembina_guru_id
         LEFT JOIN pengguna u ON u.id = g.pengguna_id
         WHERE e.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(ek) = ekstra else {
        return redirect_flash("/dataekstra", "err", "Ekstrakurikuler tidak ditemukan.");
    };

    let daftar_kelas: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas, k.tingkat FROM kelas k
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE k.status_aktif = 1
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let kelas_id = q.kelas.unwrap_or_else(|| daftar_kelas.first().map(|k| k.0).unwrap_or(0));

    let anggota_ids: Vec<u64> = sqlx::query_scalar(
        "SELECT siswa_id FROM anggota_ekstrakurikuler WHERE ekstrakurikuler_id = ?",
    ).bind(id).fetch_all(&state.db).await.unwrap_or_default();

    let anggota_semua: Vec<(u64, String, String, String)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, s.nis, COALESCE(k.nama_kelas,'-')
         FROM anggota_ekstrakurikuler ae
         INNER JOIN siswa s ON s.id = ae.siswa_id
         INNER JOIN pengguna u ON u.id = s.pengguna_id
         LEFT JOIN kelas k ON k.id = s.kelas_id
         WHERE ae.ekstrakurikuler_id = ?
         ORDER BY k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(id).fetch_all(&state.db).await.unwrap_or_default();

    let siswa_kelas: Vec<(u64, String, String, String)> = if kelas_id > 0 {
        sqlx::query_as(
            "SELECT s.id, u.nama_lengkap, s.nis, CAST(s.jenis_kelamin AS CHAR)
             FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id
             WHERE s.kelas_id = ? AND s.status_aktif = 1 ORDER BY u.nama_lengkap ASC",
        ).bind(kelas_id).fetch_all(&state.db).await.unwrap_or_default()
    } else {
        Vec::new()
    };

    render_view(
        &state,
        &headers,
        "pages/dataekstra_detail.html",
        &format!("Anggota Ekskul — {}", ek.2),
        "dataekstra",
        Some(&user),
        context! {
            ekstra => ek,
            daftar_kelas => daftar_kelas,
            kelas_id => kelas_id,
            siswa_kelas => siswa_kelas,
            anggota_ids => anggota_ids,
            anggota_semua => anggota_semua,
        },
    ).await
}

#[derive(Deserialize)]
pub struct AnggotaEkstraForm {
    pub _csrf: Option<String>,
    pub kelas_id: u64,
    pub siswa_ids: Option<String>,
}

pub async fn post_anggota_ekstra(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<AnggotaEkstraForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let back = format!("/dataekstra/{id}/detail?kelas={}", f.kelas_id);
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    // Hapus anggota hanya dari kelas yang sedang diedit, lalu masukkan yang dicentang
    let _ = sqlx::query(
        "DELETE ae FROM anggota_ekstrakurikuler ae
         INNER JOIN siswa s ON s.id = ae.siswa_id
         WHERE ae.ekstrakurikuler_id = ? AND s.kelas_id = ?",
    ).bind(id).bind(f.kelas_id).execute(&state.db).await;

    let ids: Vec<u64> = f.siswa_ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).filter(|v| *v > 0).collect();
    for sid in &ids {
        let _ = sqlx::query("INSERT IGNORE INTO anggota_ekstrakurikuler (ekstrakurikuler_id, siswa_id) VALUES (?, ?)")
            .bind(id).bind(*sid).execute(&state.db).await;
    }
    redirect_flash(&back, "ok", &format!("Anggota ekstrakurikuler untuk kelas ini berhasil disimpan ({} siswa).", ids.len()))
}

// ============================================================================
// 7. TAMBAH, EDIT, BATALKAN, HAPUS & EKSPOR ALUMNI (/dataalumni/...)
// ============================================================================

#[derive(Deserialize)]
pub struct AlumniCrudForm {
    pub _csrf: Option<String>,
    pub nis: String,
    pub nisn: Option<String>,
    pub nama_lengkap: String,
    pub kelas_terakhir: String,
    pub jurusan_terakhir: Option<String>,
    pub tahun_lulus: i32,
    pub status_lanjut: Option<String>,
    pub nomor_telepon: Option<String>,
}

pub async fn post_tambah_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<AlumniCrudForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/dataalumni", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query(
        "INSERT INTO alumni (nis, nisn, nama_lengkap, kelas_terakhir, jurusan_terakhir, tahun_lulus, status_lanjut, nomor_telepon)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(f.nis.trim())
    .bind(f.nisn.as_deref().unwrap_or("").trim())
    .bind(f.nama_lengkap.trim())
    .bind(f.kelas_terakhir.trim())
    .bind(f.jurusan_terakhir.as_deref().unwrap_or("Umum").trim())
    .bind(f.tahun_lulus)
    .bind(f.status_lanjut.as_deref().unwrap_or("Lulus").trim())
    .bind(f.nomor_telepon.as_deref().unwrap_or("").trim())
    .execute(&state.db).await;
    redirect_flash("/dataalumni", "ok", "Data alumni berhasil ditambahkan.")
}

pub async fn post_edit_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<AlumniCrudForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/dataalumni", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query(
        "UPDATE alumni SET nis=?, nisn=?, nama_lengkap=?, kelas_terakhir=?, jurusan_terakhir=?, tahun_lulus=?, status_lanjut=?, nomor_telepon=? WHERE id=?",
    )
    .bind(f.nis.trim())
    .bind(f.nisn.as_deref().unwrap_or("").trim())
    .bind(f.nama_lengkap.trim())
    .bind(f.kelas_terakhir.trim())
    .bind(f.jurusan_terakhir.as_deref().unwrap_or("Umum").trim())
    .bind(f.tahun_lulus)
    .bind(f.status_lanjut.as_deref().unwrap_or("Lulus").trim())
    .bind(f.nomor_telepon.as_deref().unwrap_or("").trim())
    .bind(id)
    .execute(&state.db).await;
    redirect_flash("/dataalumni", "ok", "Data alumni berhasil diperbarui.")
}

pub async fn post_batalkan_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if let Some((nis, nama)) = sqlx::query_as::<_, (String, String)>("SELECT nis, nama_lengkap FROM alumni WHERE id = ?")
        .bind(id).fetch_optional(&state.db).await.ok().flatten()
    {
        let _ = sqlx::query(
            "UPDATE siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id SET s.status_aktif = 1, u.status_aktif = 1 WHERE s.nis = ?",
        ).bind(&nis).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM alumni WHERE id = ?").bind(id).execute(&state.db).await;
        return redirect_flash("/dataalumni", "ok", &format!("Status kelulusan {nama} dibatalkan dan diaktifkan kembali di Data Siswa."));
    }
    redirect_flash("/dataalumni", "err", "Data alumni tidak ditemukan.")
}

pub async fn post_hapus_alumni(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM alumni WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/dataalumni", "ok", "Data alumni berhasil dihapus.")
}

pub async fn get_ekspor_alumni(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let rows: Vec<(String, String, String, String, String, i32, String, String)> = sqlx::query_as(
        "SELECT nis, nisn, nama_lengkap, kelas_terakhir, jurusan_terakhir, tahun_lulus, status_lanjut, nomor_telepon
         FROM alumni ORDER BY tahun_lulus DESC, nama_lengkap ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows
        .into_iter()
        .map(|(a, b, c, d, e, f, g, h)| vec![a, b, c, d, e, f.to_string(), g, h])
        .collect();
    xlsx_response(
        "data_alumni.xlsx",
        "Data Alumni",
        &["NIS", "NISN", "Nama Lengkap", "Kelas Akhir", "Jurusan", "Tahun Lulus", "Status / Keterangan", "Telepon"],
        &data,
    )
}
