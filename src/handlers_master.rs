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
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const JABATAN_STRUKTUR: [&str; 18] = [
    "Wali Kelas",
    "Ketua Kelas",
    "Wakil Ketua",
    "Sekretaris I",
    "Sekretaris II",
    "Bendahara I",
    "Bendahara II",
    "Sie Upacara",
    "Sie Ekstrakurikuler",
    "Sie Olahraga",
    "Sie Keagamaan",
    "Sie Keamanan",
    "Sie Ketertiban",
    "Sie Kebersihan",
    "Sie Keindahan",
    "Sie Kesehatan",
    "Sie Kekeluargaan",
    "Sie Humas",
];

// ============================================================================
// 1. TAHUN PELAJARAN & SEMESTER (/datatahun) — 2 PANEL BERDAMPINGAN
// ============================================================================

pub async fn get_datatahun(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if user.is_siswa() {
        return forbidden_response();
    }
    let daftar: Vec<(u64, String, String, String, String, i8, i64)> = sqlx::query_as(
        "SELECT tp.id, tp.nama_tahun, CAST(tp.semester AS CHAR),
                COALESCE(DATE_FORMAT(tp.tanggal_mulai, '%d/%m/%Y'), '-'),
                COALESCE(DATE_FORMAT(tp.tanggal_selesai, '%d/%m/%Y'), '-'),
                tp.status_aktif,
                (SELECT COUNT(*) FROM kelas k WHERE k.tahun_pelajaran_id = tp.id)
         FROM tahun_pelajaran tp
         ORDER BY tp.status_aktif DESC, tp.nama_tahun DESC, tp.semester DESC",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let mut smt_aktif = String::new();
    let mut tahun_aktif_label = String::new();
    for r in &daftar {
        if r.5 == 1 {
            smt_aktif = r.2.to_lowercase();
            tahun_aktif_label = format!("{} {}", r.1, if r.2 == "genap" { "Genap" } else { "Ganjil" });
            break;
        }
    }

    render_view(
        &state,
        &headers,
        "pages/datatahun.html",
        "Tahun Pelajaran & Semester",
        "datatahun",
        Some(&user),
        context! { daftar => daftar, smt_aktif => smt_aktif, tahun_aktif_label => tahun_aktif_label },
    )
    .await
}

#[derive(Deserialize)]
pub struct TahunForm {
    pub _csrf: Option<String>,
    pub nama_tahun: String,
    pub semester: String,
    pub tanggal_mulai: Option<String>,
    pub tanggal_selesai: Option<String>,
    pub status_aktif: Option<String>,
}

pub async fn post_tambah_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<TahunForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datatahun", "err", "Token CSRF tidak valid.");
    }
    let sem = if f.semester.eq_ignore_ascii_case("genap") { "genap" } else { "ganjil" };
    let aktif: i8 = if f.status_aktif.as_deref() == Some("1") { 1 } else { 0 };
    if aktif == 1 {
        let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 0")
            .execute(&state.db)
            .await;
    }
    let t_mulai = f.tanggal_mulai.as_deref().filter(|s| !s.is_empty());
    let t_selesai = f.tanggal_selesai.as_deref().filter(|s| !s.is_empty());
    match sqlx::query(
        "INSERT INTO tahun_pelajaran (nama_tahun, semester, tanggal_mulai, tanggal_selesai, status_aktif)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(f.nama_tahun.trim())
    .bind(sem)
    .bind(t_mulai)
    .bind(t_selesai)
    .bind(aktif)
    .execute(&state.db)
    .await
    {
        Ok(_) => {
            if aktif == 1 {
                let lbl = format!("{} {}", f.nama_tahun.trim(), if sem == "genap" { "Genap" } else { "Ganjil" });
                let _ = sqlx::query("UPDATE pengaturan_sekolah SET nilai = ? WHERE kunci = 'tahun_pelajaran_aktif'")
                    .bind(&lbl).execute(&state.db).await;
                state.invalidate_settings().await;
            }
            redirect_flash("/datatahun", "ok", "Tahun pelajaran baru berhasil ditambahkan.")
        }
        Err(e) => redirect_flash("/datatahun", "err", &format!("Gagal menambah tahun pelajaran: {e}")),
    }
}

pub async fn post_aktifkan_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT nama_tahun, CAST(semester AS CHAR) FROM tahun_pelajaran WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();
    let Some((nama, sem)) = row else {
        return redirect_flash("/datatahun", "err", "Tahun pelajaran tidak ditemukan.");
    };
    let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 0").execute(&state.db).await;
    let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 1 WHERE id = ?").bind(id).execute(&state.db).await;
    let lbl = format!("{nama} {}", if sem == "genap" { "Genap" } else { "Ganjil" });
    let _ = sqlx::query("UPDATE pengaturan_sekolah SET nilai = ? WHERE kunci = 'tahun_pelajaran_aktif'")
        .bind(&lbl).execute(&state.db).await;
    state.invalidate_settings().await;
    state.catat_log(Some(&user), "aktifkan_tahun", "tahun_pelajaran", &lbl, &extract_ip(&headers)).await;
    redirect_flash("/datatahun", "ok", &format!("Tahun pelajaran aktif diubah menjadi {lbl}."))
}

#[derive(Deserialize)]
pub struct GantiSemesterForm {
    pub _csrf: Option<String>,
    pub semester: String,
}

pub async fn post_ganti_semester(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<GantiSemesterForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let sem = if f.semester.eq_ignore_ascii_case("genap") { "genap" } else { "ganjil" };
    let aktif: Option<(u64, String)> = sqlx::query_as(
        "SELECT id, nama_tahun FROM tahun_pelajaran WHERE status_aktif = 1 LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();
    let Some((_, nama_tahun)) = aktif else {
        return redirect_flash("/datatahun", "err", "Belum ada tahun pelajaran aktif.");
    };

    let target: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM tahun_pelajaran WHERE nama_tahun = ? AND semester = ? LIMIT 1",
    )
    .bind(&nama_tahun)
    .bind(sem)
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();

    let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 0").execute(&state.db).await;
    if let Some((tid,)) = target {
        let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 1 WHERE id = ?").bind(tid).execute(&state.db).await;
    } else {
        let _ = sqlx::query("INSERT INTO tahun_pelajaran (nama_tahun, semester, status_aktif) VALUES (?, ?, 1)")
            .bind(&nama_tahun).bind(sem).execute(&state.db).await;
    }
    let lbl = format!("{nama_tahun} {}", if sem == "genap" { "Genap" } else { "Ganjil" });
    let _ = sqlx::query("UPDATE pengaturan_sekolah SET nilai = ? WHERE kunci = 'tahun_pelajaran_aktif'")
        .bind(&lbl).execute(&state.db).await;
    state.invalidate_settings().await;
    redirect_flash("/datatahun", "ok", &format!("Semester aktif berhasil diubah menjadi {lbl}."))
}

