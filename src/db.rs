//! Postgres store (Neon) — session, progress, sertifikat.
//! Tidak menyimpan token gate / password. Koneksi dari env DATABASE_URL.
use postgres_rustls::MakeTlsConnector;
use rustls::{ClientConfig, RootCertStore};
use serde_json::Value;
use std::sync::Arc;
use tokio_postgres::{Client, NoTls};
use tokio_rustls::TlsConnector;
use webpki_roots::TLS_SERVER_ROOTS;

#[derive(Clone)]
pub struct Db {
    client: Arc<Client>,
}

impl Db {
    /// url diformat ulang: buang channel_binding (tidak didukung driver ini).
    fn clean_url(url: &str) -> String {
        url.split('&')
            .filter(|p| !p.starts_with("channel_binding="))
            .collect::<Vec<_>>()
            .join("&")
    }

    pub async fn connect(url: &str) -> Result<Self, String> {
        let url = Self::clean_url(url);
        let mut roots = RootCertStore::empty();
        roots.extend(TLS_SERVER_ROOTS.iter().cloned());
        let cfg = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let tls = TlsConnector::from(Arc::new(cfg));
        let connector = MakeTlsConnector::new(tls);
        let (client, connection) = tokio_postgres::connect(&url, connector)
            .await
            .map_err(|e| format!("DB connect: {e}"))?;
        tokio::spawn(async move {
            if let Err(e) = connection.await {
                tracing::warn!("DB connection closed: {e}");
            }
        });
        let db = Self {
            client: Arc::new(client),
        };
        db.init().await?;
        Ok(db)
    }

    /// Fallback tanpa TLS (hanya untuk local test, bukan produksi).
    pub async fn connect_insecure(url: &str) -> Result<Self, String> {
        let (client, connection) = tokio_postgres::connect(url, NoTls)
            .await
            .map_err(|e| format!("DB connect: {e}"))?;
        tokio::spawn(async move {
            if let Err(e) = connection.await {
                tracing::warn!("DB connection closed: {e}");
            }
        });
        let db = Self {
            client: Arc::new(client),
        };
        db.init().await?;
        Ok(db)
    }

