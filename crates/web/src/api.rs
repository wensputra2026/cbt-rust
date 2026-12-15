use cbt_shared::api::ApiResponse;
use gloo_net::http::Request;
use serde::de::DeserializeOwned;
use serde::Serialize;
use web_sys::{FormData, RequestCredentials};

/// Percent-encode aman untuk query parameter URL (`q=...`).
pub fn encode_q(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

pub async fn api_post_multipart<T: DeserializeOwned>(
    url: &str,
    form: &FormData,
    csrf: Option<&str>,
) -> Result<ApiResponse<T>, String> {
    let mut req = Request::post(url).credentials(RequestCredentials::Include);
    if let Some(token) = csrf {
        req = req.header("X-CSRF-Token", token);
    }
    let resp = req
        .body(form)
        .map_err(|e| format!("Gagal menyusun berkas upload: {e}"))?
        .send()
        .await
        .map_err(|e| format!("Gagal mengunggah berkas ke server: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}

pub async fn api_get<T: DeserializeOwned>(url: &str) -> Result<ApiResponse<T>, String> {
    let resp = Request::get(url)
        .credentials(RequestCredentials::Include)
        .send()
        .await
        .map_err(|e| format!("Gagal terhubung ke server: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}

pub async fn api_post<B: Serialize, T: DeserializeOwned>(
    url: &str,
    body: &B,
    csrf: Option<&str>,
) -> Result<ApiResponse<T>, String> {
    let mut req = Request::post(url).credentials(RequestCredentials::Include);
    if let Some(token) = csrf {
        req = req.header("X-CSRF-Token", token);
    }
    let resp = req
        .json(body)
        .map_err(|e| format!("Gagal serialisasi data: {e}"))?
        .send()
        .await
        .map_err(|e| format!("Gagal mengirim permintaan: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}

pub async fn api_post_empty<T: DeserializeOwned>(
    url: &str,
    csrf: Option<&str>,
) -> Result<ApiResponse<T>, String> {
    let mut req = Request::post(url).credentials(RequestCredentials::Include);
    if let Some(token) = csrf {
        req = req.header("X-CSRF-Token", token);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Gagal mengirim permintaan: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}

pub async fn api_put<B: Serialize, T: DeserializeOwned>(
    url: &str,
    body: &B,
    csrf: Option<&str>,
) -> Result<ApiResponse<T>, String> {
    let mut req = Request::put(url).credentials(RequestCredentials::Include);
    if let Some(token) = csrf {
        req = req.header("X-CSRF-Token", token);
    }
    let resp = req
        .json(body)
        .map_err(|e| format!("Gagal serialisasi data: {e}"))?
        .send()
        .await
        .map_err(|e| format!("Gagal memperbarui data: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}

pub async fn api_delete<T: DeserializeOwned>(
    url: &str,
    csrf: Option<&str>,
) -> Result<ApiResponse<T>, String> {
    let mut req = Request::delete(url).credentials(RequestCredentials::Include);
    if let Some(token) = csrf {
        req = req.header("X-CSRF-Token", token);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Gagal menghapus data: {e}"))?;
    resp.json::<ApiResponse<T>>()
        .await
        .map_err(|e| format!("Respons server tidak valid: {e}"))
}