pub async fn post_hapus_tahun(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let cek: Option<(i8, i64)> = sqlx::query_as(
        "SELECT status_aktif, (SELECT COUNT(*) FROM kelas WHERE tahun_pelajaran_id = ?) FROM tahun_pelajaran WHERE id = ?",
    )
    .bind(id).bind(id).fetch_optional(&state.db).await.ok().flatten();
    if let Some((aktif, jml_k)) = cek {
        if aktif == 1 {
            return redirect_flash("/datatahun", "err", "Tahun pelajaran aktif tidak boleh dihapus.");
        }
        if jml_k > 0 {
            return redirect_flash("/datatahun", "err", "Tahun pelajaran masih memiliki kelas terdaftar.");
        }
    }
    let _ = sqlx::query("DELETE FROM tahun_pelajaran WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/datatahun", "ok", "Tahun pelajaran berhasil dihapus.")
}

// ============================================================================
// 2. MATA PELAJARAN (/datamapel)
// ============================================================================

#[derive(Deserialize)]
pub struct CariQuery {
    pub q: Option<String>,
}

#[derive(Deserialize)]
pub struct MapelQuery {
    pub q: Option<String>,
    pub kelompok: Option<String>,
}

pub async fn get_datamapel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<MapelQuery>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if user.is_siswa() {
        return forbidden_response();
    }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let kelompok = q.kelompok.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");
    let daftar: Vec<(u64, String, String, String, i32, i8)> = sqlx::query_as(
        "SELECT id, kode_mapel, nama_mapel, kelompok, kkm, status_aktif
         FROM mata_pelajaran
         WHERE (? = '' OR kode_mapel LIKE ? OR nama_mapel LIKE ? OR kelompok LIKE ?)
           AND (? = '' OR kelompok = ?)
         ORDER BY status_aktif DESC, nama_mapel ASC",
    )
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
    .bind(&kelompok).bind(&kelompok)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar_kelompok: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT kelompok FROM mata_pelajaran WHERE kelompok != '' ORDER BY kelompok ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/datamapel.html",
        "Mata Pelajaran",
        "datamapel",
        Some(&user),
        context! { daftar => daftar, daftar_kelompok => daftar_kelompok, kelompok => kelompok, cari => cari },
    )
    .await
}

#[derive(Deserialize)]
pub struct MapelForm {
    pub _csrf: Option<String>,
    pub kode_mapel: String,
    pub nama_mapel: String,
    pub kelompok: Option<String>,
    pub kkm: Option<i32>,
}

pub async fn post_tambah_mapel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<MapelForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let kode = f.kode_mapel.trim().to_uppercase();
    let nama = f.nama_mapel.trim();
    let kel = f.kelompok.as_deref().unwrap_or("Umum").trim();
    let kkm = f.kkm.unwrap_or(75).clamp(0, 100);
    match sqlx::query(
        "INSERT INTO mata_pelajaran (kode_mapel, nama_mapel, kelompok, kkm, status_aktif) VALUES (?, ?, ?, ?, 1)
         ON DUPLICATE KEY UPDATE nama_mapel=VALUES(nama_mapel), kelompok=VALUES(kelompok), kkm=VALUES(kkm), status_aktif=1",
    )
    .bind(&kode).bind(nama).bind(kel).bind(kkm)
    .execute(&state.db).await
    {
        Ok(_) => redirect_flash("/datamapel", "ok", &format!("Mata pelajaran {nama} berhasil disimpan.")),
        Err(e) => redirect_flash("/datamapel", "err", &format!("Gagal menyimpan mapel: {e}")),
    }
}

pub async fn post_hapus_mapel(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("UPDATE mata_pelajaran SET status_aktif = 0 WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/datamapel", "ok", "Mata pelajaran dinonaktifkan.")
}

pub async fn get_ekspor_mapel(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let rows: Vec<(String, String, String, i32, i8)> = sqlx::query_as(
        "SELECT kode_mapel, nama_mapel, kelompok, kkm, status_aktif FROM mata_pelajaran ORDER BY nama_mapel ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(kd, nm, kel, kkm, st)| {
        vec![kd, nm, kel, kkm.to_string(), if st == 1 { "Aktif".into() } else { "Nonaktif".into() }]
    }).collect();
    xlsx_response("mata_pelajaran.xlsx", "Mata Pelajaran", &["Kode", "Nama Mata Pelajaran", "Kelompok", "KKM", "Status"], &data)
}

// ============================================================================
// 3. JURUSAN (/datajurusan)
// ============================================================================

pub async fn get_datajurusan(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let daftar: Vec<(u64, String, String, String, i8)> = sqlx::query_as(
        "SELECT id, kode_jurusan, nama_jurusan, keterangan, status_aktif FROM jurusan ORDER BY kode_jurusan ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/datajurusan.html", "Data Jurusan", "datajurusan", Some(&user), context! { daftar => daftar }).await
}

#[derive(Deserialize)]
pub struct JurusanForm {
    pub kode_jurusan: String,
    pub nama_jurusan: String,
    pub keterangan: Option<String>,
}

pub async fn post_tambah_jurusan(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<JurusanForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query(
        "INSERT INTO jurusan (kode_jurusan, nama_jurusan, keterangan, status_aktif) VALUES (?, ?, ?, 1)
         ON DUPLICATE KEY UPDATE nama_jurusan=VALUES(nama_jurusan), keterangan=VALUES(keterangan), status_aktif=1",
    )
    .bind(f.kode_jurusan.trim().to_uppercase())
    .bind(f.nama_jurusan.trim())
    .bind(f.keterangan.as_deref().unwrap_or("").trim())
    .execute(&state.db).await;
    redirect_flash("/datajurusan", "ok", "Jurusan berhasil disimpan.")
}

pub async fn post_hapus_jurusan(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("DELETE FROM jurusan WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/datajurusan", "ok", "Jurusan berhasil dihapus.")
}

// ============================================================================
// 4. KELAS / ROMBEL (/datakelas) — WALI KELAS, TAMBAH SEKALIGUS, DETAIL, KENAIKAN
// ============================================================================

#[derive(Deserialize)]
pub struct KelasQuery {
    pub q: Option<String>,
    pub tahun: Option<u64>,
    pub tingkat: Option<String>,
}

