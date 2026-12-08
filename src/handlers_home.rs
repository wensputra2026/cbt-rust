use crate::auth::{check_csrf, current_user, extract_ip, forbidden_response};
use crate::security::hash_password;
use crate::state::AppState;
use crate::templates::{redirect_flash, redirect_to, render_view};
use axum::extract::{Form, Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use minijinja::context;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Serialize)]
struct BarKelas {
    nama: String,
    jumlah: i64,
    tinggi_px: i64,
    warna: String,
}

#[derive(Serialize)]
struct BarTipe {
    label: String,
    jumlah: i64,
    persen: i64,
    warna: String,
}

pub async fn get_root(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if current_user(&state, &headers).await.is_some() {
        redirect_to("/dashboard")
    } else {
        redirect_to("/masuk")
    }
}

pub async fn get_favicon(State(state): State<Arc<AppState>>) -> Response {
    let settings = state.get_settings().await;
    if let Some(logo) = settings.get("logo_kiri_url") {
        let trimmed = logo.trim();
        if !trimmed.is_empty() {
            return redirect_to(trimmed);
        }
    }
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#0f766e"/><text x="50%" y="54%" dominant-baseline="middle" text-anchor="middle" fill="#fff" font-family="sans-serif" font-weight="700" font-size="28">GR</text></svg>"##;
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/svg+xml")],
        svg,
    )
        .into_response()
}

