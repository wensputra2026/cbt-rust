use crate::auth::{check_csrf, current_user, forbidden_response};
use crate::excel::xlsx_response;
use crate::state::AppState;
use crate::templates::{redirect_flash, redirect_to};
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rand::Rng;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct BulkIdsForm {
    pub _csrf: Option<String>,
    pub ids: Option<String>,
}

// ============================================================================
// 1. JENIS UJIAN: EDIT, HAPUS, HAPUS MASSAL
// ============================================================================

#[derive(Deserialize)]
pub struct EditJenisForm {
    pub _csrf: Option<String>,
    pub kode: String,
    pub nama: String,
}

pub async fn post_edit_cbtjenis(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditJenisForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtjenis", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query("UPDATE jenis_ujian SET kode_jenis=?, nama_jenis=? WHERE id=?")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim()).bind(id)
        .execute(&state.db).await;
    redirect_flash("/cbtjenis", "ok", "Jenis ujian berhasil diperbarui.")
}

pub async fn post_hapus_cbtjenis(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    match sqlx::query("DELETE FROM jenis_ujian WHERE id = ?").bind(id).execute(&state.db).await {
        Ok(_) => redirect_flash("/cbtjenis", "ok", "Jenis ujian berhasil dihapus."),
        Err(_) => redirect_flash("/cbtjenis", "err", "Jenis ujian tidak dapat dihapus karena masih digunakan jadwal."),
    }
}

pub async fn post_hapus_massal_cbtjenis(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BulkIdsForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtjenis", "err", "Token CSRF tidak valid.");
    }
    let mut n = 0u64;
    for id in f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u64>().ok()) {
        if let Ok(r) = sqlx::query("DELETE FROM jenis_ujian WHERE id = ?").bind(id).execute(&state.db).await {
            n += r.rows_affected();
        }
    }
    redirect_flash("/cbtjenis", "ok", &format!("{n} jenis ujian berhasil dihapus."))
}

// ============================================================================
// 2. SESI WAKTU: EDIT, HAPUS, HAPUS MASSAL
// ============================================================================

#[derive(Deserialize)]
pub struct EditSesiForm {
    pub _csrf: Option<String>,
    pub kode: String,
    pub nama: String,
    pub waktu_mulai: String,
    pub waktu_selesai: String,
}

pub async fn post_edit_cbtsesi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditSesiForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtsesi", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query("UPDATE sesi_waktu SET kode_sesi=?, nama_sesi=?, waktu_mulai=?, waktu_selesai=? WHERE id=?")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim())
        .bind(f.waktu_mulai.trim()).bind(f.waktu_selesai.trim()).bind(id)
        .execute(&state.db).await;
    redirect_flash("/cbtsesi", "ok", "Sesi waktu ujian berhasil diperbarui.")
}

pub async fn post_hapus_cbtsesi(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM sesi_waktu WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/cbtsesi", "ok", "Sesi waktu ujian berhasil dihapus.")
}

pub async fn post_hapus_massal_cbtsesi(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BulkIdsForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtsesi", "err", "Token CSRF tidak valid.");
    }
    let mut n = 0u64;
    for id in f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u64>().ok()) {
        if let Ok(r) = sqlx::query("DELETE FROM sesi_waktu WHERE id = ?").bind(id).execute(&state.db).await {
            n += r.rows_affected();
        }
    }
    redirect_flash("/cbtsesi", "ok", &format!("{n} sesi waktu berhasil dihapus."))
}

// ============================================================================
// 3. RUANG UJIAN: EDIT, HAPUS, HAPUS MASSAL
// ============================================================================

#[derive(Deserialize)]
pub struct EditRuangForm {
    pub _csrf: Option<String>,
    pub kode: String,
    pub nama: String,
    pub lokasi: Option<String>,
    pub kapasitas: Option<i32>,
}

pub async fn post_edit_cbtruang(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditRuangForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtruang", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query("UPDATE ruang_ujian SET kode_ruang=?, nama_ruang=?, lokasi=?, kapasitas=? WHERE id=?")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim())
        .bind(f.lokasi.as_deref().unwrap_or("").trim())
        .bind(f.kapasitas.unwrap_or(36).clamp(1, 300)).bind(id)
        .execute(&state.db).await;
    redirect_flash("/cbtruang", "ok", "Ruang ujian berhasil diperbarui.")
}