pub async fn get_datakelas(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<KelasQuery>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }

    let daftar_tahun: Vec<(u64, String, String, i8)> = sqlx::query_as(
        "SELECT id, nama_tahun, CAST(semester AS CHAR), status_aktif FROM tahun_pelajaran ORDER BY status_aktif DESC, id DESC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let aktif_tp = daftar_tahun.iter().find(|t| t.3 == 1);
    let aktif_tp_id = aktif_tp.map(|t| t.0).unwrap_or(0);
    let semester_aktif = aktif_tp.map(|t| t.2.clone()).unwrap_or_else(|| "ganjil".into());
    let tahun_aktif_label = aktif_tp
        .map(|t| format!("{} ({})", t.1, if t.2 == "genap" { "Genap" } else { "Ganjil" }))
        .unwrap_or_default();
    let tahun_id = q.tahun.unwrap_or(aktif_tp_id);
    let cari = q.q.unwrap_or_default().trim().to_string();
    let tingkat = q.tingkat.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let daftar: Vec<(u64, String, String, String, String, i32, i8, i64, String, String, String)> = sqlx::query_as(
        "SELECT k.id, k.kode_kelas, k.nama_kelas, k.tingkat, k.jurusan, k.kapasitas, k.status_aktif,
                (SELECT COUNT(*) FROM siswa s WHERE s.kelas_id = k.id AND s.status_aktif = 1),
                COALESCE(uw.nama_lengkap, ''), tp.nama_tahun, CAST(tp.semester AS CHAR)
         FROM kelas k
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id
         LEFT JOIN guru gw ON gw.id = k.wali_kelas_guru_id
         LEFT JOIN pengguna uw ON uw.id = gw.pengguna_id
         WHERE (? = 0 OR k.tahun_pelajaran_id = ?)
           AND (? = '' OR k.tingkat = ?)
           AND (? = '' OR k.nama_kelas LIKE ? OR k.kode_kelas LIKE ?)
         ORDER BY tp.status_aktif DESC, FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    )
    .bind(tahun_id).bind(tahun_id)
    .bind(&tingkat).bind(&tingkat)
    .bind(&cari).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar_guru: Vec<(u64, String)> = sqlx::query_as(
        "SELECT g.id, u.nama_lengkap FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.status_aktif = 1 ORDER BY u.nama_lengkap ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let daftar_jurusan: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kode_jurusan, nama_jurusan FROM jurusan WHERE status_aktif = 1 ORDER BY nama_jurusan ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/datakelas.html",
        "Kelas / Rombel",
        "datakelas",
        Some(&user),
        context! {
            daftar => daftar,
            daftar_tahun => daftar_tahun,
            daftar_guru => daftar_guru,
            daftar_jurusan => daftar_jurusan,
            tahun_id => tahun_id,
            aktif_tp_id => aktif_tp_id,
            semester_aktif => semester_aktif,
            tahun_aktif_label => tahun_aktif_label,
            tingkat => tingkat,
            cari => cari,
        },
    )
    .await
}

#[derive(Deserialize)]
pub struct KelasForm {
    pub tahun_pelajaran_id: u64,
    pub kode_kelas: String,
    pub nama_kelas: String,
    pub tingkat: String,
    pub jurusan: Option<String>,
    pub wali_kelas_guru_id: Option<u64>,
    pub kapasitas: Option<i32>,
}

pub async fn post_tambah_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<KelasForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let wali = f.wali_kelas_guru_id.filter(|id| *id > 0);
    let _ = sqlx::query(
        "INSERT INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, wali_kelas_guru_id, kapasitas, status_aktif)
         VALUES (?, ?, ?, ?, ?, ?, ?, 1)
         ON DUPLICATE KEY UPDATE nama_kelas=VALUES(nama_kelas), tingkat=VALUES(tingkat), jurusan=VALUES(jurusan),
           wali_kelas_guru_id=VALUES(wali_kelas_guru_id), kapasitas=VALUES(kapasitas), status_aktif=1",
    )
    .bind(f.tahun_pelajaran_id)
    .bind(f.kode_kelas.trim().to_uppercase())
    .bind(f.nama_kelas.trim())
    .bind(f.tingkat.trim())
    .bind(f.jurusan.as_deref().unwrap_or("Umum").trim())
    .bind(wali)
    .bind(f.kapasitas.unwrap_or(36))
    .execute(&state.db).await;
    redirect_flash("/datakelas", "ok", "Kelas berhasil disimpan.")
}

#[derive(Deserialize)]
pub struct KelasMassalForm {
    pub tahun_pelajaran_id: u64,
    pub tingkat: String,
    pub pola_nama: Option<String>,
    pub jurusan: Option<String>,
    pub format_penomoran: String,
    pub mulai_dari: String,
    pub jumlah: i32,
    pub kapasitas: Option<i32>,
}

pub async fn post_kelas_massal(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<KelasMassalForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let jml = f.jumlah.clamp(1, 20);
    let pola = f.pola_nama.as_deref().unwrap_or("").trim();
    let jur = f.jurusan.as_deref().unwrap_or("Kurikulum Merdeka").trim();
    let kap = f.kapasitas.unwrap_or(36).clamp(1, 200);
    let mut dibuat = 0;

    let mulai_a: i32 = f.mulai_dari.trim().parse().unwrap_or(1).max(1);
    let mulai_h: u8 = f.mulai_dari.trim().to_uppercase().bytes().next().filter(|b| (b'A'..=b'Z').contains(b)).unwrap_or(b'A');

    for i in 0..jml {
        let akh = if f.format_penomoran == "huruf" {
            let c = mulai_h + i as u8;
            if c > b'Z' { break; }
            (c as char).to_string()
        } else {
            (mulai_a + i).to_string()
        };
        let nama = if pola.is_empty() {
            format!("{} {akh}", f.tingkat.trim())
        } else {
            format!("{} {pola} {akh}", f.tingkat.trim())
        };
        let kode: String = nama
            .to_uppercase()
            .replace(' ', "-")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(36)
            .collect();
        if let Ok(res) = sqlx::query(
            "INSERT IGNORE INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, kapasitas, status_aktif)
             VALUES (?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(f.tahun_pelajaran_id).bind(&kode).bind(&nama).bind(f.tingkat.trim()).bind(jur).bind(kap)
        .execute(&state.db).await {
            if res.rows_affected() > 0 { dibuat += 1; }
        }
    }
    redirect_flash("/datakelas", "ok", &format!("Berhasil menambahkan {dibuat} kelas sekaligus."))
}

pub async fn get_detail_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }

    let kelas: Option<(u64, String, String, String, String, i32, String, String, String, i8)> = sqlx::query_as(
        "SELECT k.id, k.kode_kelas, k.nama_kelas, k.tingkat, k.jurusan, k.kapasitas,
                COALESCE(uw.nama_lengkap, 'Belum ditetapkan'), tp.nama_tahun, CAST(tp.semester AS CHAR), k.status_aktif
         FROM kelas k
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id
         LEFT JOIN guru gw ON gw.id = k.wali_kelas_guru_id
         LEFT JOIN pengguna uw ON uw.id = gw.pengguna_id
         WHERE k.id = ?",
    ).bind(id).fetch_optional(&state.db).await.ok().flatten();
    let Some(k) = kelas else {
        return redirect_flash("/datakelas", "err", "Kelas tidak ditemukan.");
    };
    let siswa: Vec<(u64, String, String, String, String, String, i8)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, s.nis, COALESCE(s.nisn,''), COALESCE(s.nomor_peserta,''), CAST(s.jenis_kelamin AS CHAR), s.status_aktif
         FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id
         WHERE s.kelas_id = ? ORDER BY s.status_aktif DESC, u.nama_lengkap ASC",
    ).bind(id).fetch_all(&state.db).await.unwrap_or_default();

    let struktur_db: Vec<(String, u64, String)> = sqlx::query_as(
        "SELECT sk.jabatan, sk.siswa_id, u.nama_lengkap FROM struktur_kelas sk
         INNER JOIN siswa s ON s.id = sk.siswa_id INNER JOIN pengguna u ON u.id = s.pengguna_id
         WHERE sk.kelas_id = ? ORDER BY sk.urutan ASC",
    ).bind(id).fetch_all(&state.db).await.unwrap_or_default();

    let mut peta_struktur: HashMap<String, (u64, String)> = HashMap::new();
    for (jab, sid, nm) in struktur_db {
        peta_struktur.insert(jab.to_lowercase(), (sid, nm));
    }

    let mut struktur_lengkap: Vec<(usize, String, String, u64)> = Vec::with_capacity(18);
    for (idx, jab) in JABATAN_STRUKTUR.iter().enumerate() {
        if idx == 0 {
            struktur_lengkap.push((1, (*jab).to_string(), k.6.clone(), 0));
        } else if let Some((sid, nm)) = peta_struktur.get(&jab.to_lowercase()) {
            struktur_lengkap.push((idx + 1, (*jab).to_string(), nm.clone(), *sid));
        } else {
            struktur_lengkap.push((idx + 1, (*jab).to_string(), String::new(), 0));
        }
    }

    render_view(
        &state,
        &headers,
        "pages/datakelas_detail.html",
        &format!("Detail Kelas — {}", k.2),
        "datakelas",
        Some(&user),
        context! {
            kelas => k,
            siswa => siswa,
            struktur => struktur_lengkap,
        },
    ).await
}