    async fn init(&self) -> Result<(), String> {
        self.client
            .batch_execute(
                "CREATE TABLE IF NOT EXISTS dc_sessions (
                     sid TEXT PRIMARY KEY,
                     email TEXT NOT NULL,
                     created_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_progress (
                     email TEXT PRIMARY KEY,
                     data JSONB NOT NULL,
                     updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_certificates (
                     code TEXT PRIMARY KEY,
                     email TEXT NOT NULL,
                     course_slug TEXT NOT NULL,
                     issued_at BIGINT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS dc_cert_email_idx
                     ON dc_certificates(email, course_slug);
                 CREATE TABLE IF NOT EXISTS dc_allowed_email (
                     email TEXT PRIMARY KEY,
                     created_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_watch (
                     email TEXT NOT NULL,
                     video_id TEXT NOT NULL,
                     week TEXT NOT NULL,
                     seconds INTEGER NOT NULL DEFAULT 0,
                     updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                     PRIMARY KEY (email, video_id, week)
                 );
                 CREATE INDEX IF NOT EXISTS dc_watch_week_idx ON dc_watch(week);
                 CREATE TABLE IF NOT EXISTS dc_users (
                     email TEXT PRIMARY KEY,
                     pass_hash TEXT NOT NULL,
                     role TEXT NOT NULL DEFAULT 'user',
                     active BOOLEAN NOT NULL DEFAULT true,
                     created_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_courses (
                     slug TEXT PRIMARY KEY,
                     title TEXT NOT NULL,
                     sku TEXT NOT NULL DEFAULT '',
                     active BOOLEAN NOT NULL DEFAULT true,
                     updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_user_courses (
                     email TEXT NOT NULL REFERENCES dc_users(email) ON DELETE CASCADE,
                     course_slug TEXT NOT NULL REFERENCES dc_courses(slug) ON DELETE CASCADE,
                     assigned_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                     PRIMARY KEY (email, course_slug)
                 );
                 CREATE TABLE IF NOT EXISTS dc_course_deleted (
                     slug TEXT PRIMARY KEY,
                     deleted_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_leads (
                     id BIGSERIAL PRIMARY KEY,
                     name TEXT NOT NULL,
                     email TEXT NOT NULL,
                     phone TEXT NOT NULL DEFAULT '',
                     product_sku TEXT NOT NULL,
                     source TEXT NOT NULL DEFAULT '',
                     created_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_course_override (
                     slug TEXT PRIMARY KEY,
                     title TEXT NOT NULL,
                     sku TEXT NOT NULL DEFAULT '',
                     lessons_json TEXT NOT NULL DEFAULT '[]',
                     active BOOLEAN NOT NULL DEFAULT true,
                     updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );
                 CREATE TABLE IF NOT EXISTS dc_login_attempt (
                     email TEXT PRIMARY KEY,
                     fails INTEGER NOT NULL DEFAULT 0,
                     locked_until BIGINT NOT NULL DEFAULT 0,
                     updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
                 );"
            )
            .await
            .map_err(|e| format!("DB init: {e}"))
    }

    pub async fn client_query_allowed(&self) -> Result<Vec<String>, String> {
        self.client.query("SELECT email FROM dc_allowed_email ORDER BY email",&[])
            .await.map(|r| r.iter().map(|x|x.get(0)).collect()).map_err(|e|e.to_string())
    }

    pub async fn email_allowed(&self, email: &str) -> bool {
        self.client
            .query_opt(
                "SELECT 1 FROM dc_allowed_email WHERE lower(email)=lower($1)",
                &[&email],
            )
            .await
            .ok()
            .flatten()
            .is_some()
    }

    pub async fn session_put(&self, sid: &str, email: &str) -> Result<(), String> {
        self.client
            .execute(
                "INSERT INTO dc_sessions(sid,email) VALUES($1,$2)
                 ON CONFLICT(sid) DO UPDATE SET email=EXCLUDED.email, created_at=now()",
                &[&sid, &email],
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub async fn session_delete(&self, sid: &str) {
        let _ = self.client.execute("DELETE FROM dc_sessions WHERE sid=$1", &[&sid]).await;
    }

    pub async fn session_email(&self, sid: &str) -> Option<String> {
        self.client
            .query_opt("SELECT email FROM dc_sessions WHERE sid=$1", &[&sid])
            .await
            .ok()
            .flatten()
            .map(|r| r.get(0))
    }

    pub async fn progress_get(&self, email: &str) -> Value {
        match self
            .client
            .query_opt("SELECT data FROM dc_progress WHERE email=$1", &[&email])
            .await
        {
            Ok(Some(r)) => r.get(0),
            _ => serde_json::json!({"completed": [], "quiz_scores": {}}),
        }
    }

    pub async fn progress_put(&self, email: &str, data: &Value) -> Result<(), String> {
        self.client
            .execute(
                "INSERT INTO dc_progress(email,data) VALUES($1,$2)
                 ON CONFLICT(email) DO UPDATE SET data=EXCLUDED.data, updated_at=now()",
                &[&email, data],
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub async fn progress_all(&self) -> Vec<(String, Value)> {
        match self
            .client
            .query("SELECT email,data FROM dc_progress", &[])
            .await
        {
            Ok(rows) => rows.iter().map(|r| (r.get(0), r.get(1))).collect(),
            Err(_) => vec![],
        }
    }

    /// Tambah durasi tonton (detik) untuk video/minggu tertentu. `delta` dibatasi 0..60
    /// agar tidak ada lonjakan karena tab background / manipulasi client.
    pub async fn watch_add(&self, email: &str, video_id: &str, week: &str, delta: i32) -> Result<(), String> {
        let d = delta.clamp(0, 60);
        self.client
            .execute(
                "INSERT INTO dc_watch(email,video_id,week,seconds) VALUES($1,$2,$3,$4)
                 ON CONFLICT(email,video_id,week) DO UPDATE SET seconds=LEAST(dc_watch.seconds+$4,604800), updated_at=now()",
                &[&email, &video_id, &week, &d],
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Agregat detik tonton per email per minggu ISO per video (YouTube ID).
    pub async fn watch_all(&self) -> Vec<(String, String, String, i64)> {
        match self
            .client
            .query("SELECT email,week,video_id,SUM(seconds)::bigint FROM dc_watch GROUP BY email,week,video_id ORDER BY week DESC,email,video_id", &[])
            .await
        {
            Ok(rows) => rows.iter().map(|r| (r.get(0), r.get(1), r.get(2), r.get(3))).collect(),
            Err(_) => vec![],
        }
    }

    // ---- Users & assignments -------------------------------------------------
    pub async fn user_get(&self, email: &str) -> Option<(String, String, bool)> {
        self.client.query_opt(
            "SELECT pass_hash,role,active FROM dc_users WHERE lower(email)=lower($1)", &[&email]
        ).await.ok().flatten().map(|r| (r.get(0), r.get(1), r.get(2)))
    }

    pub async fn user_list(&self) -> Vec<serde_json::Value> {
        match self.client.query(
            "SELECT u.email,u.role,u.active,COUNT(uc.course_slug)::bigint
             FROM dc_users u LEFT JOIN dc_user_courses uc ON uc.email=u.email
             GROUP BY u.email,u.role,u.active ORDER BY u.email", &[]).await
        {
            Ok(rows) => rows.iter().map(|r| serde_json::json!({
                "email": r.get::<_,String>(0), "role": r.get::<_,String>(1),
                "active": r.get::<_,bool>(2), "courses": r.get::<_,i64>(3),
            })).collect(),
            Err(_) => vec![],
        }
    }

    /// Rate limit login. Return (fails, locked_until_unix).
    pub async fn login_attempt_get(&self, email: &str) -> (i32, i64) {
        self.client.query_opt(
            "SELECT fails,locked_until FROM dc_login_attempt WHERE email=$1",
            &[&email.to_lowercase()]).await.ok().flatten()
            .map(|r| (r.get::<_,i32>(0), r.get::<_,i64>(1)))
            .unwrap_or((0,0))
    }
    /// Catat gagal; jika <=5 kembalikan sisa percobaan, otherwise locked.
    pub async fn login_attempt_fail(&self, email: &str, limit: i32, lock_secs: i64) -> (i32, i64) {
        let now = crate::auth::now_secs() as i64;
        self.client.query_opt(
            "INSERT INTO dc_login_attempt(email,fails,locked_until,updated_at)
             VALUES($1,1,0,now())
             ON CONFLICT(email) DO UPDATE SET
               fails=CASE WHEN dc_login_attempt.locked_until>$2
                          THEN dc_login_attempt.fails ELSE dc_login_attempt.fails+1 END,
               locked_until=CASE WHEN dc_login_attempt.fails+1>=$3
                          THEN $2+$4 ELSE 0 END,
               updated_at=now()
             RETURNING fails,locked_until",
            &[&email.to_lowercase(), &now, &limit, &lock_secs]).await.ok().flatten()
            .map(|r| (r.get::<_,i32>(0), r.get::<_,i64>(1)))
            .unwrap_or((limit, now+lock_secs))
    }
    pub async fn login_attempt_reset(&self, email: &str) {
        let _ = self.client.execute(
            "DELETE FROM dc_login_attempt WHERE email=$1", &[&email.to_lowercase()]).await;
    }

    pub async fn user_put(&self, email: &str, hash: &str, role: &str, active: bool) -> Result<(),String> {
        self.client.execute(
            "INSERT INTO dc_users(email,pass_hash,role,active) VALUES($1,$2,$3,$4)
             ON CONFLICT(email) DO UPDATE SET pass_hash=CASE WHEN $2='' THEN dc_users.pass_hash ELSE $2 END,
             role=EXCLUDED.role,active=EXCLUDED.active",
            &[&email.to_lowercase(), &hash, &role, &active]).await.map(|_|()).map_err(|e|e.to_string())
    }

    pub async fn user_del(&self, email: &str) -> Result<(),String> {
        self.client.execute("DELETE FROM dc_users WHERE lower(email)=lower($1)", &[&email])
            .await.map(|_|()).map_err(|e|e.to_string())
    }

    /// Semua override course (slug,title,sku,lessons_json,active).
    pub async fn course_override_all(&self) -> Vec<(String,String,String,String,bool)> {
        match self.client.query(
            "SELECT slug,title,sku,lessons_json,active FROM dc_course_override ORDER BY slug", &[]).await
        {
            Ok(rows) => rows.iter().map(|r| (r.get(0),r.get(1),r.get(2),r.get(3),r.get(4))).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn course_override_get(&self, slug: &str) -> Option<(String,String,String,String,bool)> {
        self.client.query_opt(
            "SELECT slug,title,sku,lessons_json,active FROM dc_course_override WHERE slug=$1", &[&slug]).await
            .ok().flatten().map(|r| (r.get(0),r.get(1),r.get(2),r.get(3),r.get(4)))
    }
    pub async fn course_override_put(&self, slug: &str, title: &str, sku: &str, lessons_json: &str, active: bool) -> Result<(),String> {
        self.client.execute(
            "INSERT INTO dc_course_override(slug,title,sku,lessons_json,active) VALUES($1,$2,$3,$4,$5)
             ON CONFLICT(slug) DO UPDATE SET title=EXCLUDED.title,sku=EXCLUDED.sku,
             lessons_json=EXCLUDED.lessons_json,active=EXCLUDED.active,updated_at=now()",
            &[&slug,&title,&sku,&lessons_json,&active]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn course_override_del(&self, slug: &str) -> Result<(),String> {
        self.client.execute("DELETE FROM dc_course_override WHERE slug=$1", &[&slug])
            .await.map(|_|()).map_err(|e|e.to_string())
    }

    pub async fn assign_list(&self) -> Vec<(String,String)> {
        match self.client.query("SELECT email,course_slug FROM dc_user_courses ORDER BY email,course_slug",&[]).await {
            Ok(rows)=>rows.iter().map(|r|(r.get(0),r.get(1))).collect(), Err(_)=>vec![],
        }
    }

    pub async fn assign_add(&self, email:&str, slug:&str)->Result<(),String>{
        self.client.execute("INSERT INTO dc_user_courses(email,course_slug) VALUES($1,$2) ON CONFLICT DO NOTHING",
            &[&email.to_lowercase(),&slug]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn assign_del(&self, email:&str, slug:&str)->Result<(),String>{
        self.client.execute("DELETE FROM dc_user_courses WHERE lower(email)=lower($1) AND course_slug=$2",
            &[&email,&slug]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn assigned(&self, email:&str, slug:&str)->bool{
        self.client.query_opt("SELECT 1 FROM dc_user_courses WHERE lower(email)=lower($1) AND course_slug=$2",
            &[&email,&slug]).await.ok().flatten().is_some()
    }

    pub async fn course_meta_all(&self)->Vec<(String,String,String,bool)>{
        match self.client.query("SELECT slug,title,sku,active FROM dc_courses ORDER BY slug",&[]).await {
            Ok(rows)=>rows.iter().map(|r|(r.get(0),r.get(1),r.get(2),r.get(3))).collect(), Err(_)=>vec![],
        }
    }
    pub async fn course_meta_put(&self, slug:&str, title:&str, active:bool)->Result<(),String>{
        self.client.execute("INSERT INTO dc_courses(slug,title,active) VALUES($1,$2,$3) ON CONFLICT(slug) DO UPDATE SET title=EXCLUDED.title,active=EXCLUDED.active,updated_at=now()",
            &[&slug,&title,&active]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn course_meta_del(&self, slug:&str)->Result<(),String>{
        self.client.execute("DELETE FROM dc_courses WHERE slug=$1",&[&slug]).await.map(|_|()).map_err(|e|e.to_string())
    }
    /// Tandai course sebagai dihapus permanen (jangan muncul lagi setelah restart).
    pub async fn course_tombstone(&self, slug:&str)->Result<(),String>{
        self.client.execute("INSERT INTO dc_course_deleted(slug) VALUES($1) ON CONFLICT DO NOTHING",&[&slug]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn course_untombstone(&self, slug:&str)->Result<(),String>{
        self.client.execute("DELETE FROM dc_course_deleted WHERE slug=$1",&[&slug]).await.map(|_|()).map_err(|e|e.to_string())
    }
    pub async fn course_deleted(&self)->std::collections::HashSet<String>{
        match self.client.query("SELECT slug FROM dc_course_deleted",&[]).await {
            Ok(rows)=>rows.iter().map(|r|r.get(0)).collect(), Err(_)=>std::collections::HashSet::new(),
        }
    }

    pub async fn cert_put(
        &self,
        code: &str,
        email: &str,
        slug: &str,
        issued: i64,
    ) -> Result<(), String> {
        self.client
            .execute(
                "INSERT INTO dc_certificates(code,email,course_slug,issued_at)
                 VALUES($1,$2,$3,$4) ON CONFLICT(code) DO NOTHING",
                &[&code, &email, &slug, &issued],
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub async fn cert_get(&self, email: &str, slug: &str) -> Option<Value> {
        self.client
            .query_opt(
                "SELECT code, issued_at FROM dc_certificates
                 WHERE email=$1 AND course_slug=$2 ORDER BY issued_at DESC LIMIT 1",
                &[&email, &slug],
            )
            .await
            .ok()
            .flatten()
            .map(|r| {
                serde_json::json!({
                    "code": r.get::<_, String>(0),
                    "user_email": email,
                    "course_slug": slug,
                    "issued_at": r.get::<_, i64>(1),
                })
            })
    }
    /// Simpan lead pendaftaran internal (website berdiri sendiri).
    pub async fn lead_save(&self, name: &str, email: &str, phone: &str, sku: &str, source: &str) -> Result<(), String> {
        self.client.execute(
            "INSERT INTO dc_leads (name,email,phone,product_sku,source) VALUES ($1,$2,$3,$4,$5)",
            &[&name, &email, &phone, &sku, &source],
        ).await.map(|_| ()).map_err(|e| e.to_string())
    }

}
