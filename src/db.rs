//! MySQL Community store — session, progress, sertifikat.
//! Porting dari Postgres: $n -> ?, JSONB -> JSON, ON CONFLICT -> ON DUPLICATE KEY,
//! RETURNING -> SELECT terpisah, ::bigint -> CAST(... AS SIGNED).
use mysql_async::prelude::*;
use mysql_async::{Pool, Row};
use serde_json::Value;

#[derive(Clone)]
pub struct Db {
    pool: Pool,
}

fn s(row: &Row, i: usize) -> String {
    row.get::<String, usize>(i).unwrap_or_default()
}
fn i32v(row: &Row, i: usize) -> i32 {
    row.get::<i32, usize>(i).unwrap_or(0)
}
fn i64v(row: &Row, i: usize) -> i64 {
    row.get::<i64, usize>(i)
        .or_else(|| row.get::<i32, usize>(i).map(|v| v as i64))
        .unwrap_or(0)
}
fn boolv(row: &Row, i: usize) -> bool {
    row.get::<i8, usize>(i).unwrap_or(0) != 0 || row.get::<bool, usize>(i).unwrap_or(false)
}
fn jsonv(row: &Row, i: usize) -> Value {
    let raw: String = row.get::<String, usize>(i).unwrap_or_else(|| "{}".into());
    serde_json::from_str(&raw)
        .unwrap_or_else(|_| serde_json::json!({"completed": [], "quiz_scores": {}}))
}

impl Db {
    pub async fn connect(url: &str) -> Result<Self, String> {
        let opts = mysql_async::Opts::from_url(url).map_err(|e| format!("DB url: {e}"))?;
        let pool = Pool::new(opts);
        let mut conn = pool
            .get_conn()
            .await
            .map_err(|e| format!("DB connect: {e}"))?;
        conn.query_drop("SELECT 1")
            .await
            .map_err(|e| format!("DB ping: {e}"))?;
        drop(conn);
        let db = Self { pool };
        db.init().await?;
        Ok(db)
    }
    pub async fn connect_insecure(url: &str) -> Result<Self, String> {
        Self::connect(url).await
    }