pub async fn post_hapus_cbtruang(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    match sqlx::query("DELETE FROM ruang_ujian WHERE id = ?").bind(id).execute(&state.db).await {
        Ok(_) => redirect_flash("/cbtruang", "ok", "Ruang ujian berhasil dihapus."),
        Err(_) => redirect_flash("/cbtruang", "err", "Ruang ujian masih digunakan pada penugasan pengawas/sesi."),
    }
}

pub async fn post_hapus_massal_cbtruang(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BulkIdsForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtruang", "err", "Token CSRF tidak valid.");
    }
    let mut n = 0u64;
    for id in f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u64>().ok()) {
        if let Ok(r) = sqlx::query("DELETE FROM ruang_ujian WHERE id = ?").bind(id).execute(&state.db).await {
            n += r.rows_affected();
        }
    }
    redirect_flash("/cbtruang", "ok", &format!("{n} ruang ujian berhasil dihapus."))
}

// ============================================================================
// 4. NOMOR PESERTA: RESET, EDIT SATUAN, EKSPOR EXCEL
// ============================================================================

#[derive(Deserialize)]
pub struct ResetNopesForm {
    pub _csrf: Option<String>,
    pub kelas_id: Option<u64>,
}

pub async fn post_reset_nopes(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<ResetNopesForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtnomorpeserta", "err", "Token CSRF tidak valid.");
    }
    let kid = f.kelas_id.unwrap_or(0);
    let r = sqlx::query(
        "UPDATE siswa s INNER JOIN kelas k ON k.id=s.kelas_id
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         SET s.nomor_peserta = NULL
         WHERE s.status_aktif = 1 AND (? = 0 OR s.kelas_id = ?)",
    ).bind(kid).bind(kid).execute(&state.db).await;
    let n = r.map(|x| x.rows_affected()).unwrap_or(0);
    redirect_flash(&format!("/cbtnomorpeserta?kelas={kid}"), "ok", &format!("Nomor peserta berhasil dihapus/direset untuk {n} siswa."))
}

#[derive(Deserialize)]
pub struct EditNopesForm {
    pub _csrf: Option<String>,
    pub nomor_peserta: String,
    pub kelas_id: Option<u64>,
}

pub async fn post_edit_nopes_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditNopesForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kid = f.kelas_id.unwrap_or(0);
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&format!("/cbtnomorpeserta?kelas={kid}"), "err", "Token CSRF tidak valid.");
    }
    let val = f.nomor_peserta.trim();
    let _ = sqlx::query("UPDATE siswa SET nomor_peserta = ? WHERE id = ?")
        .bind(if val.is_empty() { None } else { Some(val) }).bind(id).execute(&state.db).await;
    redirect_flash(&format!("/cbtnomorpeserta?kelas={kid}"), "ok", "Nomor peserta siswa berhasil diperbarui.")
}

#[derive(Deserialize)]
pub struct KelasFilterQ { pub kelas: Option<u64> }

pub async fn get_ekspor_nopes(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<KelasFilterQ>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kid = q.kelas.unwrap_or(0);
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT COALESCE(s.nomor_peserta,'-'), s.nis, u.nama_lengkap, k.nama_kelas
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(a, b, c, d)| vec![a, b, c, d]).collect();
    xlsx_response("nomor_peserta_ujian.xlsx", "Nomor Peserta", &["Nomor Peserta", "NIS", "Nama Siswa", "Kelas"], &data)
}

// ============================================================================
// 5. ATUR RUANG & SESI: SIMPAN PER SISWA & RESET PEMETAAN
// ============================================================================

pub async fn post_simpan_sesi_per_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kelas_back = form.get("kelas_back").cloned().unwrap_or_else(|| "0".into());
    if !check_csrf(Some(&user), &headers, form.get("_csrf").map(|s| s.as_str()).unwrap_or("")) {
        return redirect_flash(&format!("/cbtsesisiswa?kelas={kelas_back}"), "err", "Token CSRF tidak valid.");
    }
    let mut siswa_ids: Vec<u64> = Vec::new();
    for k in form.keys() {
        if let Some(rest) = k.strip_prefix("ruang_") {
            if let Ok(sid) = rest.parse::<u64>() {
                siswa_ids.push(sid);
            }
        }
    }
    let mut n = 0;
    for sid in siswa_ids {
        let rid = form.get(&format!("ruang_{sid}")).and_then(|s| s.parse::<u64>().ok()).filter(|v| *v > 0);
        let sesi_id = form.get(&format!("sesi_{sid}")).and_then(|s| s.parse::<u64>().ok()).filter(|v| *v > 0);
        if rid.is_none() && sesi_id.is_none() {
            let _ = sqlx::query("DELETE FROM sesi_ruang_siswa WHERE siswa_id = ?").bind(sid).execute(&state.db).await;
        } else {
            let _ = sqlx::query(
                "INSERT INTO sesi_ruang_siswa (siswa_id, ruang_ujian_id, sesi_waktu_id) VALUES (?, ?, ?)
                 ON DUPLICATE KEY UPDATE ruang_ujian_id=VALUES(ruang_ujian_id), sesi_waktu_id=VALUES(sesi_waktu_id)",
            ).bind(sid).bind(rid).bind(sesi_id).execute(&state.db).await;
        }
        n += 1;
    }
    redirect_flash(&format!("/cbtsesisiswa?kelas={kelas_back}"), "ok", &format!("Pengaturan ruang & sesi per siswa berhasil disimpan ({n} siswa)."))
}