pub async fn post_simpan_struktur_kelas(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, form.get("_csrf").map(|s| s.as_str()).unwrap_or("")) {
        return redirect_flash(&format!("/datakelas/{id}/detail"), "err", "Token CSRF tidak valid.");
    }

    let _ = sqlx::query("DELETE FROM struktur_kelas WHERE kelas_id = ?").bind(id).execute(&state.db).await;
    let mut tersimpan = 0;
    for (idx, jab) in JABATAN_STRUKTUR.iter().enumerate().skip(1) {
        let key = format!("pos_{idx}");
        if let Some(raw) = form.get(&key) {
            if let Ok(sid) = raw.trim().parse::<u64>() {
                if sid > 0 {
                    let _ = sqlx::query(
                        "INSERT INTO struktur_kelas (kelas_id, jabatan, siswa_id, urutan) VALUES (?, ?, ?, ?)",
                    )
                    .bind(id)
                    .bind(*jab)
                    .bind(sid)
                    .bind((idx + 1) as i32)
                    .execute(&state.db)
                    .await;
                    tersimpan += 1;
                }
            }
        }
    }
    redirect_flash(
        &format!("/datakelas/{id}/detail"),
        "ok",
        &format!("Struktur organisasi kelas berhasil disimpan ({tersimpan} jabatan terisi)."),
    )
}

async fn render_kelas_form(state: &AppState, headers: &HeaderMap, user: &crate::state::SessionUser, edit_id: Option<u64>) -> Response {
    let daftar_tahun: Vec<(u64, String, String, i8)> = sqlx::query_as(
        "SELECT id, nama_tahun, CAST(semester AS CHAR), status_aktif FROM tahun_pelajaran ORDER BY status_aktif DESC, id DESC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let aktif_tp_id = daftar_tahun.iter().find(|t| t.3 == 1).map(|t| t.0).unwrap_or(0);

    let daftar_jurusan: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kode_jurusan, nama_jurusan FROM jurusan WHERE status_aktif = 1 ORDER BY nama_jurusan ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let daftar_guru: Vec<(u64, String)> = sqlx::query_as(
        "SELECT g.id, u.nama_lengkap FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.status_aktif = 1 ORDER BY u.nama_lengkap ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let kelas: (u64, String, String, String, String, u64, i32, u64) = if let Some(kid) = edit_id {
        let row: Option<(u64, String, String, String, String, Option<u64>, i32, u64)> = sqlx::query_as(
            "SELECT id, kode_kelas, nama_kelas, tingkat, jurusan, wali_kelas_guru_id, kapasitas, tahun_pelajaran_id
             FROM kelas WHERE id = ?",
        ).bind(kid).fetch_optional(&state.db).await.ok().flatten();
        let Some(r) = row else {
            return redirect_flash("/datakelas", "err", "Kelas tidak ditemukan.");
        };
        (r.0, r.1, r.2, r.3, r.4, r.5.unwrap_or(0), r.6, r.7)
    } else {
        (0, String::new(), String::new(), "X".into(), "Kurikulum Merdeka".into(), 0, 36, aktif_tp_id)
    };

    let siswa_kelas: Vec<(u64, String, String)> = if let Some(kid) = edit_id {
        sqlx::query_as(
            "SELECT s.id, u.nama_lengkap, s.nis
             FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id
             WHERE s.kelas_id = ? AND s.status_aktif = 1
             ORDER BY u.nama_lengkap ASC",
        ).bind(kid).fetch_all(&state.db).await.unwrap_or_default()
    } else {
        Vec::new()
    };

    let siswa_tersedia: Vec<(u64, String, String, String, i8)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, s.nis, COALESCE(k.nama_kelas, 'Belum Punya Kelas'),
                IF(s.kelas_id IS NULL, 1, 0)
         FROM siswa s
         INNER JOIN pengguna u ON u.id = s.pengguna_id
         LEFT JOIN kelas k ON k.id = s.kelas_id
         WHERE s.status_aktif = 1 AND (s.kelas_id IS NULL OR s.kelas_id != ?)
         ORDER BY IF(s.kelas_id IS NULL, 0, 1), u.nama_lengkap ASC",
    ).bind(edit_id.unwrap_or(0)).fetch_all(&state.db).await.unwrap_or_default();

    let ketua_siswa_id: u64 = if let Some(kid) = edit_id {
        sqlx::query_scalar(
            "SELECT siswa_id FROM struktur_kelas WHERE kelas_id = ? AND LOWER(jabatan) = 'ketua kelas' LIMIT 1",
        ).bind(kid).fetch_optional(&state.db).await.ok().flatten().unwrap_or(0)
    } else {
        0
    };

    let judul = if edit_id.is_some() {
        format!("Edit Kelas — {}", kelas.2)
    } else {
        "Tambah Kelas Baru".to_string()
    };

    render_view(
        state,
        headers,
        "pages/datakelas_form.html",
        &judul,
        "datakelas",
        Some(user),
        context! {
            mode => if edit_id.is_some() { "edit" } else { "add" },
            kelas => kelas,
            daftar_tahun => daftar_tahun,
            daftar_jurusan => daftar_jurusan,
            daftar_guru => daftar_guru,
            siswa_kelas => siswa_kelas,
            siswa_tersedia => siswa_tersedia,
            ketua_siswa_id => ketua_siswa_id,
        },
    ).await
}

pub async fn get_form_kelas_baru(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    render_kelas_form(&state, &headers, &user, None).await
}

pub async fn get_edit_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    render_kelas_form(&state, &headers, &user, Some(id)).await
}

