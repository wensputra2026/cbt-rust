use crate::auth::{current_user, forbidden_response};
use crate::docx_chem::{build_chemistry_docx_template, parse_docx_soal};
use crate::excel::xlsx_response;
use crate::security::{generate_exam_token, sanitize_soal_html};
use crate::state::AppState;
use crate::templates::{redirect_flash, redirect_to, render_view};
use axum::extract::{Form, Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use minijinja::context;
use serde::Deserialize;
use std::sync::Arc;

// ============================================================================
// JENIS UJIAN, SESI, RUANG, NOMOR PESERTA, ATUR RUANG/SESI, ALOKASI, PENGAWAS, TOKEN
// ============================================================================

pub async fn get_cbtjenis(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let daftar: Vec<(u64, String, String, i8)> =
        sqlx::query_as("SELECT id, kode_jenis, nama_jenis, status_aktif FROM jenis_ujian ORDER BY kode_jenis ASC")
            .fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbt_master_simple.html", "Jenis Ujian", "cbtjenis", Some(&user),
        context! { mode => "jenis", daftar => daftar }).await
}

#[derive(Deserialize)]
pub struct JenisForm { pub kode: String, pub nama: String }

pub async fn post_cbtjenis(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<JenisForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("INSERT INTO jenis_ujian (kode_jenis, nama_jenis, status_aktif) VALUES (?, ?, 1) ON DUPLICATE KEY UPDATE nama_jenis=VALUES(nama_jenis), status_aktif=1")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim()).execute(&state.db).await;
    redirect_flash("/cbtjenis", "ok", "Jenis ujian berhasil disimpan.")
}

pub async fn get_cbtsesi(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let daftar: Vec<(u64, String, String, String, String)> =
        sqlx::query_as("SELECT id, kode_sesi, nama_sesi, waktu_mulai, waktu_selesai FROM sesi_waktu ORDER BY waktu_mulai ASC")
            .fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbt_master_simple.html", "Sesi Waktu Ujian", "cbtsesi", Some(&user),
        context! { mode => "sesi", daftar => daftar }).await
}

#[derive(Deserialize)]
pub struct SesiForm { pub kode: String, pub nama: String, pub waktu_mulai: String, pub waktu_selesai: String }

pub async fn post_cbtsesi(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<SesiForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("INSERT INTO sesi_waktu (kode_sesi, nama_sesi, waktu_mulai, waktu_selesai, status_aktif) VALUES (?, ?, ?, ?, 1) ON DUPLICATE KEY UPDATE nama_sesi=VALUES(nama_sesi), waktu_mulai=VALUES(waktu_mulai), waktu_selesai=VALUES(waktu_selesai)")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim()).bind(f.waktu_mulai.trim()).bind(f.waktu_selesai.trim()).execute(&state.db).await;
    redirect_flash("/cbtsesi", "ok", "Sesi waktu ujian berhasil disimpan.")
}

pub async fn get_cbtruang(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let daftar: Vec<(u64, String, String, String, i32, i64)> = sqlx::query_as(
        "SELECT r.id, r.kode_ruang, r.nama_ruang, r.lokasi, r.kapasitas,
                (SELECT COUNT(*) FROM sesi_ruang_siswa srs WHERE srs.ruang_ujian_id = r.id)
         FROM ruang_ujian r ORDER BY r.kode_ruang ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbt_master_simple.html", "Ruang Ujian", "cbtruang", Some(&user),
        context! { mode => "ruang", daftar => daftar }).await
}

#[derive(Deserialize)]
pub struct RuangForm { pub kode: String, pub nama: String, pub lokasi: Option<String>, pub kapasitas: Option<i32> }

pub async fn post_cbtruang(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<RuangForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("INSERT INTO ruang_ujian (kode_ruang, nama_ruang, lokasi, kapasitas, status_aktif) VALUES (?, ?, ?, ?, 1) ON DUPLICATE KEY UPDATE nama_ruang=VALUES(nama_ruang), lokasi=VALUES(lokasi), kapasitas=VALUES(kapasitas)")
        .bind(f.kode.trim().to_uppercase()).bind(f.nama.trim()).bind(f.lokasi.as_deref().unwrap_or("")).bind(f.kapasitas.unwrap_or(36)).execute(&state.db).await;
    redirect_flash("/cbtruang", "ok", "Ruang ujian berhasil disimpan.")
}

#[derive(Deserialize)]
pub struct NopesQuery { pub kelas: Option<u64>, pub q: Option<String> }