pub async fn post_reset_sesisiswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<ResetNopesForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kid = f.kelas_id.unwrap_or(0);
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&format!("/cbtsesisiswa?kelas={kid}"), "err", "Token CSRF tidak valid.");
    }
    let r = sqlx::query(
        "DELETE srs FROM sesi_ruang_siswa srs INNER JOIN siswa s ON s.id=srs.siswa_id WHERE (? = 0 OR s.kelas_id = ?)",
    ).bind(kid).bind(kid).execute(&state.db).await;
    let n = r.map(|x| x.rows_affected()).unwrap_or(0);
    redirect_flash(&format!("/cbtsesisiswa?kelas={kid}"), "ok", &format!("Pemetaan ruang & sesi direset ({n} data dihapus)."))
}

// ============================================================================
// 6. BANK SOAL: EDIT, SALIN/COPY, HAPUS, HAPUS MASSAL
// ============================================================================

#[derive(Deserialize)]
pub struct EditBankForm {
    pub _csrf: Option<String>,
    pub kode_bank: String,
    pub judul_bank: String,
    pub mata_pelajaran_id: u64,
    pub tingkat: String,
    pub status_publikasi: String,
}

pub async fn post_edit_bank(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditBankForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtbanksoal", "err", "Token CSRF tidak valid.");
    }
    let st = match f.status_publikasi.as_str() { "draf" => "draf", "arsip" => "arsip", _ => "aktif" };
    match sqlx::query(
        "UPDATE bank_soal SET kode_bank=?, judul_bank=?, mata_pelajaran_id=?, tingkat=?, status_publikasi=?
         WHERE id=? AND (? = 1 OR pembuat_id = ?)",
    )
    .bind(f.kode_bank.trim().to_uppercase()).bind(f.judul_bank.trim())
    .bind(f.mata_pelajaran_id).bind(f.tingkat.trim()).bind(st)
    .bind(id).bind(if user.is_admin() { 1i8 } else { 0i8 }).bind(user.id)
    .execute(&state.db).await {
        Ok(_) => {
            state.invalidate_bank_cache(id).await;
            redirect_flash("/cbtbanksoal", "ok", "Bank soal berhasil diperbarui.")
        }
        Err(e) => redirect_flash("/cbtbanksoal", "err", &format!("Gagal memperbarui bank soal: {e}")),
    }
}

pub async fn post_salin_bank(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    let src: Option<(String, String, u64, String, String)> = sqlx::query_as(
        "SELECT kode_bank, judul_bank, mata_pelajaran_id, tingkat, deskripsi FROM bank_soal WHERE id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some((kd, jd, mid, tgk, desk)) = src else {
        return redirect_flash("/cbtbanksoal", "err", "Bank soal sumber tidak ditemukan.");
    };
    let suf = chrono::Utc::now().format("%H%M%S").to_string();
    let kode_baru = format!("{kd}-CP{suf}").chars().take(48).collect::<String>();
    let judul_baru = format!("{jd} (Salinan)");
    match sqlx::query(
        "INSERT INTO bank_soal (kode_bank, judul_bank, mata_pelajaran_id, tingkat, pembuat_id, deskripsi, status_publikasi)
         VALUES (?, ?, ?, ?, ?, ?, 'draf')",
    ).bind(&kode_baru).bind(&judul_baru).bind(mid).bind(&tgk).bind(user.id).bind(&desk)
    .execute(&state.db).await {
        Ok(r) => {
            let new_id = r.last_insert_id();
            let copied = sqlx::query(
                "INSERT INTO soal (bank_soal_id, nomor_urut, tipe_soal, bobot, pertanyaan, opsi_json, kunci_jawaban, pembahasan, status_aktif)
                 SELECT ?, nomor_urut, tipe_soal, bobot, pertanyaan, opsi_json, kunci_jawaban, pembahasan, status_aktif
                 FROM soal WHERE bank_soal_id = ? AND status_aktif = 1",
            ).bind(new_id).bind(id).execute(&state.db).await.map(|x| x.rows_affected()).unwrap_or(0);
            redirect_flash("/cbtbanksoal", "ok", &format!("Bank soal berhasil disalin ke {kode_baru} ({copied} butir soal ikut disalin)."))
        }
        Err(e) => redirect_flash("/cbtbanksoal", "err", &format!("Gagal menyalin bank soal: {e}")),
    }
}