#[derive(Deserialize)]
pub struct KelasFullForm {
    pub _csrf: Option<String>,
    pub tahun_pelajaran_id: u64,
    pub kode_kelas: String,
    pub nama_kelas: String,
    pub tingkat: String,
    pub jurusan: Option<String>,
    pub wali_kelas_guru_id: Option<u64>,
    pub kapasitas: Option<i32>,
    pub siswa_ids: Option<String>,
    pub ketua_siswa_id: Option<u64>,
}

async fn save_kelas_full(
    state: &AppState,
    headers: &HeaderMap,
    user: &crate::state::SessionUser,
    edit_id: Option<u64>,
    f: KelasFullForm,
) -> Response {
    let back = edit_id
        .map(|id| format!("/datakelas/{id}/edit"))
        .unwrap_or_else(|| "/datakelas/add".into());
    if !check_csrf(Some(user), headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let kode = f.kode_kelas.trim().to_uppercase();
    let nama = f.nama_kelas.trim().to_string();
    let tingkat = f.tingkat.trim().to_string();
    let jurusan = f.jurusan.as_deref().unwrap_or("Umum").trim().to_string();
    let wali = f.wali_kelas_guru_id.filter(|v| *v > 0);
    let kap = f.kapasitas.unwrap_or(36).clamp(1, 200);

    let kelas_id: u64 = if let Some(kid) = edit_id {
        if let Err(e) = sqlx::query(
            "UPDATE kelas SET tahun_pelajaran_id=?, kode_kelas=?, nama_kelas=?, tingkat=?, jurusan=?,
                              wali_kelas_guru_id=?, kapasitas=?, status_aktif=1
             WHERE id=?",
        )
        .bind(f.tahun_pelajaran_id).bind(&kode).bind(&nama).bind(&tingkat)
        .bind(&jurusan).bind(wali).bind(kap).bind(kid)
        .execute(&state.db).await
        {
            return redirect_flash(&back, "err", &format!("Gagal memperbarui kelas: {e}"));
        }
        kid
    } else {
        match sqlx::query(
            "INSERT INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, wali_kelas_guru_id, kapasitas, status_aktif)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(f.tahun_pelajaran_id).bind(&kode).bind(&nama).bind(&tingkat)
        .bind(&jurusan).bind(wali).bind(kap)
        .execute(&state.db).await
        {
            Ok(res) => res.last_insert_id(),
            Err(e) => return redirect_flash(&back, "err", &format!("Gagal membuat kelas baru: {e}")),
        }
    };

    // Sinkronisasi daftar siswa kelas dari Dual-Listbox
    let selected_ids: HashSet<u64> = f
        .siswa_ids
        .as_deref()
        .unwrap_or("")
        .split(',')
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .filter(|id| *id > 0)
        .collect();

    if edit_id.is_some() {
        let existing: Vec<(u64,)> = sqlx::query_as("SELECT id FROM siswa WHERE kelas_id = ?")
            .bind(kelas_id).fetch_all(&state.db).await.unwrap_or_default();
        for (sid,) in existing {
            if !selected_ids.contains(&sid) {
                let _ = sqlx::query("UPDATE siswa SET kelas_id = NULL WHERE id = ?")
                    .bind(sid).execute(&state.db).await;
            }
        }
    }
    for &sid in &selected_ids {
        let _ = sqlx::query("UPDATE siswa SET kelas_id = ?, status_aktif = 1 WHERE id = ?")
            .bind(kelas_id).bind(sid).execute(&state.db).await;
    }

    // Simpan Ketua Kelas ke struktur_kelas
    let _ = sqlx::query("DELETE FROM struktur_kelas WHERE kelas_id = ? AND LOWER(jabatan) = 'ketua kelas'")
        .bind(kelas_id).execute(&state.db).await;
    if let Some(ketua_id) = f.ketua_siswa_id.filter(|v| *v > 0 && selected_ids.contains(v)) {
        let _ = sqlx::query(
            "INSERT INTO struktur_kelas (kelas_id, jabatan, siswa_id, urutan) VALUES (?, 'Ketua Kelas', ?, 2)",
        )
        .bind(kelas_id).bind(ketua_id).execute(&state.db).await;
    }

    state.catat_log(
        Some(user),
        if edit_id.is_some() { "edit_kelas" } else { "tambah_kelas" },
        "datakelas",
        &format!("Simpan kelas {nama} ({} siswa)", selected_ids.len()),
        &extract_ip(headers),
    ).await;

    redirect_flash(
        &format!("/datakelas/{kelas_id}/detail"),
        "ok",
        &format!("Kelas {nama} berhasil disimpan ({} siswa terdaftar).", selected_ids.len()),
    )
}

pub async fn post_form_kelas_baru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<KelasFullForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    save_kelas_full(&state, &headers, &user, None, f).await
}

pub async fn post_edit_kelas(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<KelasFullForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    save_kelas_full(&state, &headers, &user, Some(id), f).await
}

pub async fn get_kenaikan_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let daftar_tahun: Vec<(u64, String, String, i8)> = sqlx::query_as(
        "SELECT id, nama_tahun, CAST(semester AS CHAR), status_aktif FROM tahun_pelajaran ORDER BY status_aktif DESC, id DESC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let aktif_tp = daftar_tahun.iter().find(|t| t.3 == 1).cloned();
    let aktif_id = aktif_tp.as_ref().map(|t| t.0).unwrap_or(0);
    let mode = if aktif_tp.as_ref().map(|t| t.2.as_str()) == Some("genap") { "semester" } else { "kenaikan" };

    let kelas_semua: Vec<(u64, u64, String, String, String, i64, String, String)> = sqlx::query_as(
        "SELECT k.id, k.tahun_pelajaran_id, k.kode_kelas, k.nama_kelas, k.tingkat,
                (SELECT COUNT(*) FROM siswa s WHERE s.kelas_id = k.id AND s.status_aktif = 1),
                tp.nama_tahun, CAST(tp.semester AS CHAR)
         FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id
         WHERE k.status_aktif = 1
         ORDER BY tp.status_aktif DESC, FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/datakelas_kenaikan.html",
        if mode == "semester" { "Atur Kelas Semester" } else { "Kenaikan Kelas" },
        "datakelas",
        Some(&user),
        context! {
            mode => mode,
            aktif_id => aktif_id,
            daftar_tahun => daftar_tahun,
            kelas_semua => kelas_semua,
        },
    ).await
}

#[derive(Deserialize)]
pub struct KenaikanForm {
    pub _csrf: Option<String>,
    pub sumber_tahun_id: u64,
    pub mode_salin: String,
    pub pindah_siswa: Option<String>,
}

pub async fn post_kenaikan_kelas(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<KenaikanForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/datakelas/kenaikan", "err", "Token CSRF tidak valid.");
    }
    let Some(target_tp_id) = sqlx::query_scalar::<_, u64>("SELECT id FROM tahun_pelajaran WHERE status_aktif = 1 LIMIT 1")
        .fetch_optional(&state.db).await.ok().flatten()
    else {
        return redirect_flash("/datakelas/kenaikan", "err", "Tahun pelajaran aktif tidak ditemukan.");
    };
    if f.sumber_tahun_id == target_tp_id {
        return redirect_flash("/datakelas/kenaikan", "err", "Tahun pelajaran asal harus berbeda dengan tahun pelajaran aktif.");
    }
    let sumber_kelas: Vec<(u64, String, String, String, String, Option<u64>, i32)> = sqlx::query_as(
        "SELECT id, kode_kelas, nama_kelas, tingkat, jurusan, wali_kelas_guru_id, kapasitas
         FROM kelas WHERE tahun_pelajaran_id = ? AND status_aktif = 1",
    ).bind(f.sumber_tahun_id).fetch_all(&state.db).await.unwrap_or_default();

    let naik = f.mode_salin == "naik";
    let pindah = f.pindah_siswa.as_deref() == Some("1");
    let mut disalin = 0;
    let mut siswa_dipindah = 0;

    for (old_id, kode_lama, nama_lama, tingkat_lama, jurusan, wali, kap) in sumber_kelas {
        let (tingkat_baru, nama_baru, kode_baru) = if naik {
            let next_t = match tingkat_lama.as_str() {
                "VII" => Some("VIII"),
                "VIII" => Some("IX"),
                "X" => Some("XI"),
                "XI" => Some("XII"),
                _ => None,
            };
            let Some(nt) = next_t else { continue; };
            let nb = nama_lama.replacen(&tingkat_lama, nt, 1);
            let kb = kode_lama.replacen(&tingkat_lama, nt, 1);
            (nt.to_string(), nb, kb)
        } else {
            (tingkat_lama, nama_lama, kode_lama)
        };

        let _ = sqlx::query(
            "INSERT IGNORE INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, wali_kelas_guru_id, kapasitas, status_aktif)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(target_tp_id).bind(&kode_baru).bind(&nama_baru).bind(&tingkat_baru)
        .bind(&jurusan).bind(wali).bind(kap)
        .execute(&state.db).await;

        if let Some(new_kid) = sqlx::query_scalar::<_, u64>(
            "SELECT id FROM kelas WHERE tahun_pelajaran_id = ? AND kode_kelas = ? LIMIT 1",
        ).bind(target_tp_id).bind(&kode_baru).fetch_optional(&state.db).await.ok().flatten() {
            disalin += 1;
            if pindah {
                if let Ok(r) = sqlx::query("UPDATE siswa SET kelas_id = ? WHERE kelas_id = ? AND status_aktif = 1")
                    .bind(new_kid).bind(old_id).execute(&state.db).await {
                    siswa_dipindah += r.rows_affected();
                }
            }
        }
    }
    redirect_flash(
        "/datakelas",
        "ok",
        &format!("Berhasil menyalin {disalin} kelas ke semester aktif ({siswa_dipindah} siswa dipindahkan)."),
    )
}

pub async fn post_hapus_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(id): Path<u64>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("UPDATE kelas SET status_aktif = 0 WHERE id = ?").bind(id).execute(&state.db).await;
    redirect_flash("/datakelas", "ok", "Kelas berhasil dinonaktifkan.")
}