pub async fn get_dashboard(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };

    // Jika siswa, arahkan ke beranda siswa (daftar ujian aktif & pengumuman)
    if user.is_siswa() {
        let ujian_aktif: Vec<(u64, String, String, String, i32, String, String, String)> = sqlx::query_as(
            "SELECT j.id, j.kode_ujian, j.judul_ujian, m.nama_mapel, j.durasi_menit,
                    DATE_FORMAT(j.waktu_mulai, '%d/%m/%Y %H:%i'),
                    DATE_FORMAT(j.waktu_selesai, '%d/%m/%Y %H:%i'),
                    COALESCE(CAST(pu.status_peserta AS CHAR), 'belum_mulai')
             FROM jadwal_ujian j
             INNER JOIN bank_soal b ON b.id = j.bank_soal_id
             INNER JOIN mata_pelajaran m ON m.id = b.mata_pelajaran_id
             INNER JOIN tahun_pelajaran tp ON tp.id = j.tahun_pelajaran_id AND tp.status_aktif = 1
             INNER JOIN peserta_ujian pu ON pu.jadwal_ujian_id = j.id AND pu.siswa_id = ?
             WHERE j.status_ujian IN ('terjadwal','berlangsung')
             ORDER BY j.waktu_mulai ASC",
        )
        .bind(user.siswa_id.unwrap_or(0))
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

        let pengumuman: Vec<(u64, String, String, i8, String)> = sqlx::query_as(
            "SELECT id, judul, isi, penting, DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i')
             FROM pengumuman WHERE target_peran IN ('semua','siswa')
             ORDER BY penting DESC, id DESC LIMIT 5",
        )
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();

        return render_view(
            &state,
            &headers,
            "pages/dashboard_siswa.html",
            "Beranda Siswa",
            "dashboard",
            Some(&user),
            context! { ujian_aktif => ujian_aktif, pengumuman => pengumuman },
        )
        .await;
    }

    // KPI strictly filtered to Active Academic Year!
    let kpi_siswa: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM siswa s
         INNER JOIN kelas k ON k.id = s.kelas_id AND k.status_aktif = 1
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE s.status_aktif = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0,));

    let kpi_guru: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM guru g INNER JOIN pengguna u ON u.id = g.pengguna_id WHERE g.status_aktif = 1 AND u.status_aktif = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0,));

    let kpi_kelas: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1 WHERE k.status_aktif = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0,));

    let kpi_mapel: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM mata_pelajaran WHERE status_aktif = 1")
        .fetch_one(&state.db)
        .await
        .unwrap_or((0,));

    let kpi_bank: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM bank_soal")
        .fetch_one(&state.db)
        .await
        .unwrap_or((0,));

    let kpi_ujian: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM jadwal_ujian j INNER JOIN tahun_pelajaran tp ON tp.id = j.tahun_pelajaran_id AND tp.status_aktif = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0,));

    // Grafik 1: Distribusi Siswa per Kelas (urut alami VII -> XII, nama_kelas ASC)
    let raw_kelas: Vec<(String, i64)> = sqlx::query_as(
        "SELECT k.nama_kelas, COUNT(s.id) AS jml
         FROM kelas k
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         LEFT JOIN siswa s ON s.kelas_id = k.id AND s.status_aktif = 1
         WHERE k.status_aktif = 1
         GROUP BY k.id, k.tingkat, k.nama_kelas
         ORDER BY FIELD(k.tingkat, 'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC
         LIMIT 18",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let maks_k = raw_kelas.iter().map(|x| x.1).max().unwrap_or(1).max(1);
    let palet = ["#0f766e", "#2563eb", "#0891b2", "#4f46e5", "#059669"];
    let bar_kelas: Vec<BarKelas> = raw_kelas
        .into_iter()
        .enumerate()
        .map(|(i, (nama, jumlah))| BarKelas {
            nama,
            jumlah,
            tinggi_px: ((jumlah * 130) / maks_k).max(if jumlah > 0 { 12 } else { 4 }),
            warna: palet[i % palet.len()].to_string(),
        })
        .collect();

    // Grafik 2: Komposisi Jenis Kelamin (Tahun Aktif)
    let (jml_laki, jml_perempuan): (i64, i64) = sqlx::query_as(
        "SELECT
            CAST(COALESCE(SUM(CASE WHEN s.jenis_kelamin = 'L' THEN 1 ELSE 0 END), 0) AS SIGNED),
            CAST(COALESCE(SUM(CASE WHEN s.jenis_kelamin = 'P' THEN 1 ELSE 0 END), 0) AS SIGNED)
         FROM siswa s
         INNER JOIN kelas k ON k.id = s.kelas_id AND k.status_aktif = 1
         INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id AND tp.status_aktif = 1
         WHERE s.status_aktif = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or((0, 0));

    let total_jk = (jml_laki + jml_perempuan).max(1);
    let persen_laki = (jml_laki * 100) / total_jk;
    let persen_perempuan = 100 - persen_laki;

    // Grafik 3: Sebaran Tipe Butir Soal
    let raw_tipe: Vec<(String, i64)> = sqlx::query_as(
        "SELECT CAST(tipe_soal AS CHAR), COUNT(*) FROM soal WHERE status_aktif = 1 GROUP BY tipe_soal ORDER BY COUNT(*) DESC",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let total_soal: i64 = raw_tipe.iter().map(|x| x.1).sum::<i64>().max(1);
    let bar_tipe: Vec<BarTipe> = raw_tipe
        .into_iter()
        .enumerate()
        .map(|(i, (tp, jml))| {
            let label = match tp.as_str() {
                "pg" => "Pilihan Ganda",
                "pg_kompleks" => "PG Kompleks",
                "benar_salah" => "Benar / Salah",
                "menjodohkan" => "Menjodohkan",
                "isian_singkat" => "Isian Singkat",
                "esai" => "Esai / Uraian",
                _ => &tp,
            }
            .to_string();
            BarTipe {
                label,
                jumlah: jml,
                persen: (jml * 100) / total_soal,
                warna: palet[i % palet.len()].to_string(),
            }
        })
        .collect();

    let pengumuman: Vec<(u64, String, String, i8, String)> = sqlx::query_as(
        "SELECT id, judul, isi, penting, DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i')
         FROM pengumuman ORDER BY penting DESC, id DESC LIMIT 4",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let live_count = state.live_presence.len();

    render_view(
        &state,
        &headers,
        "pages/dashboard.html",
        "Dashboard",
        "dashboard",
        Some(&user),
        context! {
            kpi_siswa => kpi_siswa.0,
            kpi_guru => kpi_guru.0,
            kpi_kelas => kpi_kelas.0,
            kpi_mapel => kpi_mapel.0,
            kpi_bank => kpi_bank.0,
            kpi_ujian => kpi_ujian.0,
            live_count => live_count,
            bar_kelas => bar_kelas,
            jml_laki => jml_laki,
            jml_perempuan => jml_perempuan,
            persen_laki => persen_laki,
            persen_perempuan => persen_perempuan,
            bar_tipe => bar_tipe,
            pengumuman => pengumuman,
        },
    )
    .await
}

// ============================================================================
// PENGUMUMAN
// ============================================================================

pub async fn get_pengumuman(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    let rows: Vec<(u64, String, String, String, i8, String)> = sqlx::query_as(
        "SELECT id, judul, isi, CAST(target_peran AS CHAR), penting, DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i')
         FROM pengumuman ORDER BY penting DESC, id DESC LIMIT 50",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/pengumuman.html",
        "Pengumuman Sekolah",
        "pengumuman",
        Some(&user),
        context! { daftar => rows },
    )
    .await
}

#[derive(Deserialize)]
pub struct PengumumanForm {
    pub _csrf: Option<String>,
    pub judul: String,
    pub isi: String,
    pub target_peran: Option<String>,
    pub penting: Option<String>,
}

pub async fn post_pengumuman(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<PengumumanForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin_or_proktor() && !user.is_guru() {
        return forbidden_response();
    }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/pengumuman", "err", "Token CSRF tidak valid.");
    }
    let target = match f.target_peran.as_deref().unwrap_or("semua") {
        "guru" => "guru",
        "siswa" => "siswa",
        _ => "semua",
    };
    let penting: i8 = if f.penting.as_deref() == Some("1") { 1 } else { 0 };
    let _ = sqlx::query(
        "INSERT INTO pengumuman (judul, isi, target_peran, penting, dibuat_oleh) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(f.judul.trim())
    .bind(f.isi.trim())
    .bind(target)
    .bind(penting)
    .bind(user.id)
    .execute(&state.db)
    .await;
    state
        .catat_log(Some(&user), "tambah_pengumuman", "pengumuman", f.judul.trim(), &extract_ip(&headers))
        .await;
    redirect_flash("/pengumuman", "ok", "Pengumuman baru berhasil diterbitkan.")
}

pub async fn post_hapus_pengumuman(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin_or_proktor() {
        return forbidden_response();
    }
    let _ = sqlx::query("DELETE FROM pengumuman WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await;
    redirect_flash("/pengumuman", "ok", "Pengumuman berhasil dihapus.")
}

// ============================================================================
// LOG AKTIVITAS (/datalogs)
// ============================================================================

#[derive(Deserialize)]
pub struct LogQuery {
    pub q: Option<String>,
}

pub async fn get_logs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<LogQuery>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if user.is_siswa() {
        return forbidden_response();
    }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let rows: Vec<(u64, String, String, String, String, String, String, String)> = if user.is_admin_or_proktor() {
        sqlx::query_as(
            "SELECT id, nama_pengguna, peran, aksi, entitas, keterangan, alamat_ip,
                    DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i:%s')
             FROM log_aktivitas
             WHERE (? = '' OR nama_pengguna LIKE ? OR aksi LIKE ? OR keterangan LIKE ?)
             ORDER BY id DESC LIMIT 150",
        )
        .bind(&cari)
        .bind(&pola)
        .bind(&pola)
        .bind(&pola)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
    } else {
        sqlx::query_as(
            "SELECT id, nama_pengguna, peran, aksi, entitas, keterangan, alamat_ip,
                    DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i:%s')
             FROM log_aktivitas
             WHERE pengguna_id = ? AND (? = '' OR aksi LIKE ? OR keterangan LIKE ?)
             ORDER BY id DESC LIMIT 100",
        )
        .bind(user.id)
        .bind(&cari)
        .bind(&pola)
        .bind(&pola)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
    };

    render_view(
        &state,
        &headers,
        "pages/datalogs.html",
        "Log Aktivitas",
        "datalogs",
        Some(&user),
        context! { daftar => rows, cari => cari },
    )
    .await
}

// ============================================================================
// PROFILE SEKOLAH (/sekolah)
// ============================================================================

pub async fn get_sekolah(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let settings = state.get_settings().await;
    let map: HashMap<String, String> = (*settings).clone();
    render_view(
        &state,
        &headers,
        "pages/sekolah.html",
        "Profile Sekolah",
        "sekolah",
        Some(&user),
        context! { cfg => map },
    )
    .await
}

pub async fn post_sekolah(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let mut fields: HashMap<String, String> = HashMap::new();
    let allowed_keys = [
        "nama_sekolah",
        "npsn",
        "jenjang",
        "alamat_sekolah",
        "kota",
        "kepala_sekolah",
        "nip_kepala",
    ];
    let upload_keys = [
        ("logo_kiri_file", "logo_kiri_url", "logo_kiri"),
        ("logo_kanan_file", "logo_kanan_url", "logo_kanan"),
        ("ttd_kepala_file", "ttd_kepala_url", "ttd_kepala"),
        ("latar_login_file", "latar_login_url", "latar_login"),
    ];

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        if let Some((_, db_key, prefix)) = upload_keys.iter().find(|(fk, _, _)| *fk == name) {
            let fname = field.file_name().unwrap_or("").to_string();
            if let Ok(bytes) = field.bytes().await {
                if !bytes.is_empty() && bytes.len() <= 5 * 1024 * 1024 {
                    let ext = if fname.to_lowercase().ends_with(".png") {
                        "png"
                    } else if fname.to_lowercase().ends_with(".webp") {
                        "webp"
                    } else {
                        "jpg"
                    };
                    let rel = format!("branding/{prefix}.{ext}");
                    let full = format!("uploads/{rel}");
                    let _ = tokio::fs::create_dir_all("uploads/branding").await;
                    if tokio::fs::write(&full, &bytes).await.is_ok() {
                        fields.insert((*db_key).to_string(), format!("/uploads/{rel}"));
                    }
                }
            }
        } else if let Ok(val) = field.text().await {
            fields.insert(name, val);
        }
    }

    if !check_csrf(
        Some(&user),
        &headers,
        fields.get("_csrf").map(|s| s.as_str()).unwrap_or(""),
    ) {
        return redirect_flash("/sekolah", "err", "Token CSRF tidak valid.");
    }

    for k in allowed_keys {
        if let Some(v) = fields.get(k) {
            let _ = sqlx::query(
                "INSERT INTO pengaturan_sekolah (kunci, nilai) VALUES (?, ?)
                 ON DUPLICATE KEY UPDATE nilai = VALUES(nilai)",
            )
            .bind(k)
            .bind(v.trim())
            .execute(&state.db)
            .await;
        }
    }
    for (_, db_key, _) in upload_keys {
        if let Some(v) = fields.get(db_key) {
            let _ = sqlx::query(
                "INSERT INTO pengaturan_sekolah (kunci, nilai) VALUES (?, ?)
                 ON DUPLICATE KEY UPDATE nilai = VALUES(nilai)",
            )
            .bind(db_key)
            .bind(v.trim())
            .execute(&state.db)
            .await;
        }
    }
    state.invalidate_settings().await;
    state
        .catat_log(Some(&user), "ubah_sekolah", "pengaturan_sekolah", "Memperbarui profil dan branding sekolah.", &extract_ip(&headers))
        .await;
    redirect_flash("/sekolah", "ok", "Profil dan branding sekolah berhasil disimpan.")
}

// ============================================================================
// USER MANAGEMENT (/useradmin, /userguru, /usersiswa)
// ============================================================================

#[derive(Deserialize)]
pub struct UserQuery {
    pub q: Option<String>,
}

async fn render_user_mgmt(
    state: &AppState,
    headers: &HeaderMap,
    peran_filter: &str,
    judul: &str,
    menu_aktif: &str,
    jalur: &str,
    q: UserQuery,
) -> Response {
    let Some(user) = current_user(state, headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let cari = q.q.unwrap_or_default().trim().to_string();
    let pola = format!("%{cari}%");

    let rows: Vec<(u64, String, String, String, String, i8, String)> = if peran_filter == "admin" {
        sqlx::query_as(
            "SELECT id, nama_pengguna, COALESCE(email, ''), nama_lengkap, CAST(peran AS CHAR), status_aktif,
                    COALESCE(DATE_FORMAT(terakhir_masuk_pada, '%d/%m/%Y %H:%i'), 'Belum pernah')
             FROM pengguna
             WHERE peran IN ('administrator','proktor')
               AND (? = '' OR nama_lengkap LIKE ? OR nama_pengguna LIKE ? OR COALESCE(email,'') LIKE ?)
             ORDER BY peran ASC, nama_lengkap ASC LIMIT 300",
        )
        .bind(&cari).bind(&pola).bind(&pola).bind(&pola)
        .fetch_all(&state.db).await.unwrap_or_default()
    } else {
        sqlx::query_as(
            "SELECT id, nama_pengguna, COALESCE(email, ''), nama_lengkap, CAST(peran AS CHAR), status_aktif,
                    COALESCE(DATE_FORMAT(terakhir_masuk_pada, '%d/%m/%Y %H:%i'), 'Belum pernah')
             FROM pengguna
             WHERE peran = ?
               AND (? = '' OR nama_lengkap LIKE ? OR nama_pengguna LIKE ? OR COALESCE(email,'') LIKE ?)
             ORDER BY status_aktif DESC, nama_lengkap ASC LIMIT 500",
        )
        .bind(peran_filter).bind(&cari).bind(&pola).bind(&pola).bind(&pola)
        .fetch_all(&state.db).await.unwrap_or_default()
    };

    render_view(
        state,
        headers,
        "pages/user_management.html",
        judul,
        menu_aktif,
        Some(&user),
        context! {
            daftar => rows,
            cari => cari,
            jalur => jalur,
            peran_filter => peran_filter,
        },
    )
    .await
}

pub async fn get_user_admin(State(s): State<Arc<AppState>>, h: HeaderMap, Query(q): Query<UserQuery>) -> Response {
    render_user_mgmt(&s, &h, "admin", "User Management — Administrator & Proktor", "useradmin", "/useradmin", q).await
}
pub async fn get_user_guru(State(s): State<Arc<AppState>>, h: HeaderMap, Query(q): Query<UserQuery>) -> Response {
    render_user_mgmt(&s, &h, "guru", "User Management — Akun Guru", "userguru", "/userguru", q).await
}
pub async fn get_user_siswa(State(s): State<Arc<AppState>>, h: HeaderMap, Query(q): Query<UserQuery>) -> Response {
    render_user_mgmt(&s, &h, "siswa", "User Management — Akun Siswa", "usersiswa", "/usersiswa", q).await
}

#[derive(Deserialize)]
pub struct TambahAdminForm {
    pub _csrf: Option<String>,
    pub nama_lengkap: String,
    pub nama_pengguna: String,
    pub email: Option<String>,
    pub peran: String,
    pub kata_sandi: String,
}

pub async fn post_tambah_admin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<TambahAdminForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/useradmin", "err", "Token CSRF tidak valid.");
    }
    let peran = if f.peran == "proktor" { "proktor" } else { "administrator" };
    if f.kata_sandi.len() < 6 {
        return redirect_flash("/useradmin", "err", "Kata sandi minimal 6 karakter.");
    }
    let Ok(hash) = hash_password(&f.kata_sandi) else {
        return redirect_flash("/useradmin", "err", "Gagal mengenkripsi kata sandi.");
    };
    let email = f.email.as_deref().unwrap_or("").trim();
    let email_opt = if email.is_empty() { None } else { Some(email) };
    match sqlx::query(
        "INSERT INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
         VALUES (?, ?, ?, ?, ?, 1)",
    )
    .bind(f.nama_pengguna.trim())
    .bind(email_opt)
    .bind(&hash)
    .bind(f.nama_lengkap.trim())
    .bind(peran)
    .execute(&state.db)
    .await
    {
        Ok(_) => redirect_flash("/useradmin", "ok", "Akun pengelola baru berhasil ditambahkan."),
        Err(e) => redirect_flash("/useradmin", "err", &format!("Gagal menambah akun: {e}")),
    }
}

#[derive(Deserialize)]
pub struct AksiUserForm {
    pub _csrf: Option<String>,
    pub kembali: Option<String>,
    pub sandi_baru: Option<String>,
    pub status_aktif: Option<String>,
}

pub async fn post_reset_sandi_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<AksiUserForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let back = f.kembali.as_deref().unwrap_or("/useradmin");
    let sandi = f.sandi_baru.as_deref().unwrap_or("Garuda2026!").trim();
    if sandi.len() < 6 {
        return redirect_flash(back, "err", "Kata sandi baru minimal 6 karakter.");
    }
    if let Ok(h) = hash_password(sandi) {
        let _ = sqlx::query("UPDATE pengguna SET kata_sandi = ? WHERE id = ?")
            .bind(&h)
            .bind(id)
            .execute(&state.db)
            .await;
    }
    redirect_flash(back, "ok", &format!("Kata sandi berhasil direset menjadi: {sandi}"))
}

pub async fn post_status_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u64>,
    Form(f): Form<AksiUserForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let back = f.kembali.as_deref().unwrap_or("/useradmin");
    if id == user.id {
        return redirect_flash(back, "err", "Anda tidak dapat menonaktifkan akun sendiri.");
    }
    let st: i8 = if f.status_aktif.as_deref() == Some("1") { 1 } else { 0 };
    let _ = sqlx::query("UPDATE pengguna SET status_aktif = ? WHERE id = ?")
        .bind(st)
        .bind(id)
        .execute(&state.db)
        .await;
    if st == 0 {
        let _ = sqlx::query("DELETE FROM sesi_pengguna WHERE pengguna_id = ?")
            .bind(id)
            .execute(&state.db)
            .await;
    }
    redirect_flash(back, "ok", "Status akun pengguna berhasil diperbarui.")
}

