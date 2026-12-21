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
    /// "api" = REST API SMTP2GO (pass = API key); "smtp" = SMTP klasik.
    pub mode: String,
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
        let mode = { let m = get("mode"); if m.is_empty() { "smtp".to_string() } else { m } };
        if host.is_empty() || pass.is_empty() { return None; }
        if mode == "api" && from.is_empty() { return None; }
        if mode != "api" && user.is_empty() { return None; }
        Some(Self { host, port, user, pass, from, secure, mode })
    }

    /// Fallback lama dari env (untuk deploy awal sebelum DB terisi).
    pub fn from_env() -> Option<Self> {
        let env = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let mode = env("SMTP_MODE").unwrap_or_else(|| "smtp".to_string());
        let host = if mode == "api" { env("SMTP_HOST").unwrap_or_else(|| "api.smtp2go.com".to_string()) } else { env("SMTP_HOST")? };
        let port = env("SMTP_PORT").and_then(|v| v.parse().ok()).unwrap_or(587);
        let user = env("SMTP_USER").unwrap_or_default();
        let pass = env("SMTP_PASS")?;
        let from = env("SMTP_FROM").unwrap_or_else(|| user.clone());
        let secure = env("SMTP_SECURE").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(port == 465);
        if mode != "api" && user.is_empty() { return None; }
        if mode == "api" && from.is_empty() { return None; }
        Some(Self { host, port, user, pass, from, secure, mode })
    }
}

pub async fn send(config: &SmtpConfig, to: &str, subject: &str, html: &str) -> Result<(), String> {
    if config.mode == "api" {
        return send_rest(config, to, subject, html).await;
    }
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

/// Kirim lewat REST API SMTP2GO (/v3/email/send). API key di config.pass.
async fn send_rest(config: &SmtpConfig, to: &str, subject: &str, html: &str) -> Result<(), String> {
    let url = if config.host.contains("://") {
        format!("{}/v3/email/send", config.host.trim_end_matches('/'))
    } else {
        format!("https://{}/v3/email/send", config.host)
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| format!("gagal bangun klien HTTP: {}", e))?;
    let payload = serde_json::json!({
        "api_key": config.pass,
        "sender": config.from,
        "to": [to],
        "subject": subject,
        "html_body": html,
        "fastaccept": true,
    });
    let resp = client
        .post(&url)
        .header("X-Smtp2go-Api-Key", &config.pass)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("SMTP2GO API gagal: {}", e))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| format!("SMTP2GO API respons bukan JSON (HTTP {}): {}", status, &body[..body.len().min(200)]))?;
    if let Some(err) = v["data"]["error_code"].as_str() {
        return Err(format!("SMTP2GO API: {}", err));
    }
    let failed = v["data"]["failed"].as_i64().unwrap_or(0);
    let succeeded = v["data"]["succeeded"].as_i64().unwrap_or(0);
    let email_id = v["data"]["email_id"].as_str().unwrap_or("");
    if failed > 0 || (succeeded == 0 && email_id.is_empty()) {
        return Err(format!("SMTP2GO gagal mengirim: failed={} succeeded={} {}", failed, succeeded, &body[..body.len().min(200)]));
    }
    Ok(())
}