pub async fn get_cbtnomorpeserta(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<NopesQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kelas_id = q.kelas.unwrap_or(0);
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");
    let kelas: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let siswa: Vec<(u64, String, String, String, String)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, s.nis, k.nama_kelas, COALESCE(s.nomor_peserta,'')
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         WHERE s.status_aktif=1
           AND (? = 0 OR s.kelas_id = ?)
           AND (? = '' OR u.nama_lengkap LIKE ? OR s.nis LIKE ? OR COALESCE(s.nomor_peserta,'') LIKE ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
    )
    .bind(kelas_id).bind(kelas_id)
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbtnomorpeserta.html", "Nomor Peserta Ujian", "cbtnomorpeserta", Some(&user),
        context! { kelas => kelas, siswa => siswa, kelas_id => kelas_id, cari => cari }).await
}

#[derive(Deserialize)]
pub struct GenNopesForm {
    pub awalan: String,
    pub pemisah: Option<String>,
    pub digit: Option<usize>,
    pub kelas_id: Option<u64>,
}

pub async fn post_generate_nopes(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<GenNopesForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let prefix = f.awalan.trim();
    let prefix = if prefix.is_empty() { "26-01" } else { prefix };
    let sep = f.pemisah.as_deref().unwrap_or("-");
    let width = f.digit.unwrap_or(4).clamp(3, 5);
    let kid = f.kelas_id.unwrap_or(0);
    let rows: Vec<(u64,)> = sqlx::query_as(
        "SELECT s.id FROM siswa s INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         INNER JOIN pengguna u ON u.id=s.pengguna_id
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();
    for (idx, (sid,)) in rows.iter().enumerate() {
        let np = format!("{prefix}{sep}{:0width$}", idx + 1, width = width);
        let _ = sqlx::query("UPDATE siswa SET nomor_peserta = ? WHERE id = ?").bind(&np).bind(sid).execute(&state.db).await;
    }
    redirect_flash(&format!("/cbtnomorpeserta?kelas={kid}"), "ok", &format!("Nomor peserta berhasil digenerate untuk {} siswa aktif.", rows.len()))
}

pub async fn get_cbtsesisiswa(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<NopesQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let kelas_id = q.kelas.unwrap_or(0);
    let kelas: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let ruang: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_ruang FROM ruang_ujian WHERE status_aktif=1 ORDER BY kode_ruang ASC").fetch_all(&state.db).await.unwrap_or_default();
    let sesi: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_sesi FROM sesi_waktu WHERE status_aktif=1 ORDER BY waktu_mulai ASC").fetch_all(&state.db).await.unwrap_or_default();
    let rows: Vec<(u64, String, String, String, String, String, Option<u64>, Option<u64>)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, k.nama_kelas, COALESCE(s.nomor_peserta,'-'),
                COALESCE(r.nama_ruang, 'Belum diatur'), COALESCE(sw.nama_sesi, 'Belum diatur'),
                srs.ruang_ujian_id, srs.sesi_waktu_id
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         LEFT JOIN sesi_ruang_siswa srs ON srs.siswa_id=s.id
         LEFT JOIN ruang_ujian r ON r.id=srs.ruang_ujian_id
         LEFT JOIN sesi_waktu sw ON sw.id=srs.sesi_waktu_id
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
    ).bind(kelas_id).bind(kelas_id).fetch_all(&state.db).await.unwrap_or_default();
    let daftar: Vec<(u64, String, String, String, String, String, u64, u64)> = rows
        .into_iter()
        .map(|(a, b, c, d, e, f, r, sw)| (a, b, c, d, e, f, r.unwrap_or(0), sw.unwrap_or(0)))
        .collect();
    render_view(&state, &headers, "pages/cbtsesisiswa.html", "Atur Ruang & Sesi Siswa", "cbtsesisiswa", Some(&user),
        context! { kelas => kelas, ruang => ruang, sesi => sesi, daftar => daftar, kelas_id => kelas_id }).await
}

#[derive(Deserialize)]
pub struct PemetaanForm { pub kelas_id: u64, pub ruang_ujian_id: u64, pub sesi_waktu_id: u64 }

pub async fn post_cbtsesisiswa(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<PemetaanForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let res = sqlx::query(
        "INSERT INTO sesi_ruang_siswa (siswa_id, ruang_ujian_id, sesi_waktu_id)
         SELECT id, ?, ? FROM siswa WHERE kelas_id = ? AND status_aktif = 1
         ON DUPLICATE KEY UPDATE ruang_ujian_id=VALUES(ruang_ujian_id), sesi_waktu_id=VALUES(sesi_waktu_id)",
    ).bind(f.ruang_ujian_id).bind(f.sesi_waktu_id).bind(f.kelas_id).execute(&state.db).await;
    let n = res.map(|r| r.rows_affected()).unwrap_or(0);
    redirect_flash("/cbtsesisiswa", "ok", &format!("Pemetaan ruang & sesi berhasil diterapkan ({n} baris diproses)."))
}