// ============================================================================
// DATABASE MANAGER (/dbmanager, /dbclear, /dbconvert)
// ============================================================================

pub async fn get_db_manager(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let tabel: Vec<(String, i64)> = sqlx::query_as(
        "SELECT table_name, CAST(COALESCE(table_rows, 0) AS SIGNED)
         FROM information_schema.tables
         WHERE table_schema = DATABASE()
         ORDER BY table_name ASC",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/db_manager.html",
        "Database & Pemeliharaan",
        "dbmanager",
        Some(&user),
        context! { tabel => tabel },
    )
    .await
}

pub async fn get_db_backup_sql(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    let mut out = String::from("-- Backup Ringkas CBT Garuda (Pengaturan & Master)\n");
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT kunci, nilai FROM pengaturan_sekolah")
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();
    for (k, v) in rows {
        out.push_str(&format!(
            "INSERT INTO pengaturan_sekolah (kunci, nilai) VALUES ('{}', '{}') ON DUPLICATE KEY UPDATE nilai=VALUES(nilai);\n",
            k.replace('\'', "''"),
            v.replace('\'', "''")
        ));
    }
    let nama = format!(
        "backup_cbt_{}.sql",
        chrono::Local::now().format("%Y%m%d_%H%M")
    );
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/sql; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{nama}\""),
            ),
        ],
        out,
    )
        .into_response()
}

