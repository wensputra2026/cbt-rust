use crate::auth::{check_csrf, current_user, extract_ip, forbidden_response};
use crate::security::hash_password;
use crate::state::AppState;
use crate::templates::{redirect_flash, redirect_to, render_view};
use axum::extract::{Form, State};
use axum::http::HeaderMap;
use axum::response::Response;
use minijinja::context;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub async fn get_sinkronisasi(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }

    let cfg: (String, String, String, String, String, String) = sqlx::query_as(
        "SELECT base_url, api_token, sandi_guru_bawaan, sandi_siswa_bawaan,
                COALESCE(status_uji, ''), COALESCE(DATE_FORMAT(terakhir_sinkron_pada, '%d/%m/%Y %H:%i'), 'Belum pernah')
         FROM konfigurasi_sinkronisasi WHERE id = 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or_else(|_| (
        "https://server.smanben.sch.id".into(),
        "".into(),
        "SmanbenGuru2026!".into(),
        "SmanbenSiswa2026!".into(),
        "".into(),
        "Belum pernah".into(),
    ));

    let riwayat: Vec<(u64, String, String, i32, i32, i32, String, String)> = sqlx::query_as(
        "SELECT id, kategori, status, jumlah_diproses, jumlah_baru, jumlah_diperbarui, ringkasan,
                DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i')
         FROM log_sinkronisasi ORDER BY id DESC LIMIT 20",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/sinkronisasi.html",
        "Sinkronisasi Benlutu Data Center",
        "sinkronisasi",
        Some(&user),
        context! { cfg => cfg, riwayat => riwayat },
    )
    .await
}

#[derive(Deserialize)]
pub struct SyncConfigForm {
    pub _csrf: Option<String>,
    pub base_url: String,
    pub api_token: String,
    pub sandi_guru_bawaan: Option<String>,
    pub sandi_siswa_bawaan: Option<String>,
}

pub async fn post_simpan_sync(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<SyncConfigForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/sinkronisasi", "err", "Token CSRF tidak valid.");
    }
    let url = f.base_url.trim().trim_end_matches('/').to_string();
    let tok = f.api_token.trim().to_string();
    let sg = f.sandi_guru_bawaan.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("SmanbenGuru2026!");
    let ss = f.sandi_siswa_bawaan.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("SmanbenSiswa2026!");

    let _ = sqlx::query(
        "INSERT INTO konfigurasi_sinkronisasi (id, base_url, api_token, sandi_guru_bawaan, sandi_siswa_bawaan)
         VALUES (1, ?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE base_url=VALUES(base_url), api_token=VALUES(api_token),
           sandi_guru_bawaan=VALUES(sandi_guru_bawaan), sandi_siswa_bawaan=VALUES(sandi_siswa_bawaan)",
    )
    .bind(&url).bind(&tok).bind(sg).bind(ss)
    .execute(&state.db).await;

    redirect_flash("/sinkronisasi", "ok", "Konfigurasi koneksi Benlutu Data Center berhasil disimpan.")
}

async fn fetch_json(state: &AppState, base_url: &str, token: &str, path: &str) -> Result<Value, String> {
    let url = format!("{}{}", base_url.trim_end_matches('/'), path);
    let resp = state
        .http_client
        .get(&url)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi server: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Server membalas HTTP {}", resp.status().as_u16()));
    }
    resp.json::<Value>()
        .await
        .map_err(|e| format!("Gagal membaca JSON: {e}"))
}

pub async fn post_uji_koneksi(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let cfg: Option<(String, String)> = sqlx::query_as("SELECT base_url, api_token FROM konfigurasi_sinkronisasi WHERE id = 1")
        .fetch_optional(&state.db).await.ok().flatten();
    let Some((base_url, token)) = cfg else {
        return redirect_flash("/sinkronisasi", "err", "Konfigurasi belum disimpan.");
    };
    match fetch_json(&state, &base_url, &token, "/api/v1/school").await {
        Ok(v) => {
            let nama = v.pointer("/data/name").and_then(|x| x.as_str()).unwrap_or("Terhubung");
            let msg = format!("Terhubung ke {nama} (HTTP 200 OK)");
            let _ = sqlx::query("UPDATE konfigurasi_sinkronisasi SET terakhir_uji_pada = NOW(), status_uji = ? WHERE id = 1")
                .bind(&msg).execute(&state.db).await;
            redirect_flash("/sinkronisasi", "ok", &msg)
        }
        Err(e) => {
            let _ = sqlx::query("UPDATE konfigurasi_sinkronisasi SET terakhir_uji_pada = NOW(), status_uji = ? WHERE id = 1")
                .bind(&e).execute(&state.db).await;
            redirect_flash("/sinkronisasi", "err", &format!("Uji koneksi gagal: {e}"))
        }
    }
}