pub async fn post_hapus_bank(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    let dipakai: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jadwal_ujian WHERE bank_soal_id = ?")
        .bind(id).fetch_one(&state.db).await.unwrap_or((0,));
    if dipakai.0 > 0 {
        return redirect_flash("/cbtbanksoal", "err", "Bank soal sedang dipakai oleh jadwal ujian. Hapus jadwal terkait terlebih dahulu.");
    }
    let _ = sqlx::query("DELETE FROM bank_soal WHERE id = ? AND (? = 1 OR pembuat_id = ?)")
        .bind(id).bind(if user.is_admin() { 1i8 } else { 0i8 }).bind(user.id)
        .execute(&state.db).await;
    state.invalidate_bank_cache(id).await;
    redirect_flash("/cbtbanksoal", "ok", "Bank soal berhasil dihapus.")
}

pub async fn post_hapus_massal_bank(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BulkIdsForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtbanksoal", "err", "Token CSRF tidak valid.");
    }
    let mut n = 0u64;
    let is_adm = if user.is_admin() { 1i8 } else { 0i8 };
    for id in f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u64>().ok()) {
        let dipakai: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jadwal_ujian WHERE bank_soal_id = ?")
            .bind(id).fetch_one(&state.db).await.unwrap_or((0,));
        if dipakai.0 == 0 {
            if let Ok(r) = sqlx::query("DELETE FROM bank_soal WHERE id = ? AND (? = 1 OR pembuat_id = ?)")
                .bind(id).bind(is_adm).bind(user.id).execute(&state.db).await {
                n += r.rows_affected();
                state.invalidate_bank_cache(id).await;
            }
        }
    }
    redirect_flash("/cbtbanksoal", "ok", &format!("{n} bank soal (yang belum dipakai jadwal) berhasil dihapus."))
}

// ============================================================================
// 7. JADWAL UJIAN: EDIT, STATUS, HAPUS, HAPUS MASSAL
// ============================================================================

#[derive(Deserialize)]
pub struct EditJadwalForm {
    pub _csrf: Option<String>,
    pub kode_ujian: String,
    pub judul_ujian: String,
    pub bank_soal_id: u64,
    pub jenis_ujian_id: Option<u64>,
    pub durasi_menit: i32,
    pub waktu_mulai: String,
    pub waktu_selesai: String,
    pub token_ujian: String,
    pub status_ujian: String,
    pub acak_soal: Option<i8>,
    pub acak_opsi: Option<i8>,
    pub tampilkan_nilai: Option<i8>,
    pub maks_pelanggaran: Option<i32>,
}

pub async fn post_edit_jadwal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditJadwalForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtjadwal", "err", "Token CSRF tidak valid.");
    }
    let st = match f.status_ujian.as_str() {
        "draf" => "draf",
        "terjadwal" => "terjadwal",
        "selesai" => "selesai",
        _ => "berlangsung",
    };
    let wm = f.waktu_mulai.replace('T', " ");
    let ws = f.waktu_selesai.replace('T', " ");
    match sqlx::query(
        "UPDATE jadwal_ujian SET kode_ujian=?, judul_ujian=?, bank_soal_id=?, jenis_ujian_id=?, durasi_menit=?,
                                 waktu_mulai=?, waktu_selesai=?, token_ujian=?, status_ujian=?,
                                 acak_soal=?, acak_opsi=?, tampilkan_nilai=?, maks_pelanggaran=?
         WHERE id=?",
    )
    .bind(f.kode_ujian.trim().to_uppercase()).bind(f.judul_ujian.trim())
    .bind(f.bank_soal_id).bind(f.jenis_ujian_id.filter(|v| *v > 0))
    .bind(f.durasi_menit.clamp(10, 300)).bind(&wm).bind(&ws)
    .bind(f.token_ujian.trim().to_uppercase()).bind(st)
    .bind(if f.acak_soal.unwrap_or(0) == 1 { 1i8 } else { 0i8 })
    .bind(if f.acak_opsi.unwrap_or(0) == 1 { 1i8 } else { 0i8 })
    .bind(if f.tampilkan_nilai.unwrap_or(0) == 1 { 1i8 } else { 0i8 })
    .bind(f.maks_pelanggaran.unwrap_or(5).clamp(1, 20))
    .bind(id)
    .execute(&state.db).await {
        Ok(_) => redirect_flash("/cbtjadwal", "ok", "Jadwal ujian berhasil diperbarui."),
        Err(e) => redirect_flash("/cbtjadwal", "err", &format!("Gagal memperbarui jadwal: {e}")),
    }
}

