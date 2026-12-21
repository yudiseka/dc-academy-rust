//! SMTP mailer untuk Campaign. Kredensial dibaca dari env; tidak pernah dicetak.
//! Mendukung smtp2go (host smtp2go.com, port 2525 STARTTLS atau 465 TLS).
use lettre::message::{header::ContentType, Message};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub from: String,
    pub secure: bool,
}

impl SmtpConfig {
    /// Konfigurasi dari DB (diisi lewat halaman /admin/smtp).
    pub fn from_db(v: &serde_json::Value) -> Option<Self> {
        let get = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let host = get("host");
        let port = v["port"].as_i64().unwrap_or(587) as u16;
        let user = get("user");
        let pass = get("pass");
        let from = { let f = get("from"); if f.is_empty() { user.clone() } else { f } };
        let secure = v["secure"].as_i64().unwrap_or(0) == 1;
        if host.is_empty() || user.is_empty() || pass.is_empty() { return None; }
        Some(Self { host, port, user, pass, from, secure })
    }

    /// Fallback lama dari env (untuk deploy awal sebelum DB terisi).
    pub fn from_env() -> Option<Self> {
        let env = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let host = env("SMTP_HOST")?;
        let port = env("SMTP_PORT").and_then(|v| v.parse().ok()).unwrap_or(587);
        let user = env("SMTP_USER")?;
        let pass = env("SMTP_PASS")?;
        let from = env("SMTP_FROM").unwrap_or_else(|| user.clone());
        let secure = env("SMTP_SECURE").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(port == 465);
        Some(Self { host, port, user, pass, from, secure })
    }
}

pub async fn send(config: &SmtpConfig, to: &str, subject: &str, html: &str) -> Result<(), String> {
    let email = Message::builder()
        .from(config.from.parse().map_err(|_| "alamat SMTP_FROM tidak valid".to_string())?)
        .to(to.parse().map_err(|_| "alamat tujuan tidak valid".to_string())?)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(html.to_string())
        .map_err(|e| format!("gagal susun email: {}", e))?;
    let builder = if config.secure {
        AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)
            .map_err(|e| format!("TLS relay gagal: {}", e))?
            .port(config.port)
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
            .map_err(|e| format!("STARTTLS relay gagal: {}", e))?
            .port(config.port)
    };
    let mailer = builder.credentials(Credentials::new(config.user.clone(), config.pass.clone())).build();
    mailer.send(email).await.map(|_| ()).map_err(|e| format!("SMTP gagal: {}", e))
}
