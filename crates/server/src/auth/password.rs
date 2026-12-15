//! Verifikasi & hashing Bcrypt yang 100% kompatibel dengan hash `$2y$` dari PHP `password_hash()`.

pub fn verify_password(plain: &str, hash: &str) -> bool {
    let trimmed = hash.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Crate `bcrypt` mendukung $2y$, $2b$, $2a$ secara native
    bcrypt::verify(plain, trimmed).unwrap_or(false)
}

pub fn hash_password(plain: &str) -> Result<String, bcrypt::BcryptError> {
    bcrypt::hash(plain, 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_php_2y_hash() {
        let h = hash_password("Rahasia123!").unwrap();
        let php_style = h.replacen("$2b$", "$2y$", 1);
        assert!(verify_password("Rahasia123!", &php_style));
        assert!(!verify_password("Salah123!", &php_style));
    }
}
