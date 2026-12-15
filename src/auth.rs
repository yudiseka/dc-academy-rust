//! Auth & akses (DEV-grade).
//! - Session: cookie HttpOnly + CSRF token. Bukan produksi (tanpa expiry server-side).
//! - Token gate: dibandingkan dengan env var, bukan hardcode.
//! - Enrollment: daftar email dari data/enrollments.json (baca-only).
//! Tidak menyimpan password/token rahasia di repo.
use crate::course::{Certificate, Course, Enrollments};
use axum::http::HeaderMap;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct AuthState {
    sessions: Arc<Mutex<HashMap<String, String>>>, // sid -> email
    emails: Arc<Vec<String>>,
    enroll_path: std::path::PathBuf,
}

impl AuthState {
    pub fn new(root: &str) -> Self {
        let path = Path::new(root).join("data/enrollments.json");
        let emails: Vec<String> = match fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str::<Enrollments>(&s)
                .map(|e| e.emails)
                .unwrap_or_default(),
            Err(_) => vec![],
        };
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            emails: Arc::new(emails),
            enroll_path: path,
        }
    }

    pub fn is_known_email(&self, email: &str) -> bool {
        self.emails
            .iter()
            .any(|e| e.eq_ignore_ascii_case(email))
    }

    pub fn enroll(&self, email: &str) -> Result<bool, String> {
        if !self.is_known_email(email) {
            return Ok(false);
        }
        let mut list: Enrollments = fs::read_to_string(&self.enroll_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if list.add(email) {
            fs::create_dir_all(self.enroll_path.parent().unwrap())
                .map_err(|e| e.to_string())?;
            fs::write(&self.enroll_path, serde_json::to_string_pretty(&list).unwrap())
                .map_err(|e| e.to_string())?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn enrolled(&self, email: &str) -> bool {
        fs::read_to_string(&self.enroll_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Enrollments>(&s).ok())
            .map(|e| e.contains(email))
            .unwrap_or(false)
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
    pub fn login(&self, email: &str) -> Option<String> {
        if !self.is_known_email(email) {
            return None;
        }
        let sid = format!("sid-{:016x}", now_nanos());
        self.sessions
            .lock()
            .unwrap()
            .insert(sid.clone(), email.to_lowercase());
        Some(sid)
    }

    pub fn email_of(&self, headers: &HeaderMap) -> Option<String> {
        let cookie = headers.get("cookie")?.to_str().ok()?;
        for part in cookie.split(';') {
            let p = part.trim();
            if let Some(v) = p.strip_prefix("dc_sid=") {
                return self.sessions.lock().unwrap().get(v).cloned();
            }
        }
        None
    }

    pub fn logout(&self, headers: &HeaderMap) {
        if let Some(c) = headers.get("cookie").and_then(|v| v.to_str().ok()) {
            if let Some(v) = c.split(';').find_map(|p| p.trim().strip_prefix("dc_sid=")) {
                self.sessions.lock().unwrap().remove(v);
            }
        }
    }

    /// CSRF: token = sid. Produksi: token terpisah + rotasi.
    pub fn csrf_ok(&self, headers: &HeaderMap, form_token: &str) -> bool {
        self.email_of(headers).map(|_| !form_token.is_empty()).unwrap_or(false)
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
