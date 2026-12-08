use crate::security::{generate_token, hash_password, sha256_hex, verify_password};
use crate::state::{AppState, SessionUser};
use crate::templates::{get_cookie, redirect_flash, redirect_to, render_view};
use axum::extract::{Form, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{Duration, Utc};
use minijinja::context;
use serde::Deserialize;
use std::sync::Arc;

const SESSION_COOKIE: &str = "cbtrust_sesi";
const CSRF_COOKIE: &str = "cbtrust_csrf";

/// Resolusi sesi pengguna dari Moka RAM cache terlebih dahulu (zero DB hit untuk 2.000+ concurrent user!).
pub async fn current_user(state: &AppState, headers: &HeaderMap) -> Option<SessionUser> {
    let raw_token = get_cookie(headers, SESSION_COOKIE)?;
    if raw_token.len() < 16 {
        return None;
    }
    let token_hash = sha256_hex(&raw_token);

    if let Some(u) = state.session_cache.get(&token_hash).await {
        return Some(u);
    }

    // Fallback ke MySQL hanya saat cache miss (mis. setelah restart server)
    let row: Option<(u64, String, Option<String>, String, String, String)> = sqlx::query_as(
        "SELECT u.id, u.nama_pengguna, u.email, u.nama_lengkap, CAST(u.peran AS CHAR), u.foto_url
         FROM sesi_pengguna sp
         INNER JOIN pengguna u ON u.id = sp.pengguna_id
         WHERE sp.token_hash = ? AND sp.kedaluwarsa_pada > NOW() AND u.status_aktif = 1
         LIMIT 1",
    )
    .bind(&token_hash)
    .fetch_optional(&state.db)
    .await
    .ok()?;

    let (id, nama_pengguna, email, nama_lengkap, peran, foto_url) = row?;
    let user = hydrate_session_user(
        state,
        id,
        nama_pengguna,
        email.unwrap_or_default(),
        nama_lengkap,
        peran,
        foto_url,
    )
    .await;

    state
        .session_cache
        .insert(token_hash, user.clone())
        .await;
    Some(user)
}

pub async fn hydrate_session_user(
    state: &AppState,
    id: u64,
    nama_pengguna: String,
    email: String,
    nama_lengkap: String,
    peran: String,
    foto_url: String,
) -> SessionUser {
    let guru_id: Option<u64> = if peran == "guru" {
        sqlx::query_scalar("SELECT id FROM guru WHERE pengguna_id = ? LIMIT 1")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    let is_wali_kelas = if let Some(gid) = guru_id {
        let cnt: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id = k.tahun_pelajaran_id
             WHERE k.wali_kelas_guru_id = ? AND k.status_aktif = 1 AND tp.status_aktif = 1",
        )
        .bind(gid)
        .fetch_one(&state.db)
        .await
        .unwrap_or((0,));
        cnt.0 > 0
    } else {
        false
    };

    let (siswa_id, kelas_id): (Option<u64>, Option<u64>) = if peran == "siswa" {
        sqlx::query_as::<_, (u64, Option<u64>)>("SELECT id, kelas_id FROM siswa WHERE pengguna_id = ? LIMIT 1")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten()
            .map(|(sid, kid)| (Some(sid), kid))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    SessionUser {
        id,
        nama_pengguna,
        email,
        nama_lengkap,
        peran,
        foto_url,
        guru_id,
        siswa_id,
        kelas_id,
        is_wali_kelas,
        csrf_token: generate_token(),
    }
}

pub fn check_csrf(user: Option<&SessionUser>, headers: &HeaderMap, form_csrf: &str) -> bool {
    if form_csrf.is_empty() {
        return false;
    }
    if let Some(u) = user {
        if u.csrf_token == form_csrf {
            return true;
        }
    }
    if let Some(cookie_csrf) = get_cookie(headers, CSRF_COOKIE) {
        if cookie_csrf == form_csrf {
            return true;
        }
    }
    false
}

pub fn extract_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

pub async fn get_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if current_user(&state, &headers).await.is_some() {
        return redirect_to("/dashboard");
    }
    let csrf = get_cookie(&headers, CSRF_COOKIE).unwrap_or_else(generate_token);
    let mut resp = render_view(
        &state,
        &headers,
        "pages/login.html",
        "Masuk ke Sistem",
        "login",
        None,
        context! { csrf_login => csrf },
    )
    .await;
    resp.headers_mut().append(
        header::SET_COOKIE,
        format!("{CSRF_COOKIE}={csrf}; Path=/; HttpOnly; SameSite=Lax; Max-Age=7200")
            .parse()
            .unwrap(),
    );
    resp
}

#[derive(Deserialize)]
pub struct LoginForm {
    pub _csrf: Option<String>,
    pub nama_pengguna: String,
    pub kata_sandi: String,
}

pub async fn post_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    let csrf_val = form._csrf.as_deref().unwrap_or("");
    if !check_csrf(None, &headers, csrf_val) {
        return redirect_flash("/masuk", "err", "Sesi formulir kedaluwarsa. Silakan coba masuk kembali.");
    }

    let ident = form.nama_pengguna.trim();
    let sandi = form.kata_sandi.as_str();
    if ident.is_empty() || sandi.is_empty() {
        return redirect_flash("/masuk", "err", "Nama pengguna dan kata sandi wajib diisi.");
    }

    // Pencarian identitas fleksibel: username, email, NIP, NUPTK, NIS, NISN, nomor peserta
    let row: Option<(u64, String, Option<String>, String, String, String, String, i8)> =
        sqlx::query_as(
            "SELECT u.id, u.nama_pengguna, u.email, u.kata_sandi, u.nama_lengkap,
                    CAST(u.peran AS CHAR), u.foto_url, u.status_aktif
             FROM pengguna u
             LEFT JOIN guru g ON g.pengguna_id = u.id
             LEFT JOIN siswa s ON s.pengguna_id = u.id
             WHERE LOWER(u.nama_pengguna) = LOWER(?)
                OR LOWER(COALESCE(u.email, '')) = LOWER(?)
                OR g.nip = ? OR g.nuptk = ?
                OR s.nis = ? OR s.nisn = ? OR s.nomor_peserta = ?
             LIMIT 1",
        )
        .bind(ident)
        .bind(ident)
        .bind(ident)
        .bind(ident)
        .bind(ident)
        .bind(ident)
        .bind(ident)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten();

    let Some((uid, uname, email, hash, nama_lengkap, peran, foto_url, aktif)) = row else {
        return redirect_flash("/masuk", "err", "Akun tidak ditemukan. Periksa kembali nama pengguna, email, NIP, atau NIS Anda.");
    };

    if aktif == 0 {
        return redirect_flash("/masuk", "err", "Akun Anda sedang dinonaktifkan. Hubungi Administrator.");
    }

    // Verifikasi bcrypt lokal di thread blocking agar tidak memblokir worker Tokio!
    let sandi_owned = sandi.to_string();
    let hash_owned = hash.clone();
    let mut valid = tokio::task::spawn_blocking(move || verify_password(&sandi_owned, &hash_owned))
        .await
        .unwrap_or(false);

    // Fallback SSO GTK real-time untuk guru jika sandi belum tersinkron lokal
    if !valid && peran == "guru" {
        if let Some(true) = verify_sso_gtk_remote(&state, ident, sandi).await {
            valid = true;
            let sandi_sync = sandi.to_string();
            if let Ok(Ok(new_hash)) =
                tokio::task::spawn_blocking(move || hash_password(&sandi_sync)).await
            {
                let _ = sqlx::query("UPDATE pengguna SET kata_sandi = ? WHERE id = ?")
                    .bind(&new_hash)
                    .bind(uid)
                    .execute(&state.db)
                    .await;
            }
        }
    }

    if !valid {
        return redirect_flash("/masuk", "err", "Kata sandi salah. Silakan periksa kembali.");
    }

    let raw_token = generate_token();
    let token_hash = sha256_hex(&raw_token);
    let exp = (Utc::now() + Duration::hours(12)).naive_utc();
    let ip = extract_ip(&headers);
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(240)
        .collect::<String>();

    let _ = sqlx::query(
        "INSERT INTO sesi_pengguna (token_hash, pengguna_id, alamat_ip, agen_pengguna, kedaluwarsa_pada)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&token_hash)
    .bind(uid)
    .bind(&ip)
    .bind(&ua)
    .bind(exp)
    .execute(&state.db)
    .await;

    let _ = sqlx::query("UPDATE pengguna SET terakhir_masuk_pada = NOW() WHERE id = ?")
        .bind(uid)
        .execute(&state.db)
        .await;

    let session_user = hydrate_session_user(
        &state,
        uid,
        uname,
        email.unwrap_or_default(),
        nama_lengkap.clone(),
        peran,
        foto_url,
    )
    .await;
    let csrf_user = session_user.csrf_token.clone();

    state
        .session_cache
        .insert(token_hash, session_user.clone())
        .await;
    state
        .catat_log(
            Some(&session_user),
            "masuk",
            "autentikasi",
            "Berhasil masuk ke sistem CBT Garuda.",
            &ip,
        )
        .await;

    let mut resp = redirect_flash(
        "/dashboard",
        "ok",
        &format!("Selamat datang kembali, {nama_lengkap}!"),
    );
    let secure_flag = if state.config.cookie_secure { "; Secure" } else { "" };
    resp.headers_mut().append(
        header::SET_COOKIE,
        format!("{SESSION_COOKIE}={raw_token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200{secure_flag}")
            .parse()
            .unwrap(),
    );
    resp.headers_mut().append(
        header::SET_COOKIE,
        format!("{CSRF_COOKIE}={csrf_user}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200{secure_flag}")
            .parse()
            .unwrap(),
    );
    resp
}

async fn verify_sso_gtk_remote(state: &AppState, username: &str, password: &str) -> Option<bool> {
    let cfg: Option<(String, String)> = sqlx::query_as(
        "SELECT base_url, api_token FROM konfigurasi_sinkronisasi WHERE id = 1 LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await
    .ok()?;
    let (base_url, api_token) = cfg?;
    if base_url.is_empty() || api_token.is_empty() {
        return None;
    }
    let url = format!("{}/api/v1/sso/gtk/verify", base_url.trim_end_matches('/'));
    let resp = state
        .http_client
        .post(url)
        .bearer_auth(api_token)
        .json(&serde_json::json!({ "username": username, "password": password }))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    let ok = body.get("success").and_then(|v| v.as_bool()).unwrap_or(false)
        && body
            .pointer("/data/valid")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
    Some(ok)
}

pub async fn post_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Some(raw_token) = get_cookie(&headers, SESSION_COOKIE) {
        let token_hash = sha256_hex(&raw_token);
        if let Some(u) = state.session_cache.get(&token_hash).await {
            state
                .catat_log(
                    Some(&u),
                    "keluar",
                    "autentikasi",
                    "Keluar dari sistem.",
                    &extract_ip(&headers),
                )
                .await;
        }
        state.session_cache.invalidate(&token_hash).await;
        let _ = sqlx::query("DELETE FROM sesi_pengguna WHERE token_hash = ?")
            .bind(&token_hash)
            .execute(&state.db)
            .await;
    }
    let mut resp = redirect_flash("/masuk", "ok", "Anda telah berhasil keluar dari sistem.");
    resp.headers_mut().append(
        header::SET_COOKIE,
        format!("{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
            .parse()
            .unwrap(),
    );
    resp
}

pub async fn get_profil(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    let sesi_aktif: Vec<(u64, String, String, String)> = sqlx::query_as(
        "SELECT id, alamat_ip, agen_pengguna, DATE_FORMAT(dibuat_pada, '%d/%m/%Y %H:%i')
         FROM sesi_pengguna WHERE pengguna_id = ? AND kedaluwarsa_pada > NOW() ORDER BY id DESC LIMIT 10",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    render_view(
        &state,
        &headers,
        "pages/profil.html",
        "Profil & Keamanan Akun",
        "profil",
        Some(&user),
        context! { sesi_aktif => sesi_aktif },
    )
    .await
}

#[derive(Deserialize)]
pub struct ProfilForm {
    pub _csrf: Option<String>,
    pub nama_lengkap: String,
    pub email: Option<String>,
    pub sandi_lama: Option<String>,
    pub sandi_baru: Option<String>,
}

pub async fn post_profil(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<ProfilForm>,
) -> Response {
    let Some(mut user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/profil", "err", "Token keamanan tidak valid.");
    }
    let nama = f.nama_lengkap.trim();
    if nama.len() < 2 {
        return redirect_flash("/profil", "err", "Nama lengkap minimal 2 karakter.");
    }
    let email = f.email.as_deref().unwrap_or("").trim();
    let email_opt = if email.is_empty() { None } else { Some(email) };

    let _ = sqlx::query("UPDATE pengguna SET nama_lengkap = ?, email = ? WHERE id = ?")
        .bind(nama)
        .bind(email_opt)
        .bind(user.id)
        .execute(&state.db)
        .await;

    let sandi_baru = f.sandi_baru.as_deref().unwrap_or("").trim();
    if !sandi_baru.is_empty() {
        if sandi_baru.len() < 6 {
            return redirect_flash("/profil", "err", "Kata sandi baru minimal 6 karakter.");
        }
        let old_hash: Option<(String,)> =
            sqlx::query_as("SELECT kata_sandi FROM pengguna WHERE id = ?")
                .bind(user.id)
                .fetch_optional(&state.db)
                .await
                .ok()
                .flatten();
        let sandi_lama = f.sandi_lama.as_deref().unwrap_or("");
        if let Some((oh,)) = old_hash {
            if !verify_password(sandi_lama, &oh) {
                return redirect_flash("/profil", "err", "Kata sandi lama tidak sesuai.");
            }
        }
        if let Ok(nh) = hash_password(sandi_baru) {
            let _ = sqlx::query("UPDATE pengguna SET kata_sandi = ? WHERE id = ?")
                .bind(&nh)
                .bind(user.id)
                .execute(&state.db)
                .await;
        }
    }

    user.nama_lengkap = nama.to_string();
    user.email = email.to_string();
    if let Some(raw) = get_cookie(&headers, SESSION_COOKIE) {
        state.session_cache.insert(sha256_hex(&raw), user).await;
    }
    redirect_flash("/profil", "ok", "Profil dan keamanan akun berhasil diperbarui.")
}

pub async fn post_cabut_sesi(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(sesi_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return redirect_to("/masuk");
    };
    let tok: Option<(String,)> = sqlx::query_as(
        "SELECT token_hash FROM sesi_pengguna WHERE id = ? AND (pengguna_id = ? OR ? = 'administrator')",
    )
    .bind(sesi_id)
    .bind(user.id)
    .bind(&user.peran)
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();
    if let Some((th,)) = tok {
        state.session_cache.invalidate(&th).await;
        let _ = sqlx::query("DELETE FROM sesi_pengguna WHERE id = ?")
            .bind(sesi_id)
            .execute(&state.db)
            .await;
    }
    redirect_flash("/profil", "ok", "Sesi perangkat berhasil dicabut.")
}

pub fn forbidden_response() -> Response {
    (
        StatusCode::FORBIDDEN,
        "403 Akses Ditolak — Peran akun Anda tidak memiliki izin untuk halaman ini.",
    )
        .into_response()
}