pub async fn post_bersihkan_cache(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !user.is_admin() {
        return forbidden_response();
    }
    state.settings_cache.invalidate_all();
    state.bank_soal_cache.invalidate_all();
    let _ = sqlx::query("DELETE FROM sesi_pengguna WHERE kedaluwarsa_pada <= NOW()")
        .execute(&state.db)
        .await;
    redirect_flash("/dbmanager", "ok", "Cache RAM (Moka) & sesi kedaluwarsa berhasil dibersihkan.")
}

pub async fn get_db_clear(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let jml_log: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM log_aktivitas").fetch_one(&state.db).await.unwrap_or((0,));
    let jml_pel: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM log_pelanggaran").fetch_one(&state.db).await.unwrap_or((0,));
    let jml_sesi: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sesi_pengguna WHERE kedaluwarsa_pada <= NOW()").fetch_one(&state.db).await.unwrap_or((0,));
    render_view(
        &state,
        &headers,
        "pages/db_tools.html",
        "Database — Data Manager",
        "dbclear",
        Some(&user),
        context! { mode => "clear", jml_log => jml_log.0, jml_pel => jml_pel.0, jml_sesi => jml_sesi.0 },
    ).await
}

#[derive(Deserialize)]
pub struct ClearForm { pub target: String }

pub async fn post_db_clear(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<ClearForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    match f.target.as_str() {
        "sesi" => {
            let _ = sqlx::query("DELETE FROM sesi_pengguna WHERE kedaluwarsa_pada <= NOW()").execute(&state.db).await;
            redirect_flash("/dbclear", "ok", "Sesi kedaluwarsa berhasil dibersihkan.")
        }
        "log" => {
            let _ = sqlx::query("DELETE FROM log_aktivitas WHERE dibuat_pada < NOW() - INTERVAL 30 DAY").execute(&state.db).await;
            redirect_flash("/dbclear", "ok", "Log aktivitas lebih dari 30 hari berhasil dibersihkan.")
        }
        "pelanggaran" => {
            let _ = sqlx::query("DELETE FROM log_pelanggaran WHERE dibuat_pada < NOW() - INTERVAL 30 DAY").execute(&state.db).await;
            redirect_flash("/dbclear", "ok", "Log pelanggaran lama berhasil dibersihkan.")
        }
        _ => redirect_flash("/dbclear", "err", "Target pembersihan tidak dikenali."),
    }
}

pub async fn get_db_convert(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let jml_base64: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM soal WHERE pertanyaan LIKE '%data:image/%' OR opsi_json LIKE '%data:image/%'")
        .fetch_one(&state.db).await.unwrap_or((0,));
    let jml_soal: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM soal").fetch_one(&state.db).await.unwrap_or((0,));
    render_view(
        &state,
        &headers,
        "pages/db_tools.html",
        "Database — Image Converter",
        "dbconvert",
        Some(&user),
        context! { mode => "convert", jml_base64 => jml_base64.0, jml_soal => jml_soal.0 },
    ).await
}