#[derive(Deserialize)]
pub struct AlokasiQuery { pub jenis: Option<u64> }

pub async fn get_cbtalokasi(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<AlokasiQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let jenis_id = q.jenis.unwrap_or(0);
    let jenis: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_jenis FROM jenis_ujian WHERE status_aktif=1 ORDER BY kode_jenis ASC").fetch_all(&state.db).await.unwrap_or_default();
    let jadwal: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let daftar: Vec<(u64, String, String, String, i32, String, String)> = sqlx::query_as(
        "SELECT a.id, j.kode_ujian, j.judul_ujian, DATE_FORMAT(a.tanggal_pelaksanaan,'%d/%m/%Y'),
                a.jam_ke, a.keterangan, DATE_FORMAT(a.tanggal_pelaksanaan,'%Y-%m-%d')
         FROM alokasi_waktu a
         INNER JOIN jadwal_ujian j ON j.id=a.jadwal_ujian_id
         WHERE (? = 0 OR j.jenis_ujian_id = ?)
         ORDER BY a.tanggal_pelaksanaan ASC, a.jam_ke ASC",
    ).bind(jenis_id).bind(jenis_id).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbtalokasi.html", "Alokasi Waktu Ujian", "cbtalokasi", Some(&user),
        context! { jadwal => jadwal, jenis => jenis, jenis_id => jenis_id, daftar => daftar }).await
}

#[derive(Deserialize)]
pub struct AlokasiForm { pub jadwal_ujian_id: u64, pub tanggal_pelaksanaan: String, pub jam_ke: i32, pub keterangan: Option<String> }

pub async fn post_cbtalokasi(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<AlokasiForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("INSERT INTO alokasi_waktu (jadwal_ujian_id, tanggal_pelaksanaan, jam_ke, keterangan) VALUES (?, ?, ?, ?)")
        .bind(f.jadwal_ujian_id).bind(f.tanggal_pelaksanaan.trim()).bind(f.jam_ke.clamp(0, 10)).bind(f.keterangan.as_deref().unwrap_or("")).execute(&state.db).await;
    redirect_flash("/cbtalokasi", "ok", "Alokasi waktu berhasil ditambahkan.")
}

#[derive(Deserialize)]
pub struct PengawasQuery { pub jadwal: Option<u64>, pub ruang: Option<u64> }

pub async fn get_cbtpengawas(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<PengawasQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let jid = q.jadwal.unwrap_or(0);
    let rid = q.ruang.unwrap_or(0);
    let jadwal: Vec<(u64, String)> = sqlx::query_as("SELECT id, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let ruang: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_ruang FROM ruang_ujian WHERE status_aktif=1 ORDER BY kode_ruang ASC").fetch_all(&state.db).await.unwrap_or_default();
    let sesi: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_sesi FROM sesi_waktu WHERE status_aktif=1 ORDER BY waktu_mulai ASC").fetch_all(&state.db).await.unwrap_or_default();
    let guru: Vec<(u64, String)> = sqlx::query_as("SELECT g.id, u.nama_lengkap FROM guru g INNER JOIN pengguna u ON u.id=g.pengguna_id WHERE g.status_aktif=1 ORDER BY u.nama_lengkap ASC").fetch_all(&state.db).await.unwrap_or_default();
    let daftar: Vec<(u64, String, String, String, String, String)> = sqlx::query_as(
        "SELECT p.id, j.judul_ujian, r.nama_ruang, u.nama_lengkap, p.keterangan, COALESCE(sw.nama_sesi, 'Semua Sesi')
         FROM pengawas_ruang p
         INNER JOIN jadwal_ujian j ON j.id=p.jadwal_ujian_id
         INNER JOIN ruang_ujian r ON r.id=p.ruang_ujian_id
         INNER JOIN guru g ON g.id=p.guru_id INNER JOIN pengguna u ON u.id=g.pengguna_id
         LEFT JOIN sesi_waktu sw ON sw.id=p.sesi_waktu_id
         WHERE (? = 0 OR p.jadwal_ujian_id = ?) AND (? = 0 OR p.ruang_ujian_id = ?)
         ORDER BY p.id DESC",
    ).bind(jid).bind(jid).bind(rid).bind(rid).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/cbtpengawas.html", "Pengawas Ruang Ujian", "cbtpengawas", Some(&user),
        context! { jadwal => jadwal, ruang => ruang, sesi => sesi, guru => guru, daftar => daftar, jadwal_id => jid, ruang_id => rid }).await
}

