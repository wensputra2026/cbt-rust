use crate::error::{AppError, AppResult};
use axum::extract::Multipart;
use std::path::Path;
use uuid::Uuid;

pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024; // 4 MB

/// Validasi magic bytes gambar (PNG, JPEG, WEBP, GIF) — anti spoof ekstensi & anti PHP/SVG upload.
pub fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8
        && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
    {
        return Some("png");
    }
    if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return Some("jpg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return Some("gif");
    }
    None
}

/// Baca upload multipart gambar (field `file` / `foto` / `image`, dan opsional field teks `slot`).
pub async fn extract_image_upload(
    mut multipart: Multipart,
) -> AppResult<(Vec<u8>, &'static str, Option<String>)> {
    let mut img_bytes: Option<Vec<u8>> = None;
    let mut slot: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart tidak valid: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "slot" || name == "target" {
            let txt = field
                .text()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca slot: {e}")))?;
            slot = Some(txt.trim().to_string());
        } else if name == "file" || name == "foto" || name == "image" || field.file_name().is_some()
        {
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca file gambar: {e}")))?;
            if data.len() > MAX_IMAGE_BYTES {
                return Err(AppError::BadRequest(
                    "Ukuran gambar maksimal 4 MB.".into(),
                ));
            }
            img_bytes = Some(data.to_vec());
        }
    }

    let bytes = img_bytes.ok_or_else(|| {
        AppError::BadRequest("Berkas gambar belum dipilih (field `file`).".into())
    })?;
    if bytes.is_empty() {
        return Err(AppError::BadRequest("Berkas gambar kosong.".into()));
    }
    let ext = detect_image_ext(&bytes).ok_or_else(|| {
        AppError::BadRequest(
            "Format berkas tidak valid. Hanya gambar PNG, JPG/JPEG, WEBP, atau GIF yang diperbolehkan."
                .into(),
        )
    })?;
    Ok((bytes, ext, slot))
}

/// Simpan gambar ke `rust_uploads_dir/<subdir>/<prefix>_<uuid>.<ext>` dan kembalikan path DB `uploads/<subdir>/...`.
pub async fn save_uploaded_image(
    uploads_root: &Path,
    subdir: &str,
    prefix: &str,
    ext: &str,
    bytes: &[u8],
) -> AppResult<String> {
    let target_dir = uploads_root.join(subdir);
    tokio::fs::create_dir_all(&target_dir)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal membuat folder upload: {e}")))?;

    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let filename = format!("{}_{}.{}", safe_prefix, Uuid::new_v4().simple(), ext);
    let full_path = target_dir.join(&filename);
    tokio::fs::write(&full_path, bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menulis file gambar: {e}")))?;

    Ok(format!("uploads/{subdir}/{filename}"))
}