#[derive(Deserialize)]
pub struct StatusJadwalForm { pub _csrf: Option<String>, pub status_ujian: String }

pub async fn post_status_jadwal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<StatusJadwalForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let st = match f.status_ujian.as_str() { "draf" => "draf", "terjadwal" => "terjadwal", "selesai" => "selesai", _ => "berlangsung" };
    let _ = sqlx::query("UPDATE jadwal_ujian SET status_ujian = ? WHERE id = ?").bind(st).bind(id).execute(&state.db).await;
    redirect_flash("/cbtjadwal", "ok", &format!("Status jadwal ujian diubah menjadi {st}."))
}

pub async fn post_hapus_jadwal(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM jadwal_ujian WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/cbtjadwal", "ok", "Jadwal ujian berhasil dihapus.")
}

pub async fn post_hapus_massal_jadwal(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BulkIdsForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtjadwal", "err", "Token CSRF tidak valid.");
    }
    let mut n = 0u64;
    for id in f.ids.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u64>().ok()) {
        if let Ok(r) = sqlx::query("DELETE FROM jadwal_ujian WHERE id = ?").bind(id).execute(&state.db).await {
            n += r.rows_affected();
        }
    }
    redirect_flash("/cbtjadwal", "ok", &format!("{n} jadwal ujian berhasil dihapus."))
}

// ============================================================================
// 8. ALOKASI WAKTU: EDIT & HAPUS
// ============================================================================

#[derive(Deserialize)]
pub struct EditAlokasiForm {
    pub _csrf: Option<String>,
    pub tanggal_pelaksanaan: String,
    pub jam_ke: i32,
    pub keterangan: Option<String>,
}

pub async fn post_edit_cbtalokasi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<EditAlokasiForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtalokasi", "err", "Token CSRF tidak valid.");
    }
    let _ = sqlx::query("UPDATE alokasi_waktu SET tanggal_pelaksanaan=?, jam_ke=?, keterangan=? WHERE id=?")
        .bind(f.tanggal_pelaksanaan.trim()).bind(f.jam_ke.clamp(0, 10))
        .bind(f.keterangan.as_deref().unwrap_or("").trim()).bind(id)
        .execute(&state.db).await;
    redirect_flash("/cbtalokasi", "ok", "Alokasi waktu ujian berhasil diperbarui.")
}

pub async fn post_hapus_cbtalokasi(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM alokasi_waktu WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/cbtalokasi", "ok", "Alokasi waktu berhasil dihapus.")
}

// ============================================================================
// 9. PENGAWAS RUANG: OTOMATIS PENGAMPU & HAPUS
// ============================================================================