#[derive(Deserialize)]
pub struct PengawasForm { pub jadwal_ujian_id: u64, pub ruang_ujian_id: u64, pub sesi_waktu_id: Option<u64>, pub guru_id: u64, pub keterangan: Option<String> }

pub async fn post_cbtpengawas(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<PengawasForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let _ = sqlx::query("INSERT INTO pengawas_ruang (jadwal_ujian_id, ruang_ujian_id, sesi_waktu_id, guru_id, keterangan) VALUES (?, ?, ?, ?, ?)")
        .bind(f.jadwal_ujian_id).bind(f.ruang_ujian_id).bind(f.sesi_waktu_id.filter(|v| *v > 0)).bind(f.guru_id)
        .bind(f.keterangan.as_deref().unwrap_or("")).execute(&state.db).await;
    redirect_flash("/cbtpengawas", "ok", "Pengawas ruang berhasil ditugaskan.")
}

pub async fn get_cbttoken(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let tok: (String, i8, i32, String, i64) = sqlx::query_as(
        "SELECT kode_token, otomatis, interval_menit,
                DATE_FORMAT(diperbarui_pada, '%d/%m/%Y %H:%i:%s'),
                TIMESTAMPDIFF(SECOND, diperbarui_pada, NOW())
         FROM token_global WHERE id = 1",
    ).fetch_one(&state.db).await.unwrap_or(("GARUDA".into(), 0, 15, "-".into(), 0));
    let sisa_detik = if tok.1 == 1 {
        ((tok.2 as i64 * 60) - tok.4).max(0)
    } else {
        0
    };
    let jadwal_hari_ini: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM jadwal_ujian WHERE status_ujian IN ('terjadwal','berlangsung') AND DATE(waktu_mulai) <= CURDATE() AND DATE(waktu_selesai) >= CURDATE()",
    ).fetch_one(&state.db).await.unwrap_or((0,));
    render_view(&state, &headers, "pages/cbttoken.html", "Token Ujian", "cbttoken", Some(&user),
        context! { token => tok, sisa_detik => sisa_detik, jadwal_hari_ini => jadwal_hari_ini.0 }).await
}

pub async fn post_generate_token(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let baru = generate_exam_token();
    let _ = sqlx::query("UPDATE token_global SET kode_token = ?, diperbarui_pada = NOW() WHERE id = 1").bind(&baru).execute(&state.db).await;
    let _ = sqlx::query("UPDATE jadwal_ujian SET token_ujian = ? WHERE status_ujian IN ('terjadwal','berlangsung')").bind(&baru).execute(&state.db).await;
    redirect_flash("/cbttoken", "ok", &format!("Token ujian baru berhasil digenerate: {baru}"))
}

// ============================================================================
// BANK SOAL (/cbtbanksoal) — KHUSUS MAPEL AMPU GURU + RUMUS KIMIA & WORD (.DOCX)
// ============================================================================

async fn mapel_untuk_pengguna(state: &AppState, user: &crate::state::SessionUser) -> Vec<(u64, String, String)> {
    if user.is_admin_or_proktor() {
        sqlx::query_as("SELECT id, kode_mapel, nama_mapel FROM mata_pelajaran WHERE status_aktif = 1 ORDER BY nama_mapel ASC")
            .fetch_all(&state.db).await.unwrap_or_default()
    } else {
        sqlx::query_as(
            "SELECT DISTINCT m.id, m.kode_mapel, m.nama_mapel
             FROM guru_mata_pelajaran gm
             INNER JOIN guru g ON g.id = gm.guru_id
             INNER JOIN mata_pelajaran m ON m.id = gm.mata_pelajaran_id
             WHERE g.pengguna_id = ? AND m.status_aktif = 1
             ORDER BY m.nama_mapel ASC",
        ).bind(user.id).fetch_all(&state.db).await.unwrap_or_default()
    }
}

#[derive(Deserialize)]
pub struct BankQuery { pub q: Option<String>, pub mapel: Option<u64>, pub tingkat: Option<String>, pub status: Option<String>, pub mode: Option<String> }

