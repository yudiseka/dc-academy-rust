//! Auth & akses (DEV-grade).
//! - Session: cookie HttpOnly + CSRF token. Bukan produksi (tanpa expiry server-side).
//! - Token gate: dibandingkan dengan env var, bukan hardcode.
//! - Enrollment: daftar email dari data/enrollments.json (baca-only).
//! Tidak menyimpan password/token rahasia di repo.
use crate::course::{Certificate, Course, Enrollments};
use crate::db::Db;
use axum::http::HeaderMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct AuthState {
    db: Arc<Db>,
    emails: Arc<Vec<String>>,
}

impl AuthState {
    pub fn new(root: &str, db: Arc<Db>) -> Self {
        let path = Path::new(root).join("data/enrollments.json");
        let emails: Vec<String> = match fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str::<Enrollments>(&s)
                .map(|e| e.emails)
                .unwrap_or_default(),
            Err(_) => vec![],
        };
        Self {
            db,
            emails: Arc::new(emails),
        }
    }

    pub fn is_known_email(&self, email: &str) -> bool {
        self.emails
            .iter()
            .any(|e| e.eq_ignore_ascii_case(email))
    }

    pub fn enrolled(&self, email: &str) -> bool {
        self.is_known_email(email)
    }

    /// Cek akses. Guest boleh lolos hanya jika course tidak punya gate.
    pub fn can_access(&self, course: &Course, email: Option<&str>, token: Option<&str>) -> bool {
        let Some(g) = course.gate.as_ref() else {
            return true;
        };
        match g.kind.as_str() {
            "token" => match course.token() {
                Some(expected) => token.map(|t| t == expected).unwrap_or(false),
                None => false, // token belum diset di env -> tutup, jangan open by default
            },
            "enrolled" => email.map(|e| self.enrolled(e)).unwrap_or(false),
            _ => false,
        }
    }

    /// Login sederhana: email harus terdaftar, sandi tidak disimpan di sini.
    /// Produksi: verifikasi hash (argon2) + rate limit.
    pub async fn login(&self, email: &str) -> Option<String> {
        if !self.is_known_email(email) {
            return None;
        }
        let sid = format!("sid-{:016x}", now_nanos());
        self.db.session_put(&sid, &email.to_lowercase()).await.ok()?;
        Some(sid)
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
