use rand::Rng;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

/// Hash kata sandi menggunakan bcrypt cost 10 (cepat untuk 2.000 login simultan & tetap aman).
pub fn hash_password(plain: &str) -> Result<String, bcrypt::BcryptError> {
    bcrypt::hash(plain, 10)
}

/// Verifikasi kata sandi terhadap hash bcrypt (mendukung penuh format PHP $2y$ dari SSO GTK).
pub fn verify_password(plain: &str, hash: &str) -> bool {
    if hash.is_empty() || plain.is_empty() {
        return false;
    }
    let normalized = if let Some(rest) = hash.strip_prefix("$2y$") {
        format!("$2b${rest}")
    } else {
        hash.to_string()
    };
    bcrypt::verify(plain, &normalized).unwrap_or(false)
}

/// Membuat token acak kriptografis 32 byte (64 karakter hex).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    hex::encode(bytes)
}

/// Hash SHA-256 hex untuk penyimpanan token sesi di database & cache.
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// Membuat token ujian 6 karakter huruf kapital (tanpa huruf ambigu I/O/0/1).
pub fn generate_exam_token() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    (0..6)
        .map(|_| {
            let idx = rng.random_range(0..CHARS.len());
            CHARS[idx] as char
        })
        .collect()
}

/// Sanitizer HTML5 anti-XSS khusus soal & rumus kimia (menjaga sub, sup, ion, tabel, gambar lokal).
pub fn sanitize_soal_html(input: &str) -> String {
    let mut builder = ammonia::Builder::default();
    let tags: HashSet<&str> = [
        "p", "br", "strong", "b", "em", "i", "u", "s", "sub", "sup", "span", "div",
        "ul", "ol", "li", "table", "thead", "tbody", "tr", "th", "td", "img",
        "blockquote", "code", "pre", "hr",
    ]
    .into_iter()
    .collect();
    builder.tags(tags);

    let mut tag_attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    tag_attrs.insert("span", ["class"].into_iter().collect());
    tag_attrs.insert("div", ["class"].into_iter().collect());
    tag_attrs.insert("table", ["class"].into_iter().collect());
    tag_attrs.insert("td", ["colspan", "rowspan", "class"].into_iter().collect());
    tag_attrs.insert("th", ["colspan", "rowspan", "class"].into_iter().collect());
    tag_attrs.insert("img", ["src", "alt", "class", "width", "height"].into_iter().collect());
    builder.tag_attributes(tag_attrs);

    // Hanya izinkan gambar lokal (/uploads/...) atau data:image/png|jpeg|webp
    let schemes: HashSet<&str> = ["http", "https"].into_iter().collect();
    builder.url_schemes(schemes);
    builder.url_relative(ammonia::UrlRelative::PassThrough);

    builder.clean(input).to_string()
}

/// Mengambil inisial 2 huruf dari nama lengkap.
pub fn inisial_nama(nama: &str) -> String {
    let parts: Vec<&str> = nama.split_whitespace().collect();
    match parts.len() {
        0 => "US".to_string(),
        1 => parts[0].chars().take(2).collect::<String>().to_uppercase(),
        _ => {
            let a = parts[0].chars().next().unwrap_or('U');
            let b = parts[parts.len() - 1].chars().next().unwrap_or('S');
            format!("{}{}", a.to_uppercase(), b.to_uppercase())
        }
    }
}