pub async fn get_cbtbanksoal(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<BankQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let daftar_mapel = mapel_untuk_pengguna(&state, &user).await;
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");
    let mapel_id = q.mapel.unwrap_or(0);
    let tingkat = q.tingkat.unwrap_or_default().trim().to_string();
    let status = q.status.unwrap_or_default().trim().to_string();
    let mode_tampil = if q.mode.as_deref() == Some("grid") { "grid" } else { "table" };
    let filter_pembuat = if user.is_admin_or_proktor() { 0u64 } else { user.id };

    let daftar: Vec<(u64, String, String, String, String, String, String, i64, u64, i64, i64)> = sqlx::query_as(
        "SELECT b.id, b.kode_bank, b.judul_bank, m.nama_mapel, b.tingkat, u.nama_lengkap,
                CAST(b.status_publikasi AS CHAR),
                (SELECT COUNT(*) FROM soal s WHERE s.bank_soal_id = b.id AND s.status_aktif = 1),
                b.mata_pelajaran_id,
                (SELECT COUNT(*) FROM jadwal_ujian j WHERE j.bank_soal_id = b.id),
                (SELECT COUNT(*) FROM peserta_ujian pu INNER JOIN jadwal_ujian j2 ON j2.id=pu.jadwal_ujian_id WHERE j2.bank_soal_id = b.id AND pu.status_peserta != 'belum_mulai')
         FROM bank_soal b
         INNER JOIN mata_pelajaran m ON m.id = b.mata_pelajaran_id
         INNER JOIN pengguna u ON u.id = b.pembuat_id
         WHERE (? = 0 OR b.pembuat_id = ?)
           AND (? = 0 OR b.mata_pelajaran_id = ?)
           AND (? = '' OR b.tingkat = ?)
           AND (? = '' OR CAST(b.status_publikasi AS CHAR) = ?)
           AND (? = '' OR b.kode_bank LIKE ? OR b.judul_bank LIKE ? OR m.nama_mapel LIKE ?)
         ORDER BY b.id DESC",
    )
    .bind(filter_pembuat).bind(filter_pembuat)
    .bind(mapel_id).bind(mapel_id)
    .bind(&tingkat).bind(&tingkat)
    .bind(&status).bind(&status)
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/cbtbanksoal.html",
        "Bank Soal & Butir Soal",
        "cbtbanksoal",
        Some(&user),
        context! {
            daftar => daftar,
            daftar_mapel => daftar_mapel,
            cari => cari,
            mapel_id => mapel_id,
            tingkat => tingkat,
            status => status,
            mode_tampil => mode_tampil,
            mode_guru => !user.is_admin_or_proktor(),
        },
    ).await
}

#[derive(Deserialize)]
pub struct BankForm {
    pub kode_bank: String,
    pub judul_bank: String,
    pub mata_pelajaran_id: u64,
    pub tingkat: String,
    pub deskripsi: Option<String>,
    pub status_publikasi: Option<String>,
}

pub async fn post_tambah_bank(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<BankForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    if !user.is_admin() {
        let boleh: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM guru_mata_pelajaran gm INNER JOIN guru g ON g.id = gm.guru_id WHERE g.pengguna_id = ? AND gm.mata_pelajaran_id = ?",
        ).bind(user.id).bind(f.mata_pelajaran_id).fetch_one(&state.db).await.unwrap_or((0,));
        if boleh.0 == 0 {
            return redirect_flash("/cbtbanksoal", "err", "Mata pelajaran tersebut tidak terdaftar pada penugasan mengajar Anda di Master Data Guru.");
        }
    }
    let st = match f.status_publikasi.as_deref().unwrap_or("aktif") {
        "draf" => "draf",
        "arsip" => "arsip",
        _ => "aktif",
    };
    match sqlx::query(
        "INSERT INTO bank_soal (kode_bank, judul_bank, mata_pelajaran_id, tingkat, pembuat_id, deskripsi, status_publikasi)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(f.kode_bank.trim().to_uppercase())
    .bind(f.judul_bank.trim())
    .bind(f.mata_pelajaran_id)
    .bind(f.tingkat.trim())
    .bind(user.id)
    .bind(f.deskripsi.as_deref().unwrap_or("").trim())
    .bind(st)
    .execute(&state.db).await
    {
        Ok(r) => redirect_flash(&format!("/cbtbanksoal/{}", r.last_insert_id()), "ok", "Bank soal berhasil dibuat. Silakan susun atau impor butir soal."),
        Err(e) => redirect_flash("/cbtbanksoal", "err", &format!("Gagal membuat bank soal: {e}")),
    }
}