pub async fn post_pengawas_otomatis(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    // Pasangkan setiap jadwal ujian aktif + setiap ruang aktif dengan guru pembuat bank soalnya (jika akun guru)
    let pairs: Vec<(u64, u64, u64)> = sqlx::query_as(
        "SELECT j.id, r.id, g.id
         FROM jadwal_ujian j
         INNER JOIN bank_soal b ON b.id = j.bank_soal_id
         INNER JOIN guru g ON g.pengguna_id = b.pembuat_id AND g.status_aktif = 1
         CROSS JOIN ruang_ujian r
         WHERE r.status_aktif = 1 AND j.status_ujian IN ('terjadwal','berlangsung')
           AND NOT EXISTS (
             SELECT 1 FROM pengawas_ruang pr WHERE pr.jadwal_ujian_id = j.id AND pr.ruang_ujian_id = r.id
           )",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let mut n = 0;
    for (jid, rid, gid) in pairs {
        if sqlx::query("INSERT INTO pengawas_ruang (jadwal_ujian_id, ruang_ujian_id, guru_id, keterangan) VALUES (?, ?, ?, 'Otomatis Guru Pengampu')")
            .bind(jid).bind(rid).bind(gid).execute(&state.db).await.is_ok() {
            n += 1;
        }
    }
    redirect_flash("/cbtpengawas", "ok", &format!("Penugasan pengawas otomatis selesai ({n} penugasan baru ditambahkan)."))
}

pub async fn post_hapus_cbtpengawas(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM pengawas_ruang WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/cbtpengawas", "ok", "Penugasan pengawas berhasil dihapus.")
}

// ============================================================================
// 10. TOKEN UJIAN: SIMPAN PENGATURAN OTOMATIS & INTERVAL
// ============================================================================

#[derive(Deserialize)]
pub struct TokenConfigForm {
    pub _csrf: Option<String>,
    pub otomatis: i8,
    pub interval_menit: Option<i32>,
}

pub async fn post_simpan_token_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<TokenConfigForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbttoken", "err", "Token CSRF tidak valid.");
    }
    let auto = if f.otomatis == 1 { 1i8 } else { 0i8 };
    let interval = f.interval_menit.unwrap_or(15).clamp(1, 180);
    let _ = sqlx::query("UPDATE token_global SET otomatis = ?, interval_menit = ?, diperbarui_pada = NOW() WHERE id = 1")
        .bind(auto).bind(interval).execute(&state.db).await;
    redirect_flash(
        "/cbttoken",
        "ok",
        if auto == 1 {
            "Pengaturan token otomatis AKTIF berhasil disimpan."
        } else {
            "Pengaturan token manual berhasil disimpan."
        },
    )
}

pub async fn post_token_auto_api(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return (axum::http::StatusCode::UNAUTHORIZED, Json(serde_json::json!({"ok": false}))).into_response();
    };
    if user.is_siswa() {
        return forbidden_response();
    }

    let row: Option<(String, i8, i32, i64, String)> = sqlx::query_as(
        "SELECT kode_token, otomatis, interval_menit,
                GREATEST(0, TIMESTAMPDIFF(SECOND, diperbarui_pada, NOW())),
                DATE_FORMAT(diperbarui_pada, '%d/%m/%Y %H:%i:%s')
         FROM token_global WHERE id = 1 LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    let Some((mut token, otomatis, interval_menit, elapsed_sec, mut updated)) = row else {
        return Json(serde_json::json!({"ok": false})).into_response();
    };

    let interval_sec = (interval_menit.max(1) as i64) * 60;
    let jadwal_hari_ini: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM jadwal_ujian WHERE DATE(waktu_mulai) <= CURDATE() AND DATE(waktu_selesai) >= CURDATE() AND status_ujian IN ('terjadwal','berlangsung')",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let mut rotated = false;
    if otomatis == 1 && elapsed_sec >= interval_sec && jadwal_hari_ini > 0 {
        let new_tok: String = {
            let chars: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
            let mut rng = rand::rng();
            (0..6)
                .map(|_| chars[rng.random_range(0..chars.len())] as char)
                .collect()
        };
        let _ = sqlx::query("UPDATE token_global SET kode_token = ?, diperbarui_pada = NOW() WHERE id = 1")
            .bind(&new_tok)
            .execute(&state.db)
            .await;
        let _ = sqlx::query("UPDATE jadwal_ujian SET token_ujian = ? WHERE status_ujian IN ('terjadwal','berlangsung')")
            .bind(&new_tok)
            .execute(&state.db)
            .await;
        token = new_tok;
        updated = sqlx::query_scalar::<_, String>(
            "SELECT DATE_FORMAT(diperbarui_pada, '%d/%m/%Y %H:%i:%s') FROM token_global WHERE id = 1",
        )
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "Baru saja".into());
        rotated = true;
    }

    let sisa_detik = if otomatis == 1 {
        if rotated {
            interval_sec
        } else {
            (interval_sec - elapsed_sec).max(if jadwal_hari_ini == 0 { 60 } else { 5 })
        }
    } else {
        0
    };

    Json(serde_json::json!({
        "ok": true,
        "token": token,
        "updated": updated,
        "sisa_detik": sisa_detik,
        "rotated": rotated,
        "jadwal_hari_ini": jadwal_hari_ini
    }))
    .into_response()
}
