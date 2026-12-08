use crate::security::{inisial_nama, sanitize_soal_html};
use crate::state::{AppState, SessionUser};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use minijinja::{context, Environment, Value};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "templates/"]
pub struct TemplateAssets;

#[derive(RustEmbed)]
#[folder = "static/"]
pub struct StaticAssets;

pub fn build_templates() -> Environment<'static> {
    let mut env = Environment::new();

    // Daftarkan semua berkas template yang tertanam dalam biner Rust
    for file in TemplateAssets::iter() {
        let name = file.as_ref().replace('\\', "/");
        if let Some(content) = TemplateAssets::get(file.as_ref()) {
            if let Ok(text) = std::str::from_utf8(content.data.as_ref()) {
                env.add_template_owned(name, text.to_string())
                    .expect("template HTML valid");
            }
        }
    }

    // Filter khusus Bahasa Indonesia
    env.add_filter("label_semester", |v: String| -> String {
        match v.to_lowercase().as_str() {
            "ganjil" | "1" => "Ganjil".to_string(),
            "genap" | "2" => "Genap".to_string(),
            _ => v,
        }
    });
    env.add_filter("label_peran", |v: String| -> String {
        match v.as_str() {
            "administrator" => "Administrator".to_string(),
            "proktor" => "Proktor".to_string(),
            "guru" => "Guru".to_string(),
            "siswa" => "Siswa".to_string(),
            _ => v,
        }
    });
    env.add_filter("inisial", |v: String| -> String { inisial_nama(&v) });
    env.add_filter("safe_soal", |v: String| -> Value {
        Value::from_safe_string(sanitize_soal_html(&v))
    });
    env.add_filter("tojson", |v: Value| -> Value {
        let s = serde_json::to_string(&v).unwrap_or_else(|_| "null".into());
        Value::from_safe_string(s)
    });
    env.add_filter("truncate", |v: String, max_len: usize| -> String {
        if v.chars().count() <= max_len {
            v
        } else {
            format!("{}…", v.chars().take(max_len).collect::<String>())
        }
    });

    env
}

pub fn get_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let p = part.trim();
        if let Some((k, v)) = p.split_once('=') {
            if k.trim() == name {
                return Some(urlencoding::decode(v.trim()).unwrap_or_default().into_owned());
            }
        }
    }
    None
}

pub fn extract_flash(headers: &HeaderMap) -> (Option<String>, Option<String>, Option<String>) {
    if let Some(raw) = get_cookie(headers, "cbtrust_flash") {
        if let Some((kind, msg)) = raw.split_once('|') {
            return match kind {
                "ok" => (Some(msg.to_string()), None, None),
                "err" => (None, Some(msg.to_string()), None),
                _ => (None, None, Some(msg.to_string())),
            };
        }
    }
    (None, None, None)
}

pub fn flash_cookie(kind: &str, msg: &str) -> String {
    let raw = format!("{kind}|{msg}");
    let encoded = urlencoding::encode(&raw);
    format!("cbtrust_flash={encoded}; Path=/; HttpOnly; SameSite=Lax; Max-Age=60")
}

pub fn clear_flash_cookie() -> &'static str {
    "cbtrust_flash=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"
}

pub async fn render_view(
    state: &AppState,
    headers: &HeaderMap,
    template_name: &str,
    judul: &str,
    menu_aktif: &str,
    user: Option<&SessionUser>,
    extra: Value,
) -> Response {
    let settings = state.get_settings().await;
    let (flash_ok, flash_err, flash_info) = extract_flash(headers);
    let has_flash = flash_ok.is_some() || flash_err.is_some() || flash_info.is_some();

    let nama_sekolah = settings
        .get("nama_sekolah")
        .cloned()
        .unwrap_or_else(|| "SMAN BENLUTU".into());
    let tahun_aktif = settings
        .get("tahun_pelajaran_aktif")
        .cloned()
        .unwrap_or_else(|| "2026/2027 Ganjil".into());
    let logo_kiri = settings.get("logo_kiri_url").cloned().unwrap_or_default();
    let logo_kanan = settings.get("logo_kanan_url").cloned().unwrap_or_default();
    let latar_login = settings.get("latar_login_url").cloned().unwrap_or_default();
    let csrf_token = user
        .map(|u| u.csrf_token.clone())
        .or_else(|| get_cookie(headers, "cbtrust_csrf"))
        .unwrap_or_default();

    let ctx = context! {
        judul => judul,
        menu_aktif => menu_aktif,
        user => user,
        csrf_token => csrf_token,
        nama_sekolah => nama_sekolah,
        tahun_aktif => tahun_aktif,
        logo_kiri => logo_kiri,
        logo_kanan => logo_kanan,
        latar_login => latar_login,
        flash_ok => flash_ok,
        flash_err => flash_err,
        flash_info => flash_info,
        data => extra,
    };

    match state.templates.get_template(template_name) {
        Ok(tmpl) => match tmpl.render(ctx) {
            Ok(html) => {
                let mut resp = Html(html).into_response();
                if has_flash {
                    resp.headers_mut()
                        .append(header::SET_COOKIE, clear_flash_cookie().parse().unwrap());
                }
                resp
            }
            Err(e) => {
                tracing::error!("galat render template {template_name}: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, format!("Galat template: {e}")).into_response()
            }
        },
        Err(e) => {
            tracing::error!("template {template_name} tidak ditemukan: {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Template tidak ditemukan: {template_name}")).into_response()
        }
    }
}

pub fn redirect_flash(url: &str, kind: &str, msg: &str) -> Response {
    let mut resp = (StatusCode::SEE_OTHER, [(header::LOCATION, url.to_string())]).into_response();
    resp.headers_mut().append(
        header::SET_COOKIE,
        flash_cookie(kind, msg).parse().unwrap(),
    );
    resp
}

pub fn redirect_to(url: &str) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, url.to_string())]).into_response()
}

pub async fn serve_static(axum::extract::Path(path): axum::extract::Path<String>) -> Response {
    let clean = path.trim_start_matches('/');
    match StaticAssets::get(clean) {
        Some(file) => {
            let mime = mime_guess::from_path(clean).first_or_octet_stream();
            let cache_val = if clean.ends_with(".css") || clean.ends_with(".js") {
                "no-cache, must-revalidate"
            } else {
                "public, max-age=86400"
            };
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, mime.as_ref().to_string()),
                    (header::CACHE_CONTROL, cache_val.to_string()),
                ],
                file.data,
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