pub async fn get_detail_bank(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let bank: Option<(u64, String, String, String, String, u64, String)> = sqlx::query_as(
        "SELECT b.id, b.kode_bank, b.judul_bank, m.nama_mapel, b.tingkat, b.pembuat_id, CAST(b.status_publikasi AS CHAR)
         FROM bank_soal b INNER JOIN mata_pelajaran m ON m.id=b.mata_pelajaran_id WHERE b.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(b) = bank else { return redirect_flash("/cbtbanksoal", "err", "Bank soal tidak ditemukan."); };
    if !user.is_admin_or_proktor() && b.5 != user.id { return forbidden_response(); }

    let soal: Vec<(u64, i32, String, f64, String, String, String)> = sqlx::query_as(
        "SELECT id, nomor_urut, CAST(tipe_soal AS CHAR), bobot, pertanyaan, opsi_json, kunci_jawaban
         FROM soal WHERE bank_soal_id = ? AND status_aktif = 1 ORDER BY nomor_urut ASC, id ASC",
    ).bind(id).fetch_all(&state.db).await.unwrap_or_default();

    render_view(&state, &headers, "pages/cbtbanksoal_detail.html", &format!("Bank Soal — {}", b.2), "cbtbanksoal", Some(&user),
        context! { bank => b, soal => soal }).await
}

#[derive(Deserialize)]
pub struct SoalForm {
    pub tipe_soal: String,
    pub bobot: Option<f64>,
    pub pertanyaan: String,
    pub opsi_a: Option<String>,
    pub opsi_b: Option<String>,
    pub opsi_c: Option<String>,
    pub opsi_d: Option<String>,
    pub opsi_e: Option<String>,
    pub kunci_jawaban: String,
    pub pembahasan: Option<String>,
}

pub async fn post_tambah_soal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(bank_id): Path<u64>,
    Form(f): Form<SoalForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }

    let next_no: (i64,) = sqlx::query_as("SELECT COALESCE(MAX(nomor_urut), 0) + 1 FROM soal WHERE bank_soal_id = ?")
        .bind(bank_id).fetch_one(&state.db).await.unwrap_or((1,));

    let tipe = match f.tipe_soal.as_str() {
        "pg_kompleks" | "benar_salah" | "menjodohkan" | "isian_singkat" | "esai" => f.tipe_soal.as_str(),
        _ => "pg",
    };
    let opsi = serde_json::json!({
        "A": sanitize_soal_html(f.opsi_a.as_deref().unwrap_or("")),
        "B": sanitize_soal_html(f.opsi_b.as_deref().unwrap_or("")),
        "C": sanitize_soal_html(f.opsi_c.as_deref().unwrap_or("")),
        "D": sanitize_soal_html(f.opsi_d.as_deref().unwrap_or("")),
        "E": sanitize_soal_html(f.opsi_e.as_deref().unwrap_or("")),
    });
    let _ = sqlx::query(
        "INSERT INTO soal (bank_soal_id, nomor_urut, tipe_soal, bobot, pertanyaan, opsi_json, kunci_jawaban, pembahasan, status_aktif)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1)",
    )
    .bind(bank_id)
    .bind(next_no.0 as i32)
    .bind(tipe)
    .bind(f.bobot.unwrap_or(1.0).max(0.5))
    .bind(sanitize_soal_html(&f.pertanyaan))
    .bind(opsi.to_string())
    .bind(f.kunci_jawaban.trim().to_uppercase())
    .bind(sanitize_soal_html(f.pembahasan.as_deref().unwrap_or("")))
    .execute(&state.db).await;

    state.invalidate_bank_cache(bank_id).await;
    redirect_flash(&format!("/cbtbanksoal/{bank_id}"), "ok", "Butir soal baru berhasil disimpan.")
}

pub async fn post_hapus_soal(State(state): State<Arc<AppState>>, headers: HeaderMap, Path((bank_id, soal_id)): Path<(u64, u64)>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM soal WHERE id = ? AND bank_soal_id = ?").bind(soal_id).bind(bank_id).execute(&state.db).await;
    state.invalidate_bank_cache(bank_id).await;
    redirect_flash(&format!("/cbtbanksoal/{bank_id}"), "ok", "Butir soal dihapus.")
}

pub async fn get_template_word_kimia() -> Response {
    match build_chemistry_docx_template() {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.wordprocessingml.document".to_string()),
                (header::CONTENT_DISPOSITION, "attachment; filename=\"template_soal_kimia_cbt.docx\"".to_string()),
            ],
            bytes,
        ).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