// ============================================================================
// 5. DATA SISWA (/datasiswa) — FILTER KETAT TAHUN AKTIF, EKSPOR EXCEL, KARTU
// ============================================================================

#[derive(Deserialize)]
pub struct SiswaQuery {
    pub q: Option<String>,
    pub tahun: Option<u64>,
    pub tingkat: Option<String>,
    pub kelas: Option<u64>,
    pub status: Option<String>,
}

pub async fn get_datasiswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<SiswaQuery>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }

    let daftar_tahun: Vec<(u64, String, String, i8)> = sqlx::query_as(
        "SELECT id, nama_tahun, CAST(semester AS CHAR), status_aktif FROM tahun_pelajaran ORDER BY status_aktif DESC, id DESC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let aktif_tp_id = daftar_tahun.iter().find(|t| t.3 == 1).map(|t| t.0).unwrap_or(0);
    let tahun_id = q.tahun.unwrap_or(aktif_tp_id);
    let tingkat = q.tingkat.unwrap_or_default().trim().to_string();
    let kelas_id = q.kelas.unwrap_or(0);
    let status = q.status.unwrap_or_default().trim().to_string();
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let daftar_kelas: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, nama_kelas, tingkat FROM kelas
         WHERE status_aktif = 1 AND (? = 0 OR tahun_pelajaran_id = ?) AND (? = '' OR tingkat = ?)
         ORDER BY FIELD(tingkat,'VII','VIII','IX','X','XI','XII'), nama_kelas ASC",
    ).bind(tahun_id).bind(tahun_id).bind(&tingkat).bind(&tingkat)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar: Vec<(u64, String, String, String, String, String, String, String, String, i8)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, u.nama_pengguna, s.nis, COALESCE(s.nisn,''), COALESCE(s.nomor_peserta,''),
                CAST(s.jenis_kelamin AS CHAR), COALESCE(k.nama_kelas, 'Belum Punya Kelas'), COALESCE(k.tingkat, '-'), s.status_aktif
         FROM siswa s
         INNER JOIN pengguna u ON u.id = s.pengguna_id
         LEFT JOIN kelas k ON k.id = s.kelas_id
         WHERE (? = 'tanpa_kelas' AND s.kelas_id IS NULL
                OR (? != 'tanpa_kelas' AND (? = 0 OR k.tahun_pelajaran_id = ? OR s.kelas_id IS NULL)))
           AND (? = 0 OR s.kelas_id = ?)
           AND (? = '' OR COALESCE(k.tingkat,'') = ?)
           AND (? = '' OR ? = 'tanpa_kelas' OR (? = 'aktif' AND s.status_aktif = 1) OR (? = 'nonaktif' AND s.status_aktif = 0))
           AND (? = '' OR u.nama_lengkap LIKE ? OR s.nis LIKE ? OR COALESCE(s.nisn,'') LIKE ? OR COALESCE(s.nomor_peserta,'') LIKE ?)
         ORDER BY IF(s.kelas_id IS NULL, 1, 0), FIELD(COALESCE(k.tingkat,''),'VII','VIII','IX','X','XI','XII'), COALESCE(k.nama_kelas,'') ASC, u.nama_lengkap ASC
         LIMIT 500",
    )
    .bind(&status).bind(&status).bind(tahun_id).bind(tahun_id)
    .bind(kelas_id).bind(kelas_id)
    .bind(&tingkat).bind(&tingkat)
    .bind(&status).bind(&status).bind(&status).bind(&status)
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/datasiswa.html",
        "Data Siswa",
        "datasiswa",
        Some(&user),
        context! {
            daftar => daftar,
            daftar_tahun => daftar_tahun,
            daftar_kelas => daftar_kelas,
            tahun_id => tahun_id,
            tingkat => tingkat,
            kelas_id => kelas_id,
            status => status,
            cari => cari,
        },
    ).await
}