    async fn init(&self) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        for stmt in [
            "CREATE TABLE IF NOT EXISTS dc_sessions (sid VARCHAR(255) PRIMARY KEY, email VARCHAR(255) NOT NULL, created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_progress (email VARCHAR(255) PRIMARY KEY, data JSON NOT NULL, updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_certificates (code VARCHAR(255) PRIMARY KEY, email VARCHAR(255) NOT NULL, course_slug VARCHAR(255) NOT NULL, issued_at BIGINT NOT NULL) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_allowed_email (email VARCHAR(255) PRIMARY KEY, created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_watch (email VARCHAR(255) NOT NULL, video_id VARCHAR(255) NOT NULL, week VARCHAR(32) NOT NULL, seconds INT NOT NULL DEFAULT 0, updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP, PRIMARY KEY (email, video_id, week)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_users (email VARCHAR(255) PRIMARY KEY, pass_hash TEXT NOT NULL, role VARCHAR(32) NOT NULL DEFAULT 'user', active TINYINT(1) NOT NULL DEFAULT 1, created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_courses (slug VARCHAR(255) PRIMARY KEY, title TEXT NOT NULL, sku VARCHAR(64) NOT NULL DEFAULT '', active TINYINT(1) NOT NULL DEFAULT 1, audience VARCHAR(16) NOT NULL DEFAULT 'Academy', updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            // Migrasi audience: ALTER dijalankan terpisah via SQL (MySQL 8 tidak
            // mendukung ADD COLUMN IF NOT EXISTS). Kolom sudah ada di DB dev.
            "CREATE TABLE IF NOT EXISTS dc_user_courses (email VARCHAR(255) NOT NULL, course_slug VARCHAR(255) NOT NULL, assigned_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, duration_months SMALLINT NULL, expires_at DATETIME NULL, PRIMARY KEY (email, course_slug), FOREIGN KEY (email) REFERENCES dc_users(email) ON DELETE CASCADE, FOREIGN KEY (course_slug) REFERENCES dc_courses(slug) ON DELETE CASCADE) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_course_deleted (slug VARCHAR(255) PRIMARY KEY, deleted_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_leads (id BIGINT AUTO_INCREMENT PRIMARY KEY, name TEXT NOT NULL, email VARCHAR(255) NOT NULL, phone VARCHAR(32) NOT NULL DEFAULT '', product_sku VARCHAR(64) NOT NULL, source VARCHAR(64) NOT NULL DEFAULT '', created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_contacts (email VARCHAR(255) PRIMARY KEY, name VARCHAR(255) NOT NULL DEFAULT '', phone VARCHAR(32) NOT NULL DEFAULT '', source VARCHAR(64) NOT NULL DEFAULT '', created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_lists (id BIGINT AUTO_INCREMENT PRIMARY KEY, name VARCHAR(255) NOT NULL, created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_tags (id BIGINT AUTO_INCREMENT PRIMARY KEY, name VARCHAR(255) NOT NULL, created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_contact_list (email VARCHAR(255) NOT NULL, list_id BIGINT NOT NULL, PRIMARY KEY (email, list_id)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_contact_tag (email VARCHAR(255) NOT NULL, tag_id BIGINT NOT NULL, PRIMARY KEY (email, tag_id)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_campaigns (id BIGINT PRIMARY KEY, title VARCHAR(255) NOT NULL, slug VARCHAR(255) NOT NULL DEFAULT '', status VARCHAR(32) NOT NULL DEFAULT 'draft', subject VARCHAR(255) NOT NULL DEFAULT '', pre_header VARCHAR(255) NOT NULL DEFAULT '', body MEDIUMTEXT NOT NULL, stats VARCHAR(2048) NOT NULL DEFAULT '', created_at VARCHAR(32) NOT NULL DEFAULT '', updated_at VARCHAR(32) NOT NULL DEFAULT '') ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_automation_steps (id BIGINT PRIMARY KEY, automation_id BIGINT NOT NULL, urut INT NOT NULL DEFAULT 0, kind VARCHAR(32) NOT NULL, cfg VARCHAR(4096) NOT NULL DEFAULT '{}', parent_step_id BIGINT NOT NULL DEFAULT 0, branch VARCHAR(8) NOT NULL DEFAULT '', KEY idx_auto (automation_id, urut)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_automation_enrollments (id BIGINT AUTO_INCREMENT PRIMARY KEY, automation_id BIGINT NOT NULL, email VARCHAR(255) NOT NULL, status VARCHAR(24) NOT NULL DEFAULT 'active', step_idx INT NOT NULL DEFAULT 0, next_run_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP, created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP, UNIQUE KEY uq_enroll (automation_id, email), KEY idx_due (status, next_run_at)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_smtp_events (id BIGINT AUTO_INCREMENT PRIMARY KEY, email VARCHAR(255) NOT NULL, event VARCHAR(32) NOT NULL, email_id VARCHAR(128) NOT NULL DEFAULT '', subject VARCHAR(255) NOT NULL DEFAULT '', bounce VARCHAR(16) NOT NULL DEFAULT '', raw TEXT NOT NULL, received_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, KEY idx_email (email), KEY idx_event (event)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_crm_automation_runs (id BIGINT AUTO_INCREMENT PRIMARY KEY, enrollment_id BIGINT NOT NULL, automation_id BIGINT NOT NULL, email VARCHAR(255) NOT NULL, step_idx INT NOT NULL, kind VARCHAR(32) NOT NULL, result VARCHAR(24) NOT NULL, detail VARCHAR(1024) NOT NULL DEFAULT '', created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, KEY idx_run (automation_id, created_at)) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_smtp_config (id TINYINT PRIMARY KEY, host VARCHAR(255) NOT NULL DEFAULT '', port INT NOT NULL DEFAULT 587, user_name VARCHAR(255) NOT NULL DEFAULT '', pass_secret VARCHAR(512) NOT NULL DEFAULT '', from_addr VARCHAR(255) NOT NULL DEFAULT '', secure TINYINT NOT NULL DEFAULT 0, updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP)",
            "CREATE TABLE IF NOT EXISTS dc_campaign_sends (id BIGINT AUTO_INCREMENT PRIMARY KEY, campaign_id BIGINT NOT NULL, email VARCHAR(255) NOT NULL, status VARCHAR(16) NOT NULL, error VARCHAR(512) NOT NULL DEFAULT '', sent_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, INDEX(campaign_id), INDEX(sent_at))",
            "CREATE TABLE IF NOT EXISTS dc_crm_automations (id BIGINT PRIMARY KEY, title VARCHAR(255) NOT NULL, trigger_name VARCHAR(64) NOT NULL DEFAULT 'fluentcrm_contact_added_to_tags', status VARCHAR(32) NOT NULL DEFAULT 'draft', conditions VARCHAR(2048) NOT NULL DEFAULT '', settings VARCHAR(2048) NOT NULL DEFAULT '', subscribers_count INT NOT NULL DEFAULT 0, description VARCHAR(2048) NOT NULL DEFAULT '', source_tag_ids VARCHAR(512) NOT NULL DEFAULT '', created_at VARCHAR(32) NOT NULL DEFAULT '', updated_at VARCHAR(32) NOT NULL DEFAULT '') ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_course_override (slug VARCHAR(255) PRIMARY KEY, title TEXT NOT NULL, sku VARCHAR(64) NOT NULL DEFAULT '', lessons_json MEDIUMTEXT NOT NULL, active TINYINT(1) NOT NULL DEFAULT 1, updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
            "CREATE TABLE IF NOT EXISTS dc_login_attempt (email VARCHAR(255) PRIMARY KEY, fails INT NOT NULL DEFAULT 0, locked_until BIGINT NOT NULL DEFAULT 0, updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        ] {
            conn.query_drop(stmt).await.map_err(|e| format!("DB init: {e}"))?;
        }
        for (tbl, idx, cols) in [
            (
                "dc_certificates",
                "dc_cert_email_idx",
                "(email, course_slug)",
            ),
            ("dc_watch", "dc_watch_week_idx", "(week)"),
        ] {
            let q = format!("SELECT COUNT(1) FROM information_schema.STATISTICS WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME='{tbl}' AND INDEX_NAME='{idx}'");
            let n: u64 = conn.query_first(q).await.ok().flatten().unwrap_or(0);
            if n == 0 {
                conn.query_drop(format!("CREATE INDEX {idx} ON {tbl}{cols}"))
                    .await
                    .map_err(|e| format!("DB index: {e}"))?;
            }
        }
        Ok(())
    }

    pub async fn client_query_allowed(&self) -> Result<Vec<String>, String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.query("SELECT email FROM dc_allowed_email ORDER BY email")
            .await
            .map(|rows: Vec<Row>| rows.iter().map(|r| s(r, 0)).collect())
            .map_err(|e| e.to_string())
    }

    pub async fn email_allowed(&self, email: &str) -> bool {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return false,
        };
        conn.exec_first::<u8, _, _>(
            "SELECT 1 FROM dc_allowed_email WHERE lower(email)=lower(?)",
            (email,),
        )
        .await
        .ok()
        .flatten()
        .is_some()
    }

    pub async fn session_put(&self, sid: &str, email: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_sessions(sid,email) VALUES(?,?) ON DUPLICATE KEY UPDATE email=VALUES(email), created_at=CURRENT_TIMESTAMP",
            (sid, email)).await.map_err(|e| e.to_string())
    }
    pub async fn session_delete(&self, sid: &str) {
        if let Ok(mut conn) = self.pool.get_conn().await {
            let _ = conn
                .exec_drop("DELETE FROM dc_sessions WHERE sid=?", (sid,))
                .await;
        }
    }
    pub async fn session_email(&self, sid: &str) -> Option<String> {
        let mut conn = self.pool.get_conn().await.ok()?;
        conn.exec_first("SELECT email FROM dc_sessions WHERE sid=?", (sid,))
            .await
            .ok()
            .flatten()
    }

    pub async fn progress_get(&self, email: &str) -> Value {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return serde_json::json!({"completed": [], "quiz_scores": {}}),
        };
        match conn
            .exec_first::<Row, _, _>("SELECT data FROM dc_progress WHERE email=?", (email,))
            .await
        {
            Ok(Some(r)) => jsonv(&r, 0),
            _ => serde_json::json!({"completed": [], "quiz_scores": {}}),
        }
    }
    pub async fn progress_put(&self, email: &str, data: &Value) -> Result<(), String> {
        let raw = data.to_string();
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_progress(email,data) VALUES(?,?) ON DUPLICATE KEY UPDATE data=VALUES(data), updated_at=CURRENT_TIMESTAMP",
            (email, raw)).await.map_err(|e| e.to_string())
    }
    pub async fn progress_all(&self) -> Vec<(String, Value)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query("SELECT email,data FROM dc_progress").await {
            Ok(rows) => rows.iter().map(|r| (s(r, 0), jsonv(r, 1))).collect(),
            Err(_) => vec![],
        }
    }

    pub async fn watch_add(
        &self,
        email: &str,
        video_id: &str,
        week: &str,
        delta: i32,
    ) -> Result<(), String> {
        let d = delta.clamp(0, 60);
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_watch(email,video_id,week,seconds) VALUES(?,?,?,?) ON DUPLICATE KEY UPDATE seconds=LEAST(seconds+VALUES(seconds),604800), updated_at=CURRENT_TIMESTAMP",
            (email, video_id, week, d)).await.map_err(|e| e.to_string())
    }
    pub async fn watch_all(&self) -> Vec<(String, String, String, i64)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query("SELECT email,week,video_id,CAST(SUM(seconds) AS SIGNED) FROM dc_watch GROUP BY email,week,video_id ORDER BY week DESC,email,video_id").await {
            Ok(rows) => rows.iter().map(|r| (s(r, 0), s(r, 1), s(r, 2), i64v(r, 3))).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn watch_by_filter(
        &self,
        emails: Option<&[String]>,
        courses: Option<&[String]>,
    ) -> Vec<(String, String, String, i64)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let mut sql = String::from(
            "SELECT email,week,video_id,CAST(SUM(seconds) AS SIGNED) FROM dc_watch WHERE 1=1",
        );
        let mut params: Vec<String> = Vec::new();
        if let Some(es) = emails {
            if !es.is_empty() {
                sql.push_str(&format!(
                    " AND email IN ({})",
                    vec!["?"; es.len()].join(",")
                ));
                params.extend(es.iter().cloned());
            }
        }
        if let Some(cs) = courses {
            if !cs.is_empty() {
                sql.push_str(&format!(
                    " AND video_id IN ({})",
                    vec!["?"; cs.len()].join(",")
                ));
                params.extend(cs.iter().cloned());
            }
        }
        sql.push_str(" GROUP BY email,week,video_id ORDER BY week DESC,email,video_id");
        match conn.exec::<Row, _, _>(&sql, params).await {
            Ok(rows) => rows
                .iter()
                .map(|r| (s(r, 0), s(r, 1), s(r, 2), i64v(r, 3)))
                .collect(),
            Err(_) => vec![],
        }
    }

    // ---- Users & assignments -------------------------------------------------
    pub async fn user_get(&self, email: &str) -> Option<(String, String, bool)> {
        let mut conn = self.pool.get_conn().await.ok()?;
        conn.exec_first::<Row, _, _>(
            "SELECT pass_hash,role,active FROM dc_users WHERE lower(email)=lower(?)",
            (email,),
        )
        .await
        .ok()
        .flatten()
        .map(|r| (s(&r, 0), s(&r, 1), boolv(&r, 2)))
    }
    pub async fn user_list(&self) -> Vec<serde_json::Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query(
            "SELECT u.email,u.role,u.active,CAST(COUNT(uc.course_slug) AS SIGNED) FROM dc_users u LEFT JOIN dc_user_courses uc ON uc.email=u.email GROUP BY u.email,u.role,u.active ORDER BY u.email").await
        {
            Ok(rows) => rows.iter().map(|r| serde_json::json!({
                "email": s(r, 0), "role": s(r, 1), "active": boolv(r, 2), "courses": i64v(r, 3),
            })).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn login_attempt_get(&self, email: &str) -> (i32, i64) {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return (0, 0),
        };
        conn.exec_first::<Row, _, _>(
            "SELECT fails,locked_until FROM dc_login_attempt WHERE email=?",
            (email.to_lowercase(),),
        )
        .await
        .ok()
        .flatten()
        .map(|r| (i32v(&r, 0), i64v(&r, 1)))
        .unwrap_or((0, 0))
    }
    pub async fn login_attempt_fail(&self, email: &str, limit: i32, lock_secs: i64) -> (i32, i64) {
        let now = crate::auth::now_secs() as i64;
        let em = email.to_lowercase();
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return (limit, now + lock_secs),
        };
        let upsert = "INSERT INTO dc_login_attempt(email,fails,locked_until,updated_at) VALUES(?,1,0,CURRENT_TIMESTAMP) ON DUPLICATE KEY UPDATE fails=CASE WHEN locked_until>? THEN fails ELSE fails+1 END, locked_until=CASE WHEN fails+1>=? THEN ?+? ELSE 0 END, updated_at=CURRENT_TIMESTAMP";
        let _ = conn
            .exec_drop(upsert, (em.clone(), now, limit, now, lock_secs))
            .await;
        conn.exec_first::<Row, _, _>(
            "SELECT fails,locked_until FROM dc_login_attempt WHERE email=?",
            (em,),
        )
        .await
        .ok()
        .flatten()
        .map(|r| (i32v(&r, 0), i64v(&r, 1)))
        .unwrap_or((limit, now + lock_secs))
    }
    pub async fn login_attempt_reset(&self, email: &str) {
        if let Ok(mut conn) = self.pool.get_conn().await {
            let _ = conn
                .exec_drop(
                    "DELETE FROM dc_login_attempt WHERE email=?",
                    (email.to_lowercase(),),
                )
                .await;
        }
    }
    pub async fn user_put(
        &self,
        email: &str,
        hash: &str,
        role: &str,
        active: bool,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_users(email,pass_hash,role,active) VALUES(?,?,?,?) ON DUPLICATE KEY UPDATE pass_hash=CASE WHEN ?='' THEN pass_hash ELSE ? END, role=VALUES(role),active=VALUES(active)",
            (email.to_lowercase(), hash, role, active as i8, hash, hash)).await.map_err(|e| e.to_string())
    }
    pub async fn user_del(&self, email: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_users WHERE lower(email)=lower(?)", (email,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn course_override_all(&self) -> Vec<(String, String, String, String, bool)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn
            .query(
                "SELECT slug,title,sku,lessons_json,active FROM dc_course_override ORDER BY slug",
            )
            .await
        {
            Ok(rows) => rows
                .iter()
                .map(|r| (s(r, 0), s(r, 1), s(r, 2), s(r, 3), boolv(r, 4)))
                .collect(),
            Err(_) => vec![],
        }
    }
    pub async fn course_override_get(
        &self,
        slug: &str,
    ) -> Option<(String, String, String, String, bool)> {
        let mut conn = self.pool.get_conn().await.ok()?;
        conn.exec_first::<Row, _, _>(
            "SELECT slug,title,sku,lessons_json,active FROM dc_course_override WHERE slug=?",
            (slug,),
        )
        .await
        .ok()
        .flatten()
        .map(|r| (s(&r, 0), s(&r, 1), s(&r, 2), s(&r, 3), boolv(&r, 4)))
    }
    pub async fn course_override_put(
        &self,
        slug: &str,
        title: &str,
        sku: &str,
        lessons_json: &str,
        active: bool,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_course_override(slug,title,sku,lessons_json,active) VALUES(?,?,?,?,?) ON DUPLICATE KEY UPDATE title=VALUES(title),sku=VALUES(sku),lessons_json=VALUES(lessons_json),active=VALUES(active),updated_at=CURRENT_TIMESTAMP",
            (slug, title, sku, lessons_json, active as i8)).await.map_err(|e| e.to_string())
    }
    pub async fn course_override_del(&self, slug: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_course_override WHERE slug=?", (slug,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn assign_list(&self) -> Vec<(String, String)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn
            .query("SELECT email,course_slug,duration_months,expires_at FROM dc_user_courses ORDER BY email,course_slug")
            .await
        {
            Ok(rows) => rows.iter().map(|r| (s(r, 0), s(r, 1))).collect(),
            Err(_) => vec![],
        }
    }
    /// Detail assignment: (email, slug, duration_months, expires_at, masih_aktif).
    pub async fn assign_detail_all(&self) -> Vec<(String, String, Option<i16>, Option<String>, bool)> {
        let mut conn = match self.pool.get_conn().await { Ok(c) => c, Err(_) => return vec![] };
        match conn.query("SELECT email,course_slug,duration_months,DATE_FORMAT(expires_at,'%Y-%m-%d %H:%i:%s'),(expires_at IS NULL OR expires_at > NOW()) FROM dc_user_courses ORDER BY email,course_slug").await {
            Ok(rows) => rows.iter().map(|r| (s(r,0), s(r,1),
                r.get_opt::<i16,_>(2).and_then(|v| v.ok()),
                r.get_opt::<String,_>(3).and_then(|v| v.ok()),
                r.get_opt::<i64,_>(4).and_then(|v| v.ok()).unwrap_or(0) == 1)).collect(),
            Err(_) => vec![],
        }
    }
    /// duration_months: None/0 = lifetime; else 1/3/6/12.
    pub async fn assign_add(&self, email: &str, slug: &str, duration_months: Option<i16>) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let months = duration_months.unwrap_or(0);
        conn.exec_drop(
            "INSERT INTO dc_user_courses(email,course_slug,duration_months,expires_at) VALUES(?,?,?,CASE WHEN ? > 0 THEN DATE_ADD(NOW(), INTERVAL ? MONTH) ELSE NULL END)              ON DUPLICATE KEY UPDATE duration_months=VALUES(duration_months), expires_at=VALUES(expires_at), assigned_at=NOW()",
            (email.to_lowercase(), slug, months, months, months),
        )
        .await
        .map_err(|e| e.to_string())
    }
    /// Hanya assignment yang masih aktif (lifetime atau belum expired) — untuk daftar course.
    pub async fn assign_list_active(&self) -> Vec<(String, String)> {
        let mut conn = match self.pool.get_conn().await { Ok(c) => c, Err(_) => return vec![] };
        match conn.query("SELECT email,course_slug FROM dc_user_courses WHERE expires_at IS NULL OR expires_at > NOW() ORDER BY email,course_slug").await {
            Ok(rows) => rows.iter().map(|r| (s(r,0), s(r,1))).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn assign_del(&self, email: &str, slug: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "DELETE FROM dc_user_courses WHERE lower(email)=lower(?) AND course_slug=?",
            (email, slug),
        )
        .await
        .map_err(|e| e.to_string())
    }
    pub async fn assigned(&self, email: &str, slug: &str) -> bool {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return false,
        };
        conn.exec_first::<u8, _, _>(
            "SELECT 1 FROM dc_user_courses WHERE lower(email)=lower(?) AND course_slug=?",
            (email, slug),
        )
        .await
        .ok()
        .flatten()
        .is_some()
    }
    /// Akses aktif = ada assignment DAN (lifetime ATAU belum kedaluwarsa).
    pub async fn assigned_active(&self, email: &str, slug: &str) -> bool {
        let mut conn = match self.pool.get_conn().await { Ok(c) => c, Err(_) => return false };
        conn.exec_first::<u8, _, _>(
            "SELECT 1 FROM dc_user_courses WHERE lower(email)=lower(?) AND course_slug=?              AND (expires_at IS NULL OR expires_at > NOW())",
            (email, slug),
        )
        .await.ok().flatten().is_some()
    }

    pub async fn course_meta_all(&self) -> Vec<(String, String, String, bool, String)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn
            .query("SELECT slug,title,sku,active,audience FROM dc_courses ORDER BY slug")
            .await
        {
            Ok(rows) => rows
                .iter()
                .map(|r| (s(r, 0), s(r, 1), s(r, 2), boolv(r, 3), s(r, 4)))
                .collect(),
            Err(_) => vec![],
        }
    }
    /// 10 course dengan peserta terbanyak (proxy "paling banyak ditonton").
    /// `dc_watch` hanya mencatat detik video per email dan di dev cuma 2 baris,
    /// sehingga agregat enrollment adalah sinyal yang jujur untuk ranking.
    pub async fn top_courses(&self, limit: u32) -> Vec<(String, String, String, i64)> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn
            .query(format!(
                "SELECT c.slug,c.title,c.sku,COUNT(u.email) AS n \
             FROM dc_courses c JOIN dc_user_courses u ON u.course_slug=c.slug \
             WHERE c.active=1 AND c.audience='Academy' GROUP BY c.slug,c.title,c.sku \
             ORDER BY n DESC,c.slug LIMIT {}",
                limit
            ))
            .await
        {
            Ok(rows) => rows
                .iter()
                .map(|r| (s(r, 0), s(r, 1), s(r, 2), i64v(r, 3)))
                .collect(),
            Err(_) => vec![],
        }
    }

    pub async fn course_meta_put(
        &self,
        slug: &str,
        title: &str,
        active: bool,
    ) -> Result<(), String> {
        // Default Academy — menjaga caller lama (import/seed) tetap aman.
        self.course_meta_put_audience(slug, title, active, "Academy")
            .await
    }

    pub async fn course_meta_put_audience(
        &self,
        slug: &str,
        title: &str,
        active: bool,
        audience: &str,
    ) -> Result<(), String> {
        let audience = if audience.eq_ignore_ascii_case("internal") {
            "Internal"
        } else {
            "Academy"
        };
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("INSERT INTO dc_courses(slug,title,active,audience) VALUES(?,?,?,?) ON DUPLICATE KEY UPDATE title=VALUES(title),active=VALUES(active),audience=VALUES(audience),updated_at=CURRENT_TIMESTAMP",
            (slug, title, active as i8, audience)).await.map_err(|e| e.to_string())
    }

    /// Audience sebuah course. Default Academy bila baris tidak ditemukan.
    pub async fn course_audience(&self, slug: &str) -> String {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return "Academy".into(),
        };
        match conn
            .exec_first::<String, _, _>("SELECT audience FROM dc_courses WHERE slug=?", (slug,))
            .await
        {
            Ok(Some(a)) if a.eq_ignore_ascii_case("internal") => "Internal".into(),
            _ => "Academy".into(),
        }
    }
    pub async fn course_meta_del(&self, slug: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_courses WHERE slug=?", (slug,))
            .await
            .map_err(|e| e.to_string())
    }
    pub async fn course_tombstone(&self, slug: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT IGNORE INTO dc_course_deleted(slug) VALUES(?)",
            (slug,),
        )
        .await
        .map_err(|e| e.to_string())
    }
    pub async fn course_untombstone(&self, slug: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_course_deleted WHERE slug=?", (slug,))
            .await
            .map_err(|e| e.to_string())
    }
    pub async fn course_deleted(&self) -> std::collections::HashSet<String> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return std::collections::HashSet::new(),
        };
        match conn.query("SELECT slug FROM dc_course_deleted").await {
            Ok(rows) => rows.iter().map(|r| s(r, 0)).collect(),
            Err(_) => std::collections::HashSet::new(),
        }
    }

    pub async fn cert_put(
        &self,
        code: &str,
        email: &str,
        slug: &str,
        issued: i64,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT IGNORE INTO dc_certificates(code,email,course_slug,issued_at) VALUES(?,?,?,?)",
            (code, email, slug, issued),
        )
        .await
        .map_err(|e| e.to_string())
    }
    pub async fn cert_get(&self, email: &str, slug: &str) -> Option<Value> {
        let mut conn = self.pool.get_conn().await.ok()?;
        conn.exec_first::<Row, _, _>(
            "SELECT code, issued_at FROM dc_certificates WHERE email=? AND course_slug=? ORDER BY issued_at DESC LIMIT 1",
            (email, slug)).await.ok().flatten().map(|r| serde_json::json!({
                "code": s(&r,0), "user_email": email, "course_slug": slug, "issued_at": i64v(&r,1), "course_fp": "",
            }))
    }
    // ---- CRM Email: kontak, list, tag (lokal — bukan FluentCRM produksi) ----
    pub async fn crm_contact_get(&self, email: &str) -> Option<Value> {
        let mut conn = self.pool.get_conn().await.ok()?;
        let row: Option<mysql_async::Row> = conn
            .query_first(format!(
                "SELECT email,name,phone,source FROM dc_crm_contacts WHERE email='{}'",
                email.replace("'", "''")
            ))
            .await
            .ok()?;
        row.map(|r| {
            serde_json::json!({
                "email": s(&r,0), "name": s(&r,1), "phone": s(&r,2), "source": s(&r,3),
            })
        })
    }

    /// Kontak CRM dengan pagination. Return (total, rows).
    pub async fn crm_contacts(
        &self,
        list_id: Option<i64>,
        tag_id: Option<i64>,
        page: i64,
        per_page: i64,
    ) -> (i64, Vec<Value>) {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return (0, vec![]),
        };
        let mut where_sql = String::from("1=1");
        if let Some(id) = list_id {
            where_sql.push_str(&format!(" AND EXISTS(SELECT 1 FROM dc_crm_contact_list x WHERE x.email=c.email AND x.list_id={})", id));
        }
        if let Some(id) = tag_id {
            where_sql.push_str(&format!(" AND EXISTS(SELECT 1 FROM dc_crm_contact_tag x WHERE x.email=c.email AND x.tag_id={})", id));
        }
        let total: i64 = match conn
            .query_first(format!(
                "SELECT COUNT(*) FROM dc_crm_contacts c WHERE {}",
                where_sql
            ))
            .await
        {
            Ok(Some(v)) => v,
            _ => 0,
        };
        let offset = (page.max(1) - 1) * per_page;
        let sql = format!("SELECT email,name,phone,source FROM dc_crm_contacts c WHERE {} ORDER BY email LIMIT {} OFFSET {}", where_sql, per_page, offset);
        match conn.query(sql).await {
            Ok(rows) => (
                total,
                rows.iter()
                    .map(|r| {
                        serde_json::json!({
                            "email": s(r,0), "name": s(r,1), "phone": s(r,2), "source": s(r,3),
                        })
                    })
                    .collect(),
            ),
            Err(_) => (total, vec![]),
        }
    }

    pub async fn crm_contact_put(
        &self,
        email: &str,
        name: &str,
        phone: &str,
        source: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_crm_contacts(email,name,phone,source) VALUES(?,?,?,?) \
             ON DUPLICATE KEY UPDATE name=VALUES(name),phone=VALUES(phone),source=VALUES(source)",
            (email, name, phone, source),
        )
        .await
        .map_err(|e| e.to_string())
    }

    pub async fn crm_contact_del(&self, email: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_crm_contacts WHERE email=?", (email,))
            .await
            .map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_crm_contact_list WHERE email=?", (email,))
            .await
            .map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_crm_contact_tag WHERE email=?", (email,))
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Campaign & Automation (konsep FluentCRM, data lokal) ----
    fn esc_sql(v: &str) -> String {
        v.replace("'", "''")
    }

    pub async fn crm_campaigns(&self) -> Vec<Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query("SELECT id,title,slug,status,subject,pre_header,body,stats,created_at,updated_at FROM dc_crm_campaigns ORDER BY id DESC").await {
            Ok(rows) => rows.iter().map(|r| serde_json::json!({
                "id": i64v(r,0), "title": s(r,1), "slug": s(r,2), "status": s(r,3),
                "subject": s(r,4), "pre_header": s(r,5), "body": s(r,6), "stats": s(r,7),
                "created_at": s(r,8), "updated_at": s(r,9),
            })).collect(),
            Err(_) => vec![],
        }
    }

    pub async fn crm_campaign_get(&self, id: i64) -> Option<Value> {
        let mut conn = self.pool.get_conn().await.ok()?;
        let r: Option<Row> = conn.query_first(format!("SELECT id,title,slug,status,subject,pre_header,body,stats,created_at,updated_at FROM dc_crm_campaigns WHERE id={}", id)).await.ok()?;
        r.map(|r| {
            serde_json::json!({
                "id": i64v(&r,0), "title": s(&r,1), "slug": s(&r,2), "status": s(&r,3),
                "subject": s(&r,4), "pre_header": s(&r,5), "body": s(&r,6), "stats": s(&r,7),
                "created_at": s(&r,8), "updated_at": s(&r,9),
            })
        })
    }

    pub async fn crm_campaign_put(
        &self,
        id: i64,
        title: &str,
        slug: &str,
        status: &str,
        subject: &str,
        pre: &str,
        body: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let e = Self::esc_sql;
        conn.exec_drop(format!("INSERT INTO dc_crm_campaigns(id,title,slug,status,subject,pre_header,body,created_at,updated_at) VALUES({id},'{t}','{sl}','{st}','{su}','{pr}','{bo}',NOW(),NOW()) ON DUPLICATE KEY UPDATE title='{t}',slug='{sl}',status='{st}',subject='{su}',pre_header='{pr}',body='{bo}',updated_at=NOW()",
            id=id, t=e(title), sl=e(slug), st=e(status), su=e(subject), pr=e(pre), bo=e(body)), ()).await.map_err(|e| e.to_string())
    }

    pub async fn crm_campaign_del(&self, id: i64) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_crm_campaigns WHERE id=?", (id,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn crm_automations(&self) -> Vec<Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query("SELECT id,title,trigger_name,status,conditions,settings,subscribers_count,description,source_tag_ids,created_at,updated_at FROM dc_crm_automations ORDER BY id DESC").await {
            Ok(rows) => rows.iter().map(|r| serde_json::json!({
                "id": i64v(r,0), "title": s(r,1), "trigger": s(r,2), "status": s(r,3),
                "conditions": s(r,4), "settings": s(r,5), "subscribers_count": i64v(r,6),
                "description": s(r,7), "source_tag_ids": s(r,8), "created_at": s(r,9), "updated_at": s(r,10),
            })).collect(),
            Err(_) => vec![],
        }
    }

    pub async fn crm_automation_get(&self, id: i64) -> Option<Value> {
        let mut conn = self.pool.get_conn().await.ok()?;
        let r: Option<Row> = conn.query_first(format!("SELECT id,title,trigger_name,status,conditions,settings,subscribers_count,description,source_tag_ids,created_at,updated_at FROM dc_crm_automations WHERE id={}", id)).await.ok()?;
        r.map(|r| serde_json::json!({
            "id": i64v(&r,0), "title": s(&r,1), "trigger": s(&r,2), "status": s(&r,3),
            "conditions": s(&r,4), "settings": s(&r,5), "subscribers_count": i64v(&r,6),
            "description": s(&r,7), "source_tag_ids": s(&r,8), "created_at": s(&r,9), "updated_at": s(&r,10),
        }))
    }

    pub async fn crm_automation_put(
        &self,
        id: i64,
        title: &str,
        status: &str,
        conditions: &str,
        settings: &str,
        subs: i64,
        desc: &str,
        src_ids: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let e = Self::esc_sql;
        conn.exec_drop(format!("INSERT INTO dc_crm_automations(id,title,status,conditions,settings,subscribers_count,description,source_tag_ids,created_at,updated_at) VALUES({id},'{t}','{st}','{co}','{se}',{su},'{de}','{si}',NOW(),NOW()) ON DUPLICATE KEY UPDATE title='{t}',status='{st}',conditions='{co}',settings='{se}',subscribers_count={su},description='{de}',source_tag_ids='{si}',updated_at=NOW()",
            id=id, t=e(title), st=e(status), co=e(conditions), se=e(settings), su=subs, de=e(desc), si=e(src_ids)), ()).await.map_err(|e| e.to_string())
    }

    pub async fn crm_automation_del(&self, id: i64) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop("DELETE FROM dc_crm_automations WHERE id=?", (id,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn automation_steps(&self, automation_id: i64) -> Vec<Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let q = format!("SELECT id,urut,kind,cfg,parent_step_id,branch FROM dc_crm_automation_steps WHERE automation_id={} ORDER BY urut,id", automation_id);
        match conn.query(q).await {
            Ok(rows) => rows
                .into_iter()
                .map(|r: mysql_async::Row| {
                    serde_json::json!({
                        "id": i64v(&r,0), "urut": i64v(&r,1), "kind": s(&r,2), "cfg": s(&r,3),
                        "parent_step_id": i64v(&r,4), "branch": s(&r,5),
                    })
                })
                .collect(),
            Err(_) => vec![],
        }
    }
    pub async fn automation_steps_replace(
        &self,
        automation_id: i64,
        steps: &[Value],
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let mut next: i64 = conn
            .query_first("SELECT COALESCE(MAX(id),0)+1 FROM dc_crm_automation_steps")
            .await
            .ok()
            .flatten()
            .unwrap_or(1);
        // Pertahankan id lama supaya form edit/reorder tidak kehilangan target.
        let existing: Vec<i64> = conn
            .query(format!(
                "SELECT id FROM dc_crm_automation_steps WHERE automation_id={} ORDER BY urut,id",
                automation_id
            ))
            .await
            .ok()
            .map(|rs| {
                rs.into_iter()
                    .map(|r: mysql_async::Row| i64v(&r, 0))
                    .filter(|x| *x > 0)
                    .collect()
            })
            .unwrap_or_default();
        conn.exec_drop(
            format!(
                "DELETE FROM dc_crm_automation_steps WHERE automation_id={}",
                automation_id
            ),
            (),
        )
        .await
        .map_err(|e| e.to_string())?;
        for (i, st) in steps.iter().enumerate() {
            let kind = st["kind"].as_str().unwrap_or("wait");
            let cfg = st["cfg"]
                .as_str()
                .map(|x| x.to_string())
                .unwrap_or_else(|| st["cfg"].to_string());
            let e = Self::esc_sql;
            let id = st["id"]
                .as_i64()
                .or_else(|| existing.get(i).copied())
                .unwrap_or_else(|| {
                    let v = next;
                    next += 1;
                    v
                });
            let parent = st["parent_step_id"].as_i64().unwrap_or(0);
            let branch = st["branch"].as_str().unwrap_or("");
            conn.exec_drop(format!("INSERT INTO dc_crm_automation_steps(id,automation_id,urut,kind,cfg,parent_step_id,branch) VALUES({},{},{},'{}','{}',{},'{}')",
                id, automation_id, i, e(kind), e(&cfg), parent, e(branch)), ()).await.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub async fn smtp_get(&self) -> Option<Value> {
        let mut conn = self.pool.get_conn().await.ok()?;
        let q = "SELECT host,port,user_name,pass_secret,from_addr,secure,updated_at,COALESCE(mode,'smtp') FROM dc_smtp_config WHERE id=1";
        conn.query_first(q).await.ok()?.map(|r: mysql_async::Row| {
            serde_json::json!({
                "host": s(&r,0), "port": i64v(&r,1), "user": s(&r,2), "pass": s(&r,3),
                "from": s(&r,4), "secure": i64v(&r,5), "updated_at": s(&r,6), "mode": s(&r,7),
            })
        })
    }
    pub async fn smtp_put(
        &self,
        host: &str,
        port: i64,
        user: &str,
        pass: &str,
        from: &str,
        secure: i64,
        mode: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let e = Self::esc_sql;
        let pass_sql = if pass.is_empty() {
            "pass_secret".to_string()
        } else {
            format!("'{}'", e(pass))
        };
        let sql = format!("INSERT INTO dc_smtp_config(id,host,port,user_name,pass_secret,from_addr,secure,mode) VALUES(1,'{h}',{p},'{u}',{pa},'{f}',{se},'{m}') ON DUPLICATE KEY UPDATE host='{h}',port={p},user_name='{u}',pass_secret={pa},from_addr='{f}',secure={se},mode='{m}'", h=e(host), p=port, u=e(user), pa=pass_sql, f=e(from), se=secure, m=e(mode));
        conn.exec_drop(sql, ()).await.map_err(|x| x.to_string())
    }

    pub async fn smtp_event_add(
        &self,
        email: &str,
        event: &str,
        email_id: &str,
        subject: &str,
        bounce: &str,
        raw: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let e = Self::esc_sql;
        let sql = format!("INSERT INTO dc_smtp_events(email,event,email_id,subject,bounce,raw) VALUES('{a}','{b}','{c}','{d}','{f}','{g}')",
            a=e(email), b=e(event), c=e(email_id), d=e(subject), f=e(bounce), g=e(raw));
        conn.exec_drop(sql, ()).await.map_err(|x| x.to_string())
    }
    pub async fn smtp_events(&self, limit: i64) -> Vec<Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let q = format!("SELECT email,event,email_id,subject,bounce,received_at FROM dc_smtp_events ORDER BY id DESC LIMIT {}", limit);
        match conn.query(q).await {
            Ok(rs) => rs.iter().map(|r| serde_json::json!({"email":s(r,0),"event":s(r,1),"email_id":s(r,2),"subject":s(r,3),"bounce":s(r,4),"received_at":s(r,5)})).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn campaign_send_log(&self, campaign_id: i64, limit: i64) -> Vec<Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let q = format!("SELECT id,email,status,error,sent_at FROM dc_campaign_sends WHERE campaign_id={campaign_id} ORDER BY id DESC LIMIT {limit}", campaign_id=campaign_id, limit=limit);
        match conn.query(q).await {
            Ok(rs) => rs.iter().map(|r| serde_json::json!({"id": i64v(r,0), "email": s(r,1), "status": s(r,2), "error": s(r,3), "sent_at": s(r,4)})).collect(),
            Err(_) => vec![],
        }
    }
    pub async fn campaign_send_count(&self, since: &str) -> i64 {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return 0,
        };
        let q = format!(
            "SELECT COUNT(*) FROM dc_campaign_sends WHERE status='ok' AND sent_at >= '{since}'",
            since = Self::esc_sql(since)
        );
        match conn.query_first::<i64, _>(q).await {
            Ok(Some(n)) => n,
            _ => 0,
        }
    }
    pub async fn campaign_send_add(
        &self,
        campaign_id: i64,
        email: &str,
        status: &str,
        error: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let e = Self::esc_sql;
        conn.exec_drop(format!("INSERT INTO dc_campaign_sends(campaign_id,email,status,error) VALUES({id},'{em}','{st}','{er}')",
            id=campaign_id, em=e(email), st=e(status), er=e(error)), ()).await.map_err(|x| x.to_string())
    }

    pub async fn crm_allowed_emails(&self) -> Vec<String> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn
            .query("SELECT email FROM dc_allowed_email ORDER BY email")
            .await
        {
            Ok(rows) => rows.into_iter().map(|r| s(&r, 0)).collect(),
            Err(_) => vec![],
        }
    }

    /// Impor kontak massal: upsert contact + pasang list/tag. `dry` = hanya hitung, tidak tulis.
    /// Kembalikan (baris_valid, kontak_baru, kontak_diperbarui, kontak_terlewat).
    pub async fn crm_import(
        &self,
        rows: &[(String, String, String)], // (email, name, phone)
        source: &str,
        list_id: Option<i64>,
        tag_id: Option<i64>,
        dry: bool,
    ) -> Result<(usize, usize, usize, usize), String> {
        if dry {
            return Ok((rows.len(), 0, 0, 0));
        }
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let mut nuovo = 0usize;
        let mut upd = 0usize;
        let mut skip = 0usize;
        for (email, name, phone) in rows {
            let exists: Vec<mysql_async::Value> = conn
                .exec("SELECT email FROM dc_crm_contacts WHERE email=?", (email,))
                .await
                .map_err(|e| e.to_string())?;
            if exists.is_empty() {
                nuovo += 1;
            } else {
                upd += 1;
            }
            conn.exec_drop(
                "INSERT INTO dc_crm_contacts(email,name,phone,source) VALUES(?,?,?,?)
                 ON DUPLICATE KEY UPDATE name=IF(VALUES(name)<>'',VALUES(name),name),
                   phone=IF(VALUES(phone)<>'',VALUES(phone),phone),
                   source=VALUES(source)",
                (email, name, phone, source),
            )
            .await
            .map_err(|e| e.to_string())?;
            if let Some(id) = list_id {
                conn.exec_drop(
                    "INSERT IGNORE INTO dc_crm_contact_list(email,list_id) VALUES(?,?)",
                    (email, id),
                )
                .await
                .map_err(|e| e.to_string())?;
            }
            if let Some(id) = tag_id {
                conn.exec_drop(
                    "INSERT IGNORE INTO dc_crm_contact_tag(email,tag_id) VALUES(?,?)",
                    (email, id),
                )
                .await
                .map_err(|e| e.to_string())?;
            }
        }
        Ok((rows.len(), nuovo, upd, skip))
    }

    /// Pasang satu list/tag ke kontak: act=add|del, kind=list|tag.
    pub async fn crm_link(
        &self,
        email: &str,
        kind: &str,
        id: i64,
        add: bool,
    ) -> Result<(), String> {
        let table = if kind == "tag" {
            "dc_crm_contact_tag"
        } else {
            "dc_crm_contact_list"
        };
        let col = if kind == "tag" { "tag_id" } else { "list_id" };
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        let sql = if add {
            format!("INSERT IGNORE INTO {}(email,{}) VALUES(?,?)", table, col)
        } else {
            format!("DELETE FROM {} WHERE email=? AND {}=?", table, col)
        };
        conn.exec_drop(sql, (email, id))
            .await
            .map_err(|e| e.to_string())
    }

    /// Satu query ambil semua label list & tag tiap kontak (dipakai render).
    pub async fn crm_labels(
        &self,
    ) -> std::collections::HashMap<String, (Vec<String>, Vec<String>)> {
        let mut out: std::collections::HashMap<String, (Vec<String>, Vec<String>)> =
            std::collections::HashMap::new();
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return out,
        };
        if let Ok(rows) = conn.query(
            "SELECT x.email,l.name FROM dc_crm_contact_list x JOIN dc_crm_lists l ON l.id=x.list_id ORDER BY l.name"
        ).await {
            for r in rows { out.entry(s(&r,0)).or_default().0.push(s(&r,1)); }
        }
        if let Ok(rows) = conn.query(
            "SELECT x.email,t.name FROM dc_crm_contact_tag x JOIN dc_crm_tags t ON t.id=x.tag_id ORDER BY t.name"
        ).await {
            for r in rows { out.entry(s(&r,0)).or_default().1.push(s(&r,1)); }
        }
        out
    }

    /// List & tag nama untuk satu email saja.
    pub async fn crm_labels_for(&self, email: &str) -> (Vec<String>, Vec<String>) {
        let mut out = (Vec::new(), Vec::new());
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return out,
        };
        let e = email.replace("'", "''");
        if let Ok(rows) = conn.query(format!(
            "SELECT l.name FROM dc_crm_contact_list x JOIN dc_crm_lists l ON l.id=x.list_id WHERE x.email='{}' ORDER BY l.name", e
        )).await {
            out.0 = rows.iter().map(|r| s(r,0)).collect();
        }
        if let Ok(rows) = conn.query(format!(
            "SELECT t.name FROM dc_crm_contact_tag x JOIN dc_crm_tags t ON t.id=x.tag_id WHERE x.email='{}' ORDER BY t.name", e
        )).await {
            out.1 = rows.iter().map(|r| s(r,0)).collect();
        }
        out
    }

    pub async fn crm_groups(&self, kind: &str) -> Vec<(i64, String, i64)> {
        let (table, count_sql) = if kind == "tag" {
            (
                "dc_crm_tags",
                "SELECT COUNT(*) FROM dc_crm_contact_tag x WHERE x.tag_id=t.id",
            )
        } else {
            (
                "dc_crm_lists",
                "SELECT COUNT(*) FROM dc_crm_contact_list x WHERE x.list_id=t.id",
            )
        };
        let sql = format!(
            "SELECT t.id,t.name,({}) AS n FROM {} t ORDER BY t.name",
            count_sql, table
        );
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        match conn.query(sql).await {
            Ok(rows) => rows
                .iter()
                .map(|r| (i64v(r, 0), s(r, 1), i64v(r, 2)))
                .collect(),
            Err(_) => vec![],
        }
    }

    pub async fn crm_group_add(&self, kind: &str, name: &str) -> Result<(), String> {
        let table = if kind == "tag" {
            "dc_crm_tags"
        } else {
            "dc_crm_lists"
        };
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(format!("INSERT INTO {}(name) VALUES(?)", table), (name,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn crm_group_del(&self, kind: &str, id: i64) -> Result<(), String> {
        let (table, link) = if kind == "tag" {
            ("dc_crm_tags", "dc_crm_contact_tag")
        } else {
            ("dc_crm_lists", "dc_crm_contact_list")
        };
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(format!("DELETE FROM {} WHERE id=?", table), (id,))
            .await
            .map_err(|e| e.to_string())?;
        let col = if kind == "tag" { "tag_id" } else { "list_id" };
        conn.exec_drop(format!("DELETE FROM {} WHERE {}=?", link, col), (id,))
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn lead_save(
        &self,
        name: &str,
        email: &str,
        phone: &str,
        sku: &str,
        source: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(
            "INSERT INTO dc_leads (name,email,phone,product_sku,source) VALUES (?,?,?,?,?)",
            (name, email, phone, sku, source),
        )
        .await
        .map_err(|e| e.to_string())
    }
}

impl Db {
    fn txt(row: &mysql_async::Row, i: usize) -> String {
        row.get::<String, _>(i).unwrap_or_default()
    }

    pub async fn enroll_add(&self, automation_id: i64, email: &str) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(format!(
            "INSERT IGNORE INTO dc_crm_automation_enrollments (automation_id,email,status,step_idx,next_run_at) VALUES({aid},'{em}','active',0,NOW())",
            aid = automation_id, em = email.replace('\'', "''")), ()).await.map_err(|e| e.to_string())
    }

    pub async fn enrollments(&self, automation_id: i64) -> Vec<serde_json::Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let rows: Vec<mysql_async::Row> = conn.query(format!(
            "SELECT id,email,status,step_idx,next_run_at FROM dc_crm_automation_enrollments WHERE automation_id={aid} ORDER BY id DESC LIMIT 100",
            aid = automation_id)).await.unwrap_or_default();
        rows.iter()
            .map(|r| {
                serde_json::json!({
                    "id": i64v(r,0), "email": Self::txt(r,1), "status": Self::txt(r,2),
                    "step_idx": i64v(r,3), "next_run_at": Self::txt(r,4),
                })
            })
            .collect()
    }

    /// Ambil enrollment yang due untuk diproses runner.
    pub async fn enroll_due(&self, limit: i64) -> Vec<serde_json::Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let rows: Vec<mysql_async::Row> = conn.query(format!(
            "SELECT id,automation_id,email,step_idx FROM dc_crm_automation_enrollments WHERE status='active' AND next_run_at<=NOW() ORDER BY next_run_at LIMIT {lim}",
            lim = limit)).await.unwrap_or_default();
        rows.iter().map(|r| serde_json::json!({
            "id": i64v(r,0), "automation_id": i64v(r,1), "email": Self::txt(r,2), "step_idx": i64v(r,3),
        })).collect()
    }

    pub async fn enroll_update(
        &self,
        id: i64,
        step_idx: i64,
        next_run_sql: &str,
        status: &str,
    ) -> Result<(), String> {
        let mut conn = self.pool.get_conn().await.map_err(|e| e.to_string())?;
        conn.exec_drop(format!(
            "UPDATE dc_crm_automation_enrollments SET step_idx={si},next_run_at={nr},status='{st}' WHERE id={id}",
            si = step_idx, nr = next_run_sql, st = status.replace('\'', "''"), id = id), ()).await.map_err(|e| e.to_string())
    }

    pub async fn contact_has_tag(&self, email: &str, tag_id: i64) -> bool {
        if let Ok(mut c) = self.pool.get_conn().await {
            let r: Option<mysql_async::Row> = c
                .query_first(format!(
                    "SELECT 1 FROM dc_crm_contact_tag WHERE email='{}' AND tag_id={}",
                    email.replace('\'', "''"),
                    tag_id
                ))
                .await
                .ok()
                .flatten();
            return r.is_some();
        }
        false
    }

    pub async fn contact_field(&self, email: &str, field: &str) -> String {
        let allowed = ["name", "phone", "source", "email"];
        if !allowed.contains(&field) {
            return String::new();
        }
        if let Ok(mut c) = self.pool.get_conn().await {
            let r: Option<String> = c
                .query_first(format!(
                    "SELECT {} FROM dc_crm_contacts WHERE email='{}'",
                    field,
                    email.replace('\'', "''")
                ))
                .await
                .ok()
                .flatten();
            return r.unwrap_or_default();
        }
        String::new()
    }

    pub async fn run_log(
        &self,
        automation_id: i64,
        email: &str,
        step_idx: i64,
        kind: &str,
        result: &str,
        detail: &str,
    ) {
        if let Ok(mut conn) = self.pool.get_conn().await {
            let _ = conn.exec_drop(format!(
                "INSERT INTO dc_crm_automation_runs (enrollment_id,automation_id,email,step_idx,kind,result,detail) VALUES(0,{aid},'{em}',{si},'{k}','{r}','{d}')",
                aid = automation_id, em = email.replace('\'', "''"), si = step_idx,
                k = kind.replace('\'', "''"), r = result.replace('\'', "''"), d = detail.replace('\'', "''").chars().take(900).collect::<String>()), ()).await;
        }
    }

    pub async fn automation_runs(&self, automation_id: i64, limit: i64) -> Vec<serde_json::Value> {
        let mut conn = match self.pool.get_conn().await {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let rows: Vec<mysql_async::Row> = conn.query(format!(
            "SELECT email,step_idx,kind,result,detail,created_at FROM dc_crm_automation_runs WHERE automation_id={aid} ORDER BY id DESC LIMIT {lim}",
            aid = automation_id, lim = limit)).await.unwrap_or_default();
        rows.iter().map(|r| serde_json::json!({
            "email": Self::txt(r,0), "step_idx": i64v(r,1), "kind": Self::txt(r,2),
            "result": Self::txt(r,3), "detail": Self::txt(r,4), "created_at": Self::txt(r,5),
        })).collect()
    }
}