pub async fn post_impor_word(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(bank_id): Path<u64>,
    mut multipart: Multipart,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() || user.is_proktor() { return forbidden_response(); }
    let mut file_bytes: Vec<u8> = Vec::new();
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("berkas_word") {
            if let Ok(b) = field.bytes().await {
                file_bytes = b.to_vec();
            }
        }
    }
    if file_bytes.is_empty() {
        return redirect_flash(&format!("/cbtbanksoal/{bank_id}"), "err", "Pilih berkas Microsoft Word (.docx) terlebih dahulu.");
    }
    match parse_docx_soal(&file_bytes) {
        Ok(items) => {
            let mut no: i32 = sqlx::query_scalar::<_, i64>("SELECT COALESCE(MAX(nomor_urut),0) FROM soal WHERE bank_soal_id = ?")
                .bind(bank_id).fetch_one(&state.db).await.unwrap_or(0) as i32;
            for it in &items {
                no += 1;
                let opsi = serde_json::json!({"A": it.opsi_a, "B": it.opsi_b, "C": it.opsi_c, "D": it.opsi_d, "E": it.opsi_e});
                let _ = sqlx::query(
                    "INSERT INTO soal (bank_soal_id, nomor_urut, tipe_soal, bobot, pertanyaan, opsi_json, kunci_jawaban, pembahasan, status_aktif)
                     VALUES (?, ?, ?, 1.0, ?, ?, ?, '', 1)",
                )
                .bind(bank_id).bind(no).bind(&it.tipe).bind(&it.pertanyaan).bind(opsi.to_string()).bind(&it.kunci)
                .execute(&state.db).await;
            }
            state.invalidate_bank_cache(bank_id).await;
            redirect_flash(&format!("/cbtbanksoal/{bank_id}"), "ok", &format!("Berhasil mengimpor {} soal rumus kimia dari Microsoft Word (.docx).", items.len()))
        }
        Err(e) => redirect_flash(&format!("/cbtbanksoal/{bank_id}"), "err", &e),
    }
}

pub async fn get_ekspor_bank_excel(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(bank_id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let rows: Vec<(i32, String, f64, String, String)> = sqlx::query_as(
        "SELECT nomor_urut, CAST(tipe_soal AS CHAR), bobot, pertanyaan, kunci_jawaban FROM soal WHERE bank_soal_id = ? ORDER BY nomor_urut ASC",
    ).bind(bank_id).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(n,t,b,p,k)| vec![n.to_string(), t, b.to_string(), p, k]).collect();
    xlsx_response(&format!("bank_soal_{bank_id}.xlsx"), "Butir Soal", &["No", "Tipe", "Bobot", "Pertanyaan", "Kunci"], &data)
}

// ============================================================================
// JADWAL UJIAN (/cbtjadwal) + PENUGASAN PESERTA MASSAL PER KELAS / SEMUA AKTIF
// ============================================================================

#[derive(Deserialize)]
pub struct JadwalQuery { pub q: Option<String>, pub status: Option<String>, pub jenis: Option<u64>, pub mode: Option<String> }

pub async fn get_cbtjadwal(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");
    let status = q.status.unwrap_or_default().trim().to_string();
    let jenis_id = q.jenis.unwrap_or(0);
    let mode_tampil = if q.mode.as_deref() == Some("grid") { "grid" } else { "table" };

    let filter_pembuat = if user.is_admin_or_proktor() { 0u64 } else { user.id };
    let bank: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT b.id, b.kode_bank, b.judul_bank FROM bank_soal b WHERE (? = 0 OR b.pembuat_id = ?) ORDER BY b.id DESC",
    ).bind(filter_pembuat).bind(filter_pembuat).fetch_all(&state.db).await.unwrap_or_default();
    let jenis: Vec<(u64, String)> = sqlx::query_as("SELECT id, nama_jenis FROM jenis_ujian WHERE status_aktif=1 ORDER BY kode_jenis ASC").fetch_all(&state.db).await.unwrap_or_default();
    let kelas: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    #[derive(sqlx::FromRow)]
    struct JadwalRow {
        id: u64,
        kode_ujian: String,
        judul_ujian: String,
        nama_mapel: String,
        durasi_menit: i32,
        token_ujian: String,
        mulai_fmt: String,
        status_ujian: String,
        jml_peserta: i64,
        bank_soal_id: u64,
        jenis_ujian_id: Option<u64>,
        mulai_iso: String,
        selesai_iso: String,
        acak_soal: i8,
        acak_opsi: i8,
        tampilkan_nilai: i8,
        maks_pelanggaran: i32,
    }

    let rows: Vec<JadwalRow> = sqlx::query_as(
        "SELECT j.id, j.kode_ujian, j.judul_ujian, m.nama_mapel, j.durasi_menit, j.token_ujian,
                DATE_FORMAT(j.waktu_mulai,'%d/%m/%Y %H:%i') AS mulai_fmt, CAST(j.status_ujian AS CHAR) AS status_ujian,
                (SELECT COUNT(*) FROM peserta_ujian pu WHERE pu.jadwal_ujian_id = j.id) AS jml_peserta,
                j.bank_soal_id, j.jenis_ujian_id,
                DATE_FORMAT(j.waktu_mulai,'%Y-%m-%dT%H:%i') AS mulai_iso, DATE_FORMAT(j.waktu_selesai,'%Y-%m-%dT%H:%i') AS selesai_iso,
                j.acak_soal, j.acak_opsi, j.tampilkan_nilai, j.maks_pelanggaran
         FROM jadwal_ujian j
         INNER JOIN bank_soal b ON b.id=j.bank_soal_id
         INNER JOIN mata_pelajaran m ON m.id=b.mata_pelajaran_id
         INNER JOIN tahun_pelajaran tp ON tp.id=j.tahun_pelajaran_id AND tp.status_aktif=1
         WHERE (? = 0 OR b.pembuat_id = ?)
           AND (? = '' OR CAST(j.status_ujian AS CHAR) = ?)
           AND (? = 0 OR j.jenis_ujian_id = ?)
           AND (? = '' OR j.kode_ujian LIKE ? OR j.judul_ujian LIKE ? OR m.nama_mapel LIKE ?)
         ORDER BY j.id DESC",
    )
    .bind(filter_pembuat).bind(filter_pembuat)
    .bind(&status).bind(&status)
    .bind(jenis_id).bind(jenis_id)
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            serde_json::json!([
                r.id, r.kode_ujian, r.judul_ujian, r.nama_mapel, r.durasi_menit, r.token_ujian,
                r.mulai_fmt, r.status_ujian, r.jml_peserta, r.bank_soal_id, r.jenis_ujian_id.unwrap_or(0),
                r.mulai_iso, r.selesai_iso, r.acak_soal, r.acak_opsi, r.tampilkan_nilai, r.maks_pelanggaran
            ])
        })
        .collect();

    render_view(&state, &headers, "pages/cbtjadwal.html", "Jadwal Ujian CBT", "cbtjadwal", Some(&user),
        context! { daftar => daftar, bank => bank, jenis => jenis, kelas => kelas, cari => cari, status => status, jenis_id => jenis_id, mode_tampil => mode_tampil }).await
}