#[derive(Deserialize)]
pub struct SiswaForm {
    pub nama_lengkap: String,
    pub nama_pengguna: String,
    pub nis: String,
    pub nisn: Option<String>,
    pub nomor_peserta: Option<String>,
    pub jenis_kelamin: String,
    pub kelas_id: u64,
    pub kata_sandi: Option<String>,
}

pub async fn post_tambah_siswa(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<SiswaForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let sandi = f.kata_sandi.as_deref().filter(|s| s.len() >= 6).unwrap_or("SmanbenSiswa2026!");
    let Ok(hash) = hash_password(sandi) else { return redirect_flash("/datasiswa", "err", "Gagal hash sandi."); };
    let res_u = sqlx::query(
        "INSERT INTO pengguna (nama_pengguna, kata_sandi, nama_lengkap, peran, status_aktif) VALUES (?, ?, ?, 'siswa', 1)",
    ).bind(f.nama_pengguna.trim()).bind(&hash).bind(f.nama_lengkap.trim()).execute(&state.db).await;
    match res_u {
        Ok(r) => {
            let uid = r.last_insert_id();
            let jk = if f.jenis_kelamin == "P" { "P" } else { "L" };
            let _ = sqlx::query(
                "INSERT INTO siswa (pengguna_id, kelas_id, nis, nisn, nomor_peserta, jenis_kelamin, status_aktif)
                 VALUES (?, ?, ?, ?, ?, ?, 1)",
            )
            .bind(uid).bind(f.kelas_id).bind(f.nis.trim())
            .bind(f.nisn.as_deref().filter(|s| !s.trim().is_empty()))
            .bind(f.nomor_peserta.as_deref().filter(|s| !s.trim().is_empty()))
            .bind(jk)
            .execute(&state.db).await;
            redirect_flash("/datasiswa", "ok", "Siswa baru berhasil didaftarkan.")
        }
        Err(e) => redirect_flash("/datasiswa", "err", &format!("Gagal mendaftarkan siswa: {e}")),
    }
}

pub async fn get_ekspor_siswa(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<SiswaQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let kelas_id = q.kelas.unwrap_or(0);
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT s.nis, COALESCE(s.nisn,''), COALESCE(s.nomor_peserta,''), u.nama_lengkap, u.nama_pengguna,
                CAST(s.jenis_kelamin AS CHAR), k.nama_kelas
         FROM siswa s
         INNER JOIN pengguna u ON u.id = s.pengguna_id
         INNER JOIN kelas k ON k.id = s.kelas_id
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE s.status_aktif = 1 AND (? = 0 OR s.kelas_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(kelas_id).bind(kelas_id).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(a,b,c,d,e,f,g)| vec![a,b,c,d,e,f,g]).collect();
    xlsx_response("data_siswa_aktif.xlsx", "Data Siswa", &["NIS", "NISN", "Nomor Peserta", "Nama Lengkap", "Username", "L/P", "Kelas"], &data)
}

// ============================================================================
// 6. DATA GURU (/dataguru) — PENUGASAN MAPEL AMPU & EKSPOR EXCEL
// ============================================================================

pub async fn get_dataguru(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<CariQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let daftar: Vec<(u64, String, String, String, String, String, String, i8, String, String)> = sqlx::query_as(
        "SELECT g.id, u.nama_lengkap, u.nama_pengguna, COALESCE(g.nip,''), g.status_kepegawaian,
                COALESCE(GROUP_CONCAT(DISTINCT m.nama_mapel ORDER BY m.nama_mapel SEPARATOR ', '), ''),
                COALESCE(u.email,''), g.status_aktif, g.jabatan,
                COALESCE((SELECT k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.wali_kelas_guru_id=g.id AND k.status_aktif=1 LIMIT 1), '')
         FROM guru g
         INNER JOIN pengguna u ON u.id = g.pengguna_id
         LEFT JOIN guru_mata_pelajaran gm ON gm.guru_id = g.id
         LEFT JOIN mata_pelajaran m ON m.id = gm.mata_pelajaran_id AND m.status_aktif = 1
         WHERE (? = '' OR u.nama_lengkap LIKE ? OR COALESCE(g.nip,'') LIKE ? OR u.nama_pengguna LIKE ? OR g.jabatan LIKE ?)
         GROUP BY g.id, u.nama_lengkap, u.nama_pengguna, g.nip, g.status_kepegawaian, u.email, g.status_aktif, g.jabatan
         ORDER BY g.status_aktif DESC, u.nama_lengkap ASC",
    ).bind(&cari).bind(&pola).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar_mapel: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kode_mapel, nama_mapel FROM mata_pelajaran WHERE status_aktif = 1 ORDER BY nama_mapel ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/dataguru.html",
        "Data Guru & GTK",
        "dataguru",
        Some(&user),
        context! { daftar => daftar, daftar_mapel => daftar_mapel, cari => cari },
    ).await
}

#[derive(Deserialize)]
pub struct GuruForm {
    pub nama_lengkap: String,
    pub nama_pengguna: String,
    pub email: Option<String>,
    pub nip: Option<String>,
    pub jenis_kelamin: String,
    pub status_kepegawaian: Option<String>,
    pub mata_pelajaran_id: Option<u64>,
    pub kata_sandi: Option<String>,
}

pub async fn post_tambah_guru(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<GuruForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let sandi = f.kata_sandi.as_deref().filter(|s| s.len() >= 6).unwrap_or("SmanbenGuru2026!");
    let Ok(hash) = hash_password(sandi) else { return redirect_flash("/dataguru", "err", "Gagal hash sandi."); };
    let res_u = sqlx::query(
        "INSERT INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif) VALUES (?, ?, ?, ?, 'guru', 1)",
    )
    .bind(f.nama_pengguna.trim())
    .bind(f.email.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(&hash)
    .bind(f.nama_lengkap.trim())
    .execute(&state.db).await;
    match res_u {
        Ok(r) => {
            let uid = r.last_insert_id();
            let jk = if f.jenis_kelamin == "P" { "P" } else { "L" };
            if let Ok(rg) = sqlx::query(
                "INSERT INTO guru (pengguna_id, nip, jenis_kelamin, status_kepegawaian, status_aktif) VALUES (?, ?, ?, ?, 1)",
            )
            .bind(uid)
            .bind(f.nip.as_deref().filter(|s| !s.trim().is_empty()))
            .bind(jk)
            .bind(f.status_kepegawaian.as_deref().unwrap_or("ASN").trim())
            .execute(&state.db).await {
                if let Some(mid) = f.mata_pelajaran_id.filter(|v| *v > 0) {
                    let _ = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
                        .bind(rg.last_insert_id()).bind(mid).execute(&state.db).await;
                }
            }
            redirect_flash("/dataguru", "ok", "Data guru baru berhasil disimpan.")
        }
        Err(e) => redirect_flash("/dataguru", "err", &format!("Gagal menambah guru: {e}")),
    }
}

#[derive(Deserialize)]
pub struct TautMapelGuruForm {
    pub mata_pelajaran_id: u64,
}

pub async fn post_taut_mapel_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(guru_id): Path<u64>,
    Form(f): Form<TautMapelGuruForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if f.mata_pelajaran_id > 0 {
        let _ = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
            .bind(guru_id).bind(f.mata_pelajaran_id).execute(&state.db).await;
    }
    redirect_flash("/dataguru", "ok", "Penugasan mata pelajaran guru berhasil ditambahkan.")
}

