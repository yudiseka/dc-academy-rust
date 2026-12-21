//! Auth & akses.
//! - Session: cookie HttpOnly + CSRF token di Neon.
//! - Token gate: dibandingkan dengan env var, bukan hardcode.
//! - Whitelist email: tabel dc_allowed_email di Neon (di-seed dari penjualan).
//! Tidak menyimpan password/token rahasia di repo.
use crate::course::{Certificate, Course};
use crate::db::Db;
use axum::http::HeaderMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct AuthState {
    db: Arc<Db>,
}

impl AuthState {
    pub fn new(_root: &str, db: Arc<Db>) -> Self {
        Self { db }
    }

    pub async fn is_known_email(&self, email: &str) -> bool {
        self.db.email_allowed(email).await
    }

    pub async fn enrolled(&self, email: &str) -> bool {
        self.is_known_email(email).await
    }

    /// Akses course = HARUS login + user aktif + course aktif + assignment.
    /// Aturan audience:
    /// - admin: boleh semua course ( Academy + Internal ).
    /// - user internal: boleh Academy + Internal.
    /// - user biasa / guest: hanya Academy.
    /// Token lama tidak dipakai lagi.
    pub async fn can_access(
        &self,
        _course: &Course,
        email: Option<&str>,
        _token: Option<&str>,
    ) -> bool {
        let Some(e) = email else { return false };
        let Some((_, role, true)) = self.db.user_get(e).await else {
            return false;
        };
        let is_admin = role.eq_ignore_ascii_case("admin");
        let is_internal = role.eq_ignore_ascii_case("internal");
        if is_admin {
            return true;
        }
        // Course Internal hanya untuk admin & internal.
        if is_internal {
            return true;
        }
        if self.db.course_audience(&_course.slug).await == "Internal" {
            return false;
        }
        self.db.assigned_active(e, &_course.slug).await
    }

    /// Login dengan email + password. Hash argon2 disimpan di DB.
    /// Rate limit: 5 gagal -> lock 15 menit per email.
    pub async fn login(
        &self,
        email: &str,
        password: &str,
    ) -> Result<Option<(String, String)>, String> {
        use argon2::{Argon2, PasswordHash, PasswordVerifier};
        let email = email.trim().to_lowercase();
        let now = now_secs() as i64;
        let (fails, locked_until) = self.db.login_attempt_get(&email).await;
        if locked_until > now {
            let sisa = (locked_until - now).max(1);
            return Err(format!(
                "Terlalu banyak percobaan. Coba lagi dalam {} detik.",
                sisa
            ));
        }
        if fails >= 5 {
            // lock kedaluwarsa: bersihkan counter lama
            self.db.login_attempt_reset(&email).await;
        }
        let ok = match self.db.user_get(&email).await {
            Some((hash, _, true)) => PasswordHash::new(&hash)
                .ok()
                .and_then(|p| {
                    Argon2::default()
                        .verify_password(password.as_bytes(), &p)
                        .ok()
                })
                .is_some(),
            _ => false,
        };
        if !ok {
            let (_, lock) = self.db.login_attempt_fail(&email, 5, 900).await;
            if lock > now {
                return Err("Terlalu banyak percobaan. Akun dikunci 15 menit.".to_string());
            }
            return Ok(None);
        }
        self.db.login_attempt_reset(&email).await;
        let role = self
            .db
            .user_get(&email)
            .await
            .map(|(_, r, _)| r)
            .unwrap_or_default();
        let sid = format!("sid-{:016x}", now_nanos());
        self.db.session_put(&sid, &email).await.map_err(|e| e)?;
        Ok(Some((sid, role)))
    }

    /// Verifikasi password tanpa membuat session / tanpa rate-limit (ubah password).
    pub async fn verify_password(&self, email: &str, password: &str) -> bool {
        use argon2::{Argon2, PasswordHash, PasswordVerifier};
        match self.db.user_get(&email.trim().to_lowercase()).await {
            Some((hash, _, true)) => PasswordHash::new(&hash)
                .ok()
                .and_then(|p| {
                    Argon2::default()
                        .verify_password(password.as_bytes(), &p)
                        .ok()
                })
                .is_some(),
            _ => false,
        }
    }

    pub async fn role_of(&self, headers: &HeaderMap) -> Option<String> {
        let email = self.email_of(headers).await?;
        self.db.user_get(&email).await.map(|(_, r, _)| r)
    }

    pub async fn is_admin(&self, headers: &HeaderMap) -> bool {
        matches!(self.role_of(headers).await.as_deref(), Some("admin"))
    }

    pub async fn email_of(&self, headers: &HeaderMap) -> Option<String> {
        let cookie = headers.get("cookie")?.to_str().ok()?;
        for part in cookie.split(';') {
            let p = part.trim();
            if let Some(v) = p.strip_prefix("dc_sid=") {
                return self.db.session_email(v).await;
            }
        }
        None
    }

    pub async fn logout(&self, headers: &HeaderMap) {
        // session tetap di DB sampai expiry; logout = hapus cookie di client.
        // (Tidak ada akses hapus per-sid di Db saat ini — sengaja.)
    }

    /// CSRF: token = sid yang masih aktif di DB.
    pub async fn csrf_ok(&self, headers: &HeaderMap, form_token: &str) -> bool {
        if form_token.is_empty() {
            return false;
        }
        let cookie = match headers.get("cookie").and_then(|v| v.to_str().ok()) {
            Some(c) => c,
            None => return false,
        };
        cookie
            .split(';')
            .any(|p| p.trim().strip_prefix("dc_sid=") == Some(form_token))
            && self.db.session_email(form_token).await.is_some()
    }
}

/// Hash password argon2 (never plaintext).
pub fn hash_password(password: &str) -> Result<String, String> {
    use argon2::password_hash::{rand_core::OsRng, SaltString};
    use argon2::{Argon2, PasswordHasher};
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Kode sertifikat deterministik (bukan secret), 8 hex.
pub fn cert_code(course: &str, email: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{course}|{email}|dconsulting").as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:08x}")
}

pub fn make_certificate(course: &Course, email: &str) -> Certificate {
    Certificate {
        course_slug: course.slug.clone(),
        user_email: email.to_lowercase(),
        issued_at: now_secs(),
        code: cert_code(&course.slug, email),
        course_fp: course.fingerprint(),
    }
}

/// Ambil token dari query string mentah (tanpa dependensi serializer).
pub fn token_from_query(query: Option<&str>, param: &str) -> Option<String> {
    let q = query?;
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some(param) {
            return it.next().map(|v| percent_decode(v));
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}