#[derive(Deserialize)]
pub struct JadwalForm {
    pub kode_ujian: String,
    pub judul_ujian: String,
    pub bank_soal_id: u64,
    pub jenis_ujian_id: Option<u64>,
    pub durasi_menit: i32,
    pub waktu_mulai: String,
    pub waktu_selesai: String,
    pub token_ujian: Option<String>,
    pub kelas_id: Option<u64>,
}

pub async fn post_tambah_jadwal(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<JadwalForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let tp_id: u64 = sqlx::query_scalar("SELECT id FROM tahun_pelajaran WHERE status_aktif = 1 LIMIT 1")
        .fetch_optional(&state.db).await.ok().flatten().unwrap_or(1);
    let token_def: String = sqlx::query_scalar("SELECT kode_token FROM token_global WHERE id = 1")
        .fetch_optional(&state.db).await.ok().flatten().unwrap_or_else(|| "GARUDA".into());
    let tok = f.token_ujian.as_deref().map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).unwrap_or(token_def);
    let wm = f.waktu_mulai.replace('T', " ");
    let ws = f.waktu_selesai.replace('T', " ");

    match sqlx::query(
        "INSERT INTO jadwal_ujian (kode_ujian, judul_ujian, bank_soal_id, jenis_ujian_id, tahun_pelajaran_id, durasi_menit, waktu_mulai, waktu_selesai, token_ujian, status_ujian, dibuat_oleh)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'berlangsung', ?)",
    )
    .bind(f.kode_ujian.trim().to_uppercase())
    .bind(f.judul_ujian.trim())
    .bind(f.bank_soal_id)
    .bind(f.jenis_ujian_id.filter(|v| *v > 0))
    .bind(tp_id)
    .bind(f.durasi_menit.clamp(10, 300))
    .bind(&wm).bind(&ws).bind(&tok).bind(user.id)
    .execute(&state.db).await
    {
        Ok(r) => {
            let jid = r.last_insert_id();
            let dur_detik = f.durasi_menit.clamp(10, 300) * 60;
            // Otomatis daftarkan peserta dari kelas terpilih (atau seluruh siswa aktif jika 0)
            let kid = f.kelas_id.unwrap_or(0);
            let _ = sqlx::query(
                "INSERT IGNORE INTO peserta_ujian (jadwal_ujian_id, siswa_id, status_peserta, sisa_detik)
                 SELECT ?, s.id, 'belum_mulai', ?
                 FROM siswa s INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
                 INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
                 WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)",
            ).bind(jid).bind(dur_detik).bind(kid).bind(kid).execute(&state.db).await;
            redirect_flash("/cbtjadwal", "ok", "Jadwal ujian berhasil dibuat & peserta otomatis didaftarkan.")
        }
        Err(e) => redirect_flash("/cbtjadwal", "err", &format!("Gagal membuat jadwal: {e}")),
    }
}