pub async fn get_ekspor_guru(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT COALESCE(g.nip,''), u.nama_lengkap, u.nama_pengguna, COALESCE(u.email,''), g.status_kepegawaian
         FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.status_aktif = 1 ORDER BY u.nama_lengkap ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(a,b,c,d,e)| vec![a,b,c,d,e]).collect();
    xlsx_response("data_guru.xlsx", "Data Guru", &["NIP", "Nama Lengkap", "Username", "Email", "Kepegawaian"], &data)
}

// ============================================================================
// 7. EKSTRAKURIKULER (/dataekstra) & ALUMNI (/dataalumni)
// ============================================================================

pub async fn get_dataekstra(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let rows: Vec<(u64, String, String, String, String, i64, Option<u64>)> = sqlx::query_as(
        "SELECT e.id, e.kode_ekstra, e.nama_ekstra, COALESCE(u.nama_lengkap, '-'), e.jadwal,
                (SELECT COUNT(*) FROM anggota_ekstrakurikuler a WHERE a.ekstrakurikuler_id = e.id),
                e.pembina_guru_id
         FROM ekstrakurikuler e
         LEFT JOIN guru g ON g.id = e.pembina_guru_id
         LEFT JOIN pengguna u ON u.id = g.pengguna_id
         ORDER BY e.nama_ekstra ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let daftar: Vec<(u64, String, String, String, String, i64, u64)> = rows
        .into_iter()
        .map(|(a, b, c, d, e, f, g)| (a, b, c, d, e, f, g.unwrap_or(0)))
        .collect();
    let daftar_guru: Vec<(u64, String)> = sqlx::query_as(
        "SELECT g.id, u.nama_lengkap FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.status_aktif = 1 ORDER BY u.nama_lengkap ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/dataekstra.html", "Ekstrakurikuler", "dataekstra", Some(&user), context! { daftar => daftar, daftar_guru => daftar_guru }).await
}

#[derive(Deserialize)]
pub struct EkstraForm {
    pub kode_ekstra: String,
    pub nama_ekstra: String,
    pub pembina_guru_id: Option<u64>,
    pub jadwal: Option<String>,
}

pub async fn post_tambah_ekstra(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<EkstraForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query(
        "INSERT INTO ekstrakurikuler (kode_ekstra, nama_ekstra, pembina_guru_id, jadwal, status_aktif) VALUES (?, ?, ?, ?, 1)
         ON DUPLICATE KEY UPDATE nama_ekstra=VALUES(nama_ekstra), pembina_guru_id=VALUES(pembina_guru_id), jadwal=VALUES(jadwal)",
    )
    .bind(f.kode_ekstra.trim().to_uppercase())
    .bind(f.nama_ekstra.trim())
    .bind(f.pembina_guru_id.filter(|v| *v > 0))
    .bind(f.jadwal.as_deref().unwrap_or("").trim())
    .execute(&state.db).await;
    redirect_flash("/dataekstra", "ok", "Ekstrakurikuler berhasil disimpan.")
}

#[derive(Deserialize)]
pub struct AlumniQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub tahun: Option<i32>,
    pub kelas: Option<String>,
}

pub async fn get_dataalumni(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<AlumniQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let status = q.status.unwrap_or_default().trim().to_string();
    let tahun = q.tahun.unwrap_or(0);
    let kelas = q.kelas.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let daftar: Vec<(u64, String, String, String, String, String, i32, String, String)> = sqlx::query_as(
        "SELECT id, nis, nisn, nama_lengkap, kelas_terakhir, jurusan_terakhir, tahun_lulus, status_lanjut, nomor_telepon
         FROM alumni
         WHERE (? = '' OR LOWER(status_lanjut) = LOWER(?))
           AND (? = 0 OR tahun_lulus = ?)
           AND (? = '' OR kelas_terakhir = ?)
           AND (? = '' OR nama_lengkap LIKE ? OR nis LIKE ? OR nisn LIKE ?)
         ORDER BY tahun_lulus DESC, nama_lengkap ASC LIMIT 400",
    )
    .bind(&status).bind(&status)
    .bind(tahun).bind(tahun)
    .bind(&kelas).bind(&kelas)
    .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
    .fetch_all(&state.db).await.unwrap_or_default();

    let daftar_tahun_lulus: Vec<(i32,)> = sqlx::query_as("SELECT DISTINCT tahun_lulus FROM alumni ORDER BY tahun_lulus DESC")
        .fetch_all(&state.db).await.unwrap_or_default();
    let daftar_kelas_akhir: Vec<(String,)> = sqlx::query_as("SELECT DISTINCT kelas_terakhir FROM alumni WHERE kelas_terakhir != '' ORDER BY kelas_terakhir ASC")
        .fetch_all(&state.db).await.unwrap_or_default();
    let kelas_xii: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE k.status_aktif = 1 ORDER BY FIELD(k.tingkat,'XII','XI','X'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/dataalumni.html",
        "Kelulusan & Alumni",
        "dataalumni",
        Some(&user),
        context! {
            daftar => daftar,
            kelas_xii => kelas_xii,
            daftar_tahun_lulus => daftar_tahun_lulus,
            daftar_kelas_akhir => daftar_kelas_akhir,
            cari => cari,
            status => status,
            tahun => tahun,
            kelas => kelas,
        },
    ).await
}

#[derive(Deserialize)]
pub struct AlumniForm {
    pub kelas_id: u64,
    pub tahun_lulus: i32,
}

pub async fn post_luluskan_kelas(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<AlumniForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let res = sqlx::query(
        "INSERT INTO alumni (nis, nisn, nama_lengkap, kelas_terakhir, jurusan_terakhir, tahun_lulus, status_lanjut)
         SELECT s.nis, COALESCE(s.nisn,''), u.nama_lengkap, k.nama_kelas, k.jurusan, ?, 'Lulus'
         FROM siswa s INNER JOIN pengguna u ON u.id = s.pengguna_id INNER JOIN kelas k ON k.id = s.kelas_id
         WHERE s.kelas_id = ? AND s.status_aktif = 1",
    ).bind(f.tahun_lulus).bind(f.kelas_id).execute(&state.db).await;
    if let Ok(r) = res {
        let _ = sqlx::query("UPDATE siswa SET status_aktif = 0 WHERE kelas_id = ?").bind(f.kelas_id).execute(&state.db).await;
        redirect_flash("/dataalumni", "ok", &format!("Berhasil meluluskan {} siswa ke arsip alumni.", r.rows_affected()))
    } else {
        redirect_flash("/dataalumni", "err", "Gagal memproses kelulusan kelas.")
    }
}