#[derive(Deserialize)]
pub struct TarikForm {
    pub _csrf: Option<String>,
    pub kategori: String,
}

pub async fn post_tarik_data(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<TarikForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/sinkronisasi", "err", "Token CSRF tidak valid.");
    }
    let cfg: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT base_url, api_token, sandi_guru_bawaan, sandi_siswa_bawaan FROM konfigurasi_sinkronisasi WHERE id = 1",
    ).fetch_optional(&state.db).await.ok().flatten();
    let Some((base_url, token, sandi_guru, sandi_siswa)) = cfg else {
        return redirect_flash("/sinkronisasi", "err", "Simpan konfigurasi URL & API Token terlebih dahulu.");
    };
    if token.is_empty() {
        return redirect_flash("/sinkronisasi", "err", "API Bearer Token wajib diisi.");
    }

    let kat = f.kategori.trim().to_lowercase();
    let mut catatan: Vec<String> = Vec::new();
    let mut diproses = 0i32;

    // 1. Profil Sekolah & Logo
    if kat == "semua" || kat == "profil" {
        if let Ok(v) = fetch_json(&state, &base_url, &token, "/api/v1/school").await {
            if let Some(d) = v.get("data") {
                for (jk, dk) in [
                    ("name", "nama_sekolah"),
                    ("npsn", "npsn"),
                    ("address", "alamat_sekolah"),
                    ("regency", "kota"),
                    ("principal_name", "kepala_sekolah"),
                    ("principal_nip", "nip_kepala"),
                ] {
                    if let Some(val) = d.get(jk).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                        let _ = sqlx::query("INSERT INTO pengaturan_sekolah (kunci, nilai) VALUES (?, ?) ON DUPLICATE KEY UPDATE nilai=VALUES(nilai)")
                            .bind(dk).bind(val.trim()).execute(&state.db).await;
                    }
                }
                if let Some(logo) = d.get("logo_url").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                    if let Ok(resp) = state.http_client.get(logo).send().await {
                        if let Ok(bytes) = resp.bytes().await {
                            if !bytes.is_empty() {
                                let _ = tokio::fs::create_dir_all("uploads/branding").await;
                                if tokio::fs::write("uploads/branding/logo_sekolah.png", &bytes).await.is_ok() {
                                    let _ = sqlx::query("INSERT INTO pengaturan_sekolah (kunci, nilai) VALUES ('logo_kiri_url', '/uploads/branding/logo_sekolah.png') ON DUPLICATE KEY UPDATE nilai=VALUES(nilai)")
                                        .execute(&state.db).await;
                                }
                            }
                        }
                    }
                }
                state.invalidate_settings().await;
                diproses += 1;
                catatan.push("Profil sekolah & logo diperbarui".into());
            }
        }
    }

    // Ambil semester_id aktif dari server untuk filter ketat rombel & siswa!
    let mut sem_server_id: u64 = 0;
    let mut tp_aktif_id: u64 = sqlx::query_scalar("SELECT id FROM tahun_pelajaran WHERE status_aktif = 1 LIMIT 1")
        .fetch_optional(&state.db).await.ok().flatten().unwrap_or(0);

    if let Ok(v) = fetch_json(&state, &base_url, &token, "/api/v1/semesters?active_only=1").await {
        if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
            if let Some(sem) = arr.first() {
                sem_server_id = sem.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                let ay = sem.get("academic_year_code").and_then(|x| x.as_str()).unwrap_or("2026/2027").trim();
                let snum = sem.get("semester_number").and_then(|x| x.as_i64()).unwrap_or(1);
                let s_str = if snum == 2 { "genap" } else { "ganjil" };
                let _ = sqlx::query("UPDATE tahun_pelajaran SET status_aktif = 0").execute(&state.db).await;
                let _ = sqlx::query(
                    "INSERT INTO tahun_pelajaran (nama_tahun, semester, status_aktif) VALUES (?, ?, 1)
                     ON DUPLICATE KEY UPDATE status_aktif = 1",
                ).bind(ay).bind(s_str).execute(&state.db).await;
                tp_aktif_id = sqlx::query_scalar("SELECT id FROM tahun_pelajaran WHERE nama_tahun = ? AND semester = ? LIMIT 1")
                    .bind(ay).bind(s_str).fetch_optional(&state.db).await.ok().flatten().unwrap_or(tp_aktif_id);
                let lbl = format!("{ay} {}", if s_str == "genap" { "Genap" } else { "Ganjil" });
                let _ = sqlx::query("UPDATE pengaturan_sekolah SET nilai = ? WHERE kunci = 'tahun_pelajaran_aktif'")
                    .bind(&lbl).execute(&state.db).await;
                state.invalidate_settings().await;
            }
        }
    }

    // 2. Akademik: Mapel & Rombel Reguler Semester Aktif (+ Wali Kelas)
    if kat == "semua" || kat == "akademik" {
        let mut jm = 0;
        if let Ok(v) = fetch_json(&state, &base_url, &token, "/api/v1/subjects?per_page=200").await {
            if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
                for m in arr {
                    let nama = m.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
                    if nama.is_empty() { continue; }
                    let kode_raw = m.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let kode = if kode_raw.is_empty() {
                        format!("MP-{}", m.get("id").and_then(|x| x.as_u64()).unwrap_or(0))
                    } else if kode_raw.to_uppercase().starts_with("MP-") {
                        kode_raw.to_string()
                    } else {
                        format!("MP-{kode_raw}")
                    };
                    let kel = m.get("group").and_then(|x| x.as_str()).unwrap_or("Umum").trim();
                    let _ = sqlx::query(
                        "INSERT INTO mata_pelajaran (kode_mapel, nama_mapel, kelompok, kkm, status_aktif) VALUES (?, ?, ?, 75, 1)
                         ON DUPLICATE KEY UPDATE nama_mapel=VALUES(nama_mapel), kelompok=VALUES(kelompok), status_aktif=1",
                    ).bind(&kode).bind(nama).bind(kel).execute(&state.db).await;
                    jm += 1;
                    diproses += 1;
                }
            }
        }

        let mut jk = 0;
        let jalur_rb = if sem_server_id > 0 {
            format!("/api/v1/rombel?semester_id={sem_server_id}&per_page=100")
        } else {
            "/api/v1/rombel?per_page=100".to_string()
        };
        if let Ok(v) = fetch_json(&state, &base_url, &token, &jalur_rb).await {
            if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
                for (idx, rb) in arr.iter().enumerate() {
                    let rtype = rb.get("rombel_type").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    if !rtype.is_empty() && rtype != "kelas" && rtype != "reguler" {
                        continue;
                    }
                    let nama = rb.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
                    if nama.is_empty() || tp_aktif_id == 0 { continue; }
                    let kode: String = nama.to_uppercase().replace(' ', "-").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(36).collect();
                    let kode = if kode.is_empty() { format!("KLS-{}", idx + 1) } else { kode };
                    let gcode = rb.get("grade_code").and_then(|x| x.as_str()).unwrap_or("");
                    let tingkat = normalisasi_tingkat(gcode, nama);
                    let _ = sqlx::query(
                        "INSERT INTO kelas (tahun_pelajaran_id, kode_kelas, nama_kelas, tingkat, jurusan, kapasitas, status_aktif)
                         VALUES (?, ?, ?, ?, 'Kurikulum Merdeka', 36, 1)
                         ON DUPLICATE KEY UPDATE nama_kelas=VALUES(nama_kelas), tingkat=VALUES(tingkat), status_aktif=1",
                    ).bind(tp_aktif_id).bind(&kode).bind(nama).bind(&tingkat).execute(&state.db).await;
                    jk += 1;
                    diproses += 1;
                }
            }
        }
        catatan.push(format!("Akademik: {jm} mapel, {jk} kelas reguler"));
    }

    // 3. Guru + SSO GTK + Teaching Assignments (guru_mata_pelajaran)
    if kat == "semua" || kat == "guru" {
        let mut peta_mapel: HashMap<String, u64> = HashMap::new();
        let mrows: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, UPPER(kode_mapel), LOWER(nama_mapel) FROM mata_pelajaran WHERE status_aktif = 1")
            .fetch_all(&state.db).await.unwrap_or_default();
        for (mid, kd, nm) in mrows {
            peta_mapel.insert(nm.trim().to_string(), mid);
            peta_mapel.insert(kd.trim().to_string(), mid);
            peta_mapel.insert(kd.trim_start_matches("MP-").to_string(), mid);
        }
        let default_hash = hash_password(&sandi_guru).unwrap_or_default();
        let mut jg = 0;
        let mut jmapel_link = 0;

        if let Ok(v) = fetch_json(&state, &base_url, &token, "/api/v1/teachers?status=aktif&per_page=200").await {
            if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
                for t in arr {
                    let tid = t.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                    let full = t.get("full_name").and_then(|x| x.as_str()).unwrap_or("").trim();
                    if full.is_empty() { continue; }
                    let front = t.get("front_title").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let back = t.get("back_title").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let nama_gelar = format!(
                        "{}{}{}",
                        if front.is_empty() { "".into() } else { format!("{front} ") },
                        full,
                        if back.is_empty() { "".into() } else { format!(", {back}") }
                    );
                    let sso_u = t.get("sso_username").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
                    let nip = t.get("nip").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let nuptk = t.get("nuptk").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let username = if !sso_u.is_empty() {
                        sso_u.clone()
                    } else if !nip.is_empty() {
                        nip.to_string()
                    } else {
                        format!("guru.{tid}")
                    };
                    let email = t.get("school_email").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty())
                        .or_else(|| if sso_u.contains('@') { Some(sso_u.as_str()) } else { None });
                    let sso_hash = t.get("sso_password_hash").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let sandi_final = if sso_hash.starts_with("$2") { sso_hash } else { &default_hash };
                    let jk = if t.get("gender").and_then(|x| x.as_str()).unwrap_or("L").to_uppercase().starts_with('P') { "P" } else { "L" };

                    let _ = sqlx::query(
                        "INSERT INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
                         VALUES (?, ?, ?, ?, 'guru', 1)
                         ON DUPLICATE KEY UPDATE nama_lengkap=VALUES(nama_lengkap), email=COALESCE(VALUES(email), email),
                           kata_sandi=IF(? != '', ?, kata_sandi), status_aktif=1",
                    )
                    .bind(&username).bind(email).bind(sandi_final).bind(&nama_gelar)
                    .bind(if sso_hash.starts_with("$2") { sso_hash } else { "" })
                    .bind(sandi_final)
                    .execute(&state.db).await;

                    if let Some(uid) = sqlx::query_scalar::<_, u64>("SELECT id FROM pengguna WHERE nama_pengguna = ? LIMIT 1")
                        .bind(&username).fetch_optional(&state.db).await.ok().flatten()
                    {
                        let _ = sqlx::query(
                            "INSERT INTO guru (pengguna_id, nip, nuptk, jenis_kelamin, status_kepegawaian, status_aktif)
                             VALUES (?, ?, ?, ?, ?, 1)
                             ON DUPLICATE KEY UPDATE nip=COALESCE(VALUES(nip), nip), nuptk=COALESCE(VALUES(nuptk), nuptk), status_aktif=1",
                        )
                        .bind(uid)
                        .bind(if nip.is_empty() { None } else { Some(nip) })
                        .bind(if nuptk.is_empty() { None } else { Some(nuptk) })
                        .bind(jk)
                        .bind(t.get("employment_status").and_then(|x| x.as_str()).unwrap_or("ASN"))
                        .execute(&state.db).await;

                        if let Some(gid) = sqlx::query_scalar::<_, u64>("SELECT id FROM guru WHERE pengguna_id = ? LIMIT 1")
                            .bind(uid).fetch_optional(&state.db).await.ok().flatten()
                        {
                            // Tarik penugasan mengajar resmi dari /api/v1/teachers/{id}
                            if tid > 0 {
                                if let Ok(det) = fetch_json(&state, &base_url, &token, &format!("/api/v1/teachers/{tid}")).await {
                                    if let Some(tas) = det.pointer("/data/teaching_assignments").and_then(|x| x.as_array()) {
                                        for ta in tas {
                                            let sn = ta.get("subject_name").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
                                            if let Some(&mid) = peta_mapel.get(&sn) {
                                                if let Ok(rt) = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
                                                    .bind(gid).bind(mid).execute(&state.db).await {
                                                    if rt.rows_affected() > 0 { jmapel_link += 1; }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    jg += 1;
                    diproses += 1;
                }
            }
        }
        catatan.push(format!("Guru: {jg} GTK aktif, {jmapel_link} penugasan mapel"));
    }

    // 3b. SSO GTK Resmi dari /api/v1/sso/gtk (https://server.smanben.sch.id/sso-gtk)
    if kat == "semua" || kat == "sso_gtk" || kat == "guru" {
        let mut peta_mapel: HashMap<String, u64> = HashMap::new();
        let mrows: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, UPPER(kode_mapel), LOWER(nama_mapel) FROM mata_pelajaran WHERE status_aktif = 1")
            .fetch_all(&state.db).await.unwrap_or_default();
        for (mid, kd, nm) in mrows {
            peta_mapel.insert(nm.trim().to_string(), mid);
            peta_mapel.insert(kd.trim().to_string(), mid);
        }
        let default_hash = hash_password(&sandi_guru).unwrap_or_default();
        let mut jsso = 0;
        let mut sso_err: Option<String> = None;

        for page in 1..=10 {
            let jalur = format!("/api/v1/sso/gtk?active_only=1&per_page=200&page={page}");
            match fetch_json(&state, &base_url, &token, &jalur).await {
                Ok(v) => {
                    let Some(arr) = v.get("data").and_then(|x| x.as_array()) else { break; };
                    if arr.is_empty() { break; }
                    for row in arr {
                        let uname = row.get("sso_username").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
                        if uname.is_empty() { continue; }
                        let nama = row.get("display_name").and_then(|x| x.as_str())
                            .or_else(|| row.get("full_name").and_then(|x| x.as_str()))
                            .unwrap_or(&uname).trim();
                        let nip = row.get("nip").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let nuptk = row.get("nuptk").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let email = row.get("school_email").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty())
                            .or_else(|| row.get("email").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()))
                            .or_else(|| if uname.contains('@') { Some(uname.as_str()) } else { None });
                        let sso_hash = row.get("sso_password_hash").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let sso_plain = row.get("sso_password").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let computed_hash = if sso_hash.starts_with("$2") {
                            sso_hash.to_string()
                        } else if !sso_plain.is_empty() {
                            hash_password(sso_plain).unwrap_or_else(|_| default_hash.clone())
                        } else {
                            default_hash.clone()
                        };
                        let aktif: i8 = if row.get("sso_is_active").and_then(|x| x.as_bool()).unwrap_or(true) { 1 } else { 0 };
                        let jabatan = row.get("position").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or("Guru Mapel").trim();

                        // Cari apakah guru sudah ada berdasarkan NIP atau username agar tidak dobel
                        let existing_uid: Option<u64> = if !nip.is_empty() {
                            sqlx::query_scalar("SELECT pengguna_id FROM guru WHERE nip = ? LIMIT 1")
                                .bind(nip).fetch_optional(&state.db).await.ok().flatten()
                        } else {
                            None
                        }
                        .or_else(|| None);

                        let uid_opt = match existing_uid {
                            Some(u) => Some(u),
                            None => sqlx::query_scalar::<_, u64>("SELECT id FROM pengguna WHERE nama_pengguna = ? LIMIT 1")
                                .bind(&uname).fetch_optional(&state.db).await.ok().flatten(),
                        };

                        let uid = if let Some(u) = uid_opt {
                            let _ = sqlx::query(
                                "UPDATE pengguna SET nama_pengguna=?, email=COALESCE(?, email), kata_sandi=?, nama_lengkap=?, status_aktif=? WHERE id=?",
                            )
                            .bind(&uname).bind(email).bind(&computed_hash).bind(nama).bind(aktif).bind(u)
                            .execute(&state.db).await;
                            u
                        } else {
                            match sqlx::query(
                                "INSERT INTO pengguna (nama_pengguna, email, kata_sandi, nama_lengkap, peran, status_aktif)
                                 VALUES (?, ?, ?, ?, 'guru', ?)",
                            )
                            .bind(&uname).bind(email).bind(&computed_hash).bind(nama).bind(aktif)
                            .execute(&state.db).await {
                                Ok(r) => r.last_insert_id(),
                                Err(_) => continue,
                            }
                        };

                        let _ = sqlx::query(
                            "INSERT INTO guru (pengguna_id, nip, nuptk, jabatan, status_aktif)
                             VALUES (?, ?, ?, ?, ?)
                             ON DUPLICATE KEY UPDATE nip=COALESCE(VALUES(nip), nip), nuptk=COALESCE(VALUES(nuptk), nuptk),
                               jabatan=VALUES(jabatan), status_aktif=VALUES(status_aktif)",
                        )
                        .bind(uid)
                        .bind(if nip.is_empty() { None } else { Some(nip) })
                        .bind(if nuptk.is_empty() { None } else { Some(nuptk) })
                        .bind(jabatan).bind(aktif)
                        .execute(&state.db).await;

                        if let Some(ps) = row.get("primary_subject").and_then(|x| x.as_str()).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
                            if let Some(&mid) = peta_mapel.get(&ps) {
                                if let Some(gid) = sqlx::query_scalar::<_, u64>("SELECT id FROM guru WHERE pengguna_id = ? LIMIT 1")
                                    .bind(uid).fetch_optional(&state.db).await.ok().flatten() {
                                    let _ = sqlx::query("INSERT IGNORE INTO guru_mata_pelajaran (guru_id, mata_pelajaran_id) VALUES (?, ?)")
                                        .bind(gid).bind(mid).execute(&state.db).await;
                                }
                            }
                        }

                        jsso += 1;
                        diproses += 1;
                    }
                    let last_page = v.pointer("/meta/last_page").and_then(|x| x.as_i64()).unwrap_or(1);
                    if page >= last_page { break; }
                }
                Err(e) => {
                    sso_err = Some(e);
                    break;
                }
            }
        }
        if let Some(err) = sso_err {
            if jsso == 0 {
                catatan.push(format!("SSO GTK gagal ({err}) — pastikan scope 'sso:gtk' aktif pada token API di server.smanben.sch.id"));
            } else {
                catatan.push(format!("SSO GTK: {jsso} akun login GTK disinkronkan"));
            }
        } else {
            catatan.push(format!("SSO GTK: {jsso} akun login GTK disinkronkan dari /api/v1/sso/gtk"));
        }
    }

    // 4. Siswa Aktif pada Semester Aktif
    if kat == "semua" || kat == "siswa" {
        let mut peta_kelas: HashMap<String, u64> = HashMap::new();
        let krows: Vec<(u64, String)> = sqlx::query_as(
            "SELECT k.id, LOWER(k.nama_kelas) FROM kelas k WHERE k.tahun_pelajaran_id = ? AND k.status_aktif = 1",
        ).bind(tp_aktif_id).fetch_all(&state.db).await.unwrap_or_default();
        for (kid, nm) in krows {
            peta_kelas.insert(nm.trim().to_string(), kid);
        }
        let default_hash = hash_password(&sandi_siswa).unwrap_or_default();
        let mut js = 0;

        for page in 1..=25 {
            let jalur = if sem_server_id > 0 {
                format!("/api/v1/students?status=aktif&semester_id={sem_server_id}&per_page=200&page={page}")
            } else {
                format!("/api/v1/students?status=aktif&per_page=200&page={page}")
            };
            let Ok(v) = fetch_json(&state, &base_url, &token, &jalur).await else { break; };
            let Some(arr) = v.get("data").and_then(|x| x.as_array()) else { break; };
            if arr.is_empty() { break; }

            for s in arr {
                let nama = s.get("full_name").and_then(|x| x.as_str()).unwrap_or("").trim();
                let rombel = s.get("active_rombel").and_then(|x| x.as_str()).unwrap_or("").trim();
                if nama.is_empty() || rombel.is_empty() { continue; }
                let Some(&kelas_id) = peta_kelas.get(&rombel.to_lowercase()) else { continue; };
                let nis = s.get("nis").and_then(|x| x.as_str()).unwrap_or("").trim();
                let nisn = s.get("nisn").and_then(|x| x.as_str()).unwrap_or("").trim();
                let sid_srv = s.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                let nis_final = if !nis.is_empty() { nis.to_string() } else if !nisn.is_empty() { nisn.to_string() } else { format!("S{sid_srv}") };
                let username = if !nisn.is_empty() { nisn.to_string() } else { nis_final.clone() };
                let jk = if s.get("gender").and_then(|x| x.as_str()).unwrap_or("L").to_uppercase().starts_with('P') { "P" } else { "L" };

                let _ = sqlx::query(
                    "INSERT INTO pengguna (nama_pengguna, kata_sandi, nama_lengkap, peran, status_aktif)
                     VALUES (?, ?, ?, 'siswa', 1)
                     ON DUPLICATE KEY UPDATE nama_lengkap=VALUES(nama_lengkap), status_aktif=1",
                ).bind(&username).bind(&default_hash).bind(nama).execute(&state.db).await;

                if let Some(uid) = sqlx::query_scalar::<_, u64>("SELECT id FROM pengguna WHERE nama_pengguna = ? LIMIT 1")
                    .bind(&username).fetch_optional(&state.db).await.ok().flatten()
                {
                    let _ = sqlx::query(
                        "INSERT INTO siswa (pengguna_id, kelas_id, nis, nisn, jenis_kelamin, status_aktif)
                         VALUES (?, ?, ?, ?, ?, 1)
                         ON DUPLICATE KEY UPDATE kelas_id=VALUES(kelas_id), nisn=VALUES(nisn), jenis_kelamin=VALUES(jenis_kelamin), status_aktif=1",
                    )
                    .bind(uid).bind(kelas_id).bind(&nis_final)
                    .bind(if nisn.is_empty() { None } else { Some(nisn) })
                    .bind(jk)
                    .execute(&state.db).await;
                    js += 1;
                    diproses += 1;
                }
            }
            let last_page = v.pointer("/meta/last_page").and_then(|x| x.as_i64()).unwrap_or(1);
            if page >= last_page { break; }
        }
        catatan.push(format!("Siswa: {js} siswa aktif semester berjalan"));
    }

    let ringkasan = if catatan.is_empty() {
        "Sinkronisasi selesai.".to_string()
    } else {
        catatan.join(" · ")
    };
    let _ = sqlx::query("UPDATE konfigurasi_sinkronisasi SET terakhir_sinkron_pada = NOW() WHERE id = 1")
        .execute(&state.db).await;
    let _ = sqlx::query(
        "INSERT INTO log_sinkronisasi (kategori, status, jumlah_diproses, jumlah_baru, jumlah_diperbarui, ringkasan, pelaku_id)
         VALUES (?, 'berhasil', ?, 0, ?, ?, ?)",
    ).bind(&kat).bind(diproses).bind(diproses).bind(&ringkasan).bind(user.id).execute(&state.db).await;
    state.catat_log(Some(&user), "sinkronisasi_server", "sinkronisasi", &ringkasan, &extract_ip(&headers)).await;

    redirect_flash("/sinkronisasi", "ok", &format!("Sinkronisasi selesai ({diproses} diproses). {ringkasan}"))
}

pub async fn post_arsipkan_demo(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin() { return forbidden_response(); }
    let _ = sqlx::query("UPDATE kelas SET status_aktif = 0 WHERE kode_kelas IN ('X-IPA-1','X-IPS-1','XI-IPA-1')").execute(&state.db).await;
    let _ = sqlx::query("UPDATE siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id SET s.status_aktif=0, u.status_aktif=0 WHERE u.nama_pengguna IN ('siswa.001','siswa.002','siswa.003')").execute(&state.db).await;
    let _ = sqlx::query("UPDATE guru g INNER JOIN pengguna u ON u.id=g.pengguna_id SET g.status_aktif=0, u.status_aktif=0 WHERE u.nama_pengguna IN ('guru.matematika','guru.fisika')").execute(&state.db).await;
    let _ = sqlx::query("UPDATE mata_pelajaran SET status_aktif = 0 WHERE kode_mapel IN ('MTK','BIN','BING','FIS','BIO','KIM')").execute(&state.db).await;
    redirect_flash("/sinkronisasi", "ok", "Data contoh bawaan berhasil diarsipkan secara aman.")
}

fn normalisasi_tingkat(gcode: &str, nama: &str) -> String {
    let g = format!("{} {}", gcode, nama).to_uppercase();
    if g.contains("XII") || g.contains("12") { "XII".into() }
    else if g.contains("XI") || g.contains("11") { "XI".into() }
    else if g.contains("IX") || g.contains("9") { "IX".into() }
    else if g.contains("VIII") || g.contains("8") { "VIII".into() }
    else if g.contains("VII") || g.contains("7") { "VII".into() }
    else { "X".into() }
}
