//! Axum server — parallel rewrite, tidak menyentuh produksi.
//! Data CSV/JSON dibaca saat startup (read-only). Harga tidak diubah.
//! Auth/progress = DEV-grade (cookie HttpOnly + CSRF, tanpa expiry server-side).
use axum::extract::{Path, Query, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::{Form, Router};
use dc_academy_rust::auth::{hash_password, make_certificate, token_from_query, AuthState};
use dc_academy_rust::course_data::{load_courses, Catalog};
use dc_academy_rust::course_render::{
    admin_progress_page, admin_user_report_page, certificate_page, course_list, course_page,
    lesson_page, login_page, progress_page,
};
use dc_academy_rust::data::{load_insights, load_products};
use dc_academy_rust::db::Db;
use dc_academy_rust::model::Lead;
use dc_academy_rust::render::{enroll_page, not_found, product_page, sanity};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    products: Arc<Vec<dc_academy_rust::model::Product>>,
    insights: Arc<HashMap<String, dc_academy_rust::model::Insight>>,
    catalog: Arc<tokio::sync::RwLock<Catalog>>,
    db: Arc<Db>,
    auth: Arc<AuthState>,
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn index(State(s): State<AppState>, headers: HeaderMap) -> Html<String> {
    let email = session_email(&s, &headers).await;
    let e = if email.is_empty() {
        None
    } else {
        Some(email.as_str())
    };
    let top = s.db.top_courses(10).await;
    Html(dc_academy_rust::render::home_page(&s.products, e, &top))
}

async fn product(State(s): State<AppState>, Path(slug): Path<String>) -> impl IntoResponse {
    match s.products.iter().find(|p| p.slug == slug) {
        Some(p) => {
            let html = product_page(p, s.insights.get(&p.sku));
            match sanity(&html) {
                Ok(()) => Html(html).into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("guard gagal: {e}"),
                )
                    .into_response(),
            }
        }
        None => (StatusCode::NOT_FOUND, Html(not_found())).into_response(),
    }
}

async fn lead(State(_s): State<AppState>, Form(l): Form<Lead>) -> impl IntoResponse {
    if !l.valid() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "data lead tidak valid"})),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(json!({"ok": true, "received": l.name, "sku": l.product_sku})),
    )
        .into_response()
}

// ---- Course & progress ----

async fn courses(State(s): State<AppState>, headers: HeaderMap) -> Html<String> {
    let email = s
        .auth
        .email_of(&headers)
        .await
        .unwrap_or_else(|| "guest".to_string());
    let is_admin = s.auth.is_admin(&headers).await;
    let role = s.auth.role_of(&headers).await.unwrap_or_default();
    let is_internal = role.eq_ignore_ascii_case("internal");
    let assigned: Vec<String> = if email != "guest" && !is_admin {
        s.db.assign_list_active()
            .await
            .into_iter()
            .filter(|(e, _)| e.eq_ignore_ascii_case(&email))
            .map(|(_, s)| s)
            .collect()
    } else {
        vec![]
    };
    let meta = s.db.course_meta_all().await;
    let visible: Vec<_> = s
        .catalog
        .read()
        .await
        .courses
        .iter()
        .filter(|c| {
            let active = meta
                .iter()
                .find(|m| m.0 == c.slug)
                .map(|m| m.3)
                .unwrap_or(true);
            let audience = meta
                .iter()
                .find(|m| m.0 == c.slug)
                .map(|m| m.4.as_str())
                .unwrap_or("Academy");
            // Course Internal hanya untuk admin & internal.
            let audience_ok = is_admin || is_internal || !audience.eq_ignore_ascii_case("internal");
            active
                && audience_ok
                && (is_admin || email == "guest" || assigned.iter().any(|a| a == &c.slug))
        })
        .cloned()
        .collect();
    let v = if email == "guest" {
        serde_json::Value::Null
    } else {
        s.db.progress_get(&email).await
    };
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(course_list(
        &visible,
        s.catalog.read().await.warning.as_deref(),
        Some(&p),
        &email,
        is_admin,
    ))
}

#[derive(Deserialize)]
struct Access {
    /// DEV ONLY: email dikirim plaintext via query. Produksi wajib session cookie.
    email: Option<String>,
}

/// Ambil email dari cookie kalau ada,否则 query (DEV).
async fn who(s: &AppState, headers: &HeaderMap, q: Option<&String>) -> Option<String> {
    // Prioritas: session di DB (dari cookie dc_sid). Query email hanya fallback
    // untuk halaman publik yang tidak butuh identitas.
    if let Some(e) = s.auth.email_of(headers).await {
        return Some(e);
    }
    q.cloned()
}

async fn course_detail(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(access): Query<Access>,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
) -> impl IntoResponse {
    let c = s.catalog.read().await.find(&slug).cloned();
    let Some(c) = c else {
        return (StatusCode::NOT_FOUND, Html(not_found())).into_response();
    };
    let param = c
        .gate
        .as_ref()
        .and_then(|g| g.param.as_deref())
        .unwrap_or("token");
    let token = token_from_query(raw_query.0.as_deref(), param);
    let email = who(&s, &headers, access.email.as_ref()).await;
    if !s
        .auth
        .can_access(&c, email.as_deref(), token.as_deref())
        .await
    {
        return (
            StatusCode::FORBIDDEN,
            Html("<!doctype html><title>Akses ditolak</title><h1>403 — Akses ditolak</h1><p>Link atau akun tidak valid.</p>".to_string()),
        )
            .into_response();
    }
    let v = match email.as_deref() {
        Some(e) => s.db.progress_get(e).await,
        None => serde_json::Value::Null,
    };
    let mut p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    if let Some(e) = email.as_deref() {
        if p.sync_with_course(&c) {
            let data = serde_json::to_value(&p).unwrap();
            let _ = s.db.progress_put(e, &data).await;
        }
    }
    Html(course_page(
        &c,
        &p,
        email.as_deref().unwrap_or("guest"),
        &csrf_of(&headers),
        require_admin(&s, &headers).await,
    ))
    .into_response()
}

async fn enroll(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    match s.products.iter().find(|p| p.slug == slug) {
        Some(p) => {
            let msg = q.get("msg").map(|x| x.as_str());
            match sanity(&enroll_page(p, msg)) {
                Ok(_) => Html(enroll_page(p, msg)).into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("guard gagal: {e}"),
                )
                    .into_response(),
            }
        }
        None => not_found().into_response(),
    }
}

async fn enroll_submit(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Form(l): Form<Lead>,
) -> impl IntoResponse {
    let Some(p) = s.products.iter().find(|x| x.slug == slug).cloned() else {
        return not_found().into_response();
    };
    let lead = Lead {
        product_sku: p.sku.clone(),
        source: "website".into(),
        ..l
    };
    if !lead.valid() {
        return redirect_to(&format!("/daftar/{}?msg=Data%20belum%20lengkap", slug));
    }
    match s
        .db
        .lead_save(
            &lead.name,
            &lead.email,
            &lead.phone,
            &lead.product_sku,
            &lead.source,
        )
        .await
    {
        Ok(_) => redirect_to(&format!(
            "/daftar/{}?msg=Pendaftaran%20diterima.%20Tim%20kami%20akan%20menghubungi%20Anda.",
            slug
        )),
        Err(_) => redirect_to(&format!(
            "/daftar/{}?msg=Gagal%20menyimpan.%20Coba%20lagi.",
            slug
        )),
    }
}

async fn lesson_detail(
    State(s): State<AppState>,
    Path((slug, lid)): Path<(String, String)>,
    Query(access): Query<Access>,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
) -> impl IntoResponse {
    let c = s.catalog.read().await.find(&slug).cloned();
    let Some(c) = c else {
        return (StatusCode::NOT_FOUND, Html("404".to_string())).into_response();
    };
    let param = c
        .gate
        .as_ref()
        .and_then(|g| g.param.as_deref())
        .unwrap_or("token");
    let token = token_from_query(raw_query.0.as_deref(), param);
    let email = who(&s, &headers, access.email.as_ref()).await;
    if !s
        .auth
        .can_access(&c, email.as_deref(), token.as_deref())
        .await
    {
        return (
            StatusCode::FORBIDDEN,
            Html("403 — akses ditolak".to_string()),
        )
            .into_response();
    }
    let Some(l) = c.lesson(&lid) else {
        return (StatusCode::NOT_FOUND, Html("404 — lesson".to_string())).into_response();
    };
    let v = match email.as_deref() {
        Some(e) => s.db.progress_get(e).await,
        None => serde_json::Value::Null,
    };
    let mut p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    if let Some(e) = email.as_deref() {
        if p.sync_with_course(&c) {
            let data = serde_json::to_value(&p).unwrap();
            let _ = s.db.progress_put(e, &data).await;
        }
    }
    Html(lesson_page(
        &c,
        l,
        &p,
        email.as_deref().unwrap_or("guest"),
        &csrf_of(&headers),
        require_admin(&s, &headers).await,
        None,
    ))
    .into_response()
}

/// Satu video per halaman: /courses/{slug}/lessons/{lid}/videos/{vi}
async fn lesson_video(
    State(s): State<AppState>,
    Path((slug, lid, vi)): Path<(String, String, usize)>,
    Query(access): Query<Access>,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
) -> impl IntoResponse {
    let c = s.catalog.read().await.find(&slug).cloned();
    let Some(c) = c else {
        return (StatusCode::NOT_FOUND, Html("404".to_string())).into_response();
    };
    let param = c
        .gate
        .as_ref()
        .and_then(|g| g.param.as_deref())
        .unwrap_or("token");
    let token = token_from_query(raw_query.0.as_deref(), param);
    let email = who(&s, &headers, access.email.as_ref()).await;
    if !s
        .auth
        .can_access(&c, email.as_deref(), token.as_deref())
        .await
    {
        return (
            StatusCode::FORBIDDEN,
            Html("403 — akses ditolak".to_string()),
        )
            .into_response();
    }
    let Some(l) = c.lesson(&lid) else {
        return (StatusCode::NOT_FOUND, Html("404 — lesson".to_string())).into_response();
    };
    if vi >= l.videos.len() {
        return (StatusCode::NOT_FOUND, Html("404 — video".to_string())).into_response();
    }
    let v = match email.as_deref() {
        Some(e) => s.db.progress_get(e).await,
        None => serde_json::Value::Null,
    };
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(lesson_page(
        &c,
        l,
        &p,
        email.as_deref().unwrap_or("guest"),
        &csrf_of(&headers),
        require_admin(&s, &headers).await,
        Some(vi),
    ))
    .into_response()
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
    #[serde(default)]
    next: Option<String>,
}

#[derive(Deserialize)]
struct LoginQuery {
    #[serde(default)]
    next: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

async fn login_get(Query(q): Query<LoginQuery>) -> impl IntoResponse {
    Html(login_page(q.next.as_deref(), q.error.as_deref()))
}

async fn login(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<LoginForm>,
) -> impl IntoResponse {
    let (sid, _role) = match s.auth.login(&f.email, &f.password).await {
        Ok(Some(v)) => v,
        Ok(None) => {
            return (
                StatusCode::SEE_OTHER,
                [(
                    axum::http::header::LOCATION,
                    "/login?error=Email%20atau%20password%20salah".to_string(),
                )],
            )
                .into_response()
        }
        Err(msg) => {
            let enc = urlencode(&msg);
            return (
                StatusCode::SEE_OTHER,
                [(axum::http::header::LOCATION, format!("/login?error={enc}"))],
            )
                .into_response();
        }
    };
    use axum::http::header::SET_COOKIE;
    // Secure hanya saat HTTPS (proxy Cloudflare); local HTTP tetap jalan.
    let secure = is_https(&headers);
    let mut cookies = axum::http::HeaderMap::new();
    let cookie = if secure {
        format!("dc_sid={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400; Secure")
    } else {
        format!("dc_sid={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400")
    };
    cookies.append(SET_COOKIE, cookie.parse().unwrap());
    // sid juga tersedia untuk form CSRF via halaman (bukan cookie) — form
    // mengambilnya dari render server, lihat csrf_of().
    let next = f
        .next
        .filter(|n| n.starts_with('/') && !n.starts_with("//"))
        .unwrap_or_else(|| "/courses".into());
    (
        StatusCode::SEE_OTHER,
        cookies,
        [(axum::http::header::LOCATION, next)],
    )
        .into_response()
}

fn csrf_of(headers: &HeaderMap) -> String {
    headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|c| c.split(';').find_map(|p| p.trim().strip_prefix("dc_sid=")))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct CompleteForm {
    email: String,
    lesson_id: String,
    csrf: String,
}

async fn complete(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Form(f): Form<CompleteForm>,
) -> impl IntoResponse {
    let course = s.catalog.read().await.find(&slug).cloned();
    let Some(course) = course else {
        return (StatusCode::NOT_FOUND, Json(json!({"ok": false}))).into_response();
    };
    if !s.auth.csrf_ok(&headers, &f.csrf).await {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"ok": false, "error": "CSRF"})),
        )
            .into_response();
    }
    if course.lesson(&f.lesson_id).is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "lesson tidak dikenal"})),
        )
            .into_response();
    }
    let v = s.db.progress_get(&f.email).await;
    let mut p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    let synced = p.sync_with_course(&course);
    let changed = p.complete(&f.lesson_id) || synced;
    if p.eligible_certificate(&course) && p.certificate.is_none() {
        p.certificate = Some(make_certificate(&course, &f.email));
    }
    if !changed && p.certificate.is_none() {
        return (StatusCode::OK, Json(json!({"ok": true, "already": true}))).into_response();
    }
    let data = serde_json::to_value(&p).unwrap();
    if let Err(e) = s.db.progress_put(&f.email, &data).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"ok": false, "error": e})),
        )
            .into_response();
    }
    if let Some(cert) = &p.certificate {
        let _ =
            s.db.cert_put(&cert.code, &f.email, &course.slug, cert.issued_at as i64)
                .await;
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "percent": p.percent(&course),
            "done": p.is_done(&course),
            "certificate": p.certificate
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct QuizForm {
    email: String,
    lesson_id: String,
    #[serde(default)]
    video_idx: Option<usize>, // Some(i) => kuis melekat pada video ke-i
    answers: String, // "0,1,2"
    csrf: String,
}

async fn quiz(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Form(f): Form<QuizForm>,
) -> impl IntoResponse {
    let course = s.catalog.read().await.find(&slug).cloned();
    let Some(course) = course else {
        return (StatusCode::NOT_FOUND, Json(json!({"ok": false}))).into_response();
    };
    if !s.auth.csrf_ok(&headers, &f.csrf).await {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"ok": false, "error": "CSRF"})),
        )
            .into_response();
    }
    let Some(lesson) = course.lesson(&f.lesson_id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "lesson tidak dikenal"})),
        )
            .into_response();
    };
    // Pilih kuis: per-video (video_idx) bila ada, else kuis lesson mandiri.
    let (q, score_key): (&dc_academy_rust::course::Quiz, String) = if let Some(i) = f.video_idx {
        match lesson.videos.get(i).and_then(|v| v.quiz.as_ref()) {
            Some(q) => (q, format!("{}#{}", f.lesson_id, i)),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"ok": false, "error": "video tidak punya kuis"})),
                )
                    .into_response()
            }
        }
    } else if let Some(q) = lesson.quiz.as_ref() {
        (q, f.lesson_id.clone())
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "lesson bukan quiz"})),
        )
            .into_response();
    };
    let picks: Vec<usize> = f
        .answers
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    if picks.len() != q.questions.len() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "jumlah jawaban tidak sesuai"})),
        )
            .into_response();
    }
    let correct = q
        .questions
        .iter()
        .zip(picks.iter())
        .filter(|(qq, p)| **p == qq.correct)
        .count();
    let score = ((correct as f64 / q.questions.len() as f64) * 100.0).round() as u8;
    let v = s.db.progress_get(&f.email).await;
    let mut p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    p.sync_with_course(&course);
    p.record_quiz(&score_key, score);
    if f.video_idx.is_none() {
        p.complete(&f.lesson_id);
    }
    if p.eligible_certificate(&course) && p.certificate.is_none() {
        p.certificate = Some(make_certificate(&course, &f.email));
    }
    let data = serde_json::to_value(&p).unwrap();
    if let Err(e) = s.db.progress_put(&f.email, &data).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"ok": false, "error": e})),
        )
            .into_response();
    }
    if let Some(cert) = &p.certificate {
        let _ =
            s.db.cert_put(&cert.code, &f.email, &course.slug, cert.issued_at as i64)
                .await;
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true, "score": score, "passed": score >= q.pass_score,
            "certificate": p.certificate
        })),
    )
        .into_response()
}

async fn certificate(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(access): Query<Access>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let c = s.catalog.read().await.find(&slug).cloned();
    let Some(c) = c else {
        return (StatusCode::NOT_FOUND, Json(json!({"ok": false}))).into_response();
    };
    let email = who(&s, &headers, access.email.as_ref()).await;
    let Some(email) = email else {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"ok": false, "error": "login dulu"})),
        )
            .into_response();
    };
    let mut p: dc_academy_rust::course::Progress =
        serde_json::from_value(s.db.progress_get(&email).await).unwrap_or_default();
    // Cabut sertifikat lama bila course berubah (video baru ditambahkan/diubah).
    let synced = p.sync_with_course(&c);
    let mut cert_value = s.db.cert_get(&email, &c.slug).await;
    // Sertifikat dari DB lama tidak punya course_fp -> anggap tidak valid
    // bila isi course sudah berubah dari saat sertifikat diterbitkan.
    if let Some(v) = &cert_value {
        let fp = v
            .get("course_fp")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if fp != c.fingerprint() || !p.eligible_certificate(&c) {
            cert_value = None;
        }
    }
    let cert = match cert_value {
        Some(v) => Some(v),
        None if p.eligible_certificate(&c) => {
            let cert = make_certificate(&c, &email);
            let _ =
                s.db.cert_put(&cert.code, &email, &c.slug, cert.issued_at as i64)
                    .await;
            p.certificate = Some(cert.clone());
            Some(serde_json::to_value(&cert).unwrap())
        }
        None => {
            p.certificate = None;
            None
        }
    };
    if synced || p.certificate.is_none() {
        let data = serde_json::to_value(&p).unwrap();
        let _ = s.db.progress_put(&email, &data).await;
    }
    match cert {
        Some(v) => {
            let cert: dc_academy_rust::course::Certificate =
                serde_json::from_value(v).unwrap_or_else(|_| make_certificate(&c, &email));
            Html(certificate_page(
                &cert,
                &c.title,
                Some(&email),
                require_admin(&s, &headers).await,
            ))
            .into_response()
        }
        None => (
            StatusCode::FORBIDDEN,
            Html("Selesaikan semua lesson dulu untuk mendapat sertifikat.".to_string()),
        )
            .into_response(),
    }
}

fn admin_deny() -> axum::response::Response {
    (StatusCode::FORBIDDEN, Html("403 — admin only".to_string())).into_response()
}

async fn logout(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let sid = csrf_of(&headers);
    if !sid.is_empty() {
        s.db.session_delete(&sid).await;
    }
    let mut h = axum::http::HeaderMap::new();
    h.insert(axum::http::header::LOCATION, "/".parse().unwrap());
    h.insert(
        axum::http::header::SET_COOKIE,
        "dc_sid=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"
            .parse()
            .unwrap(),
    );
    (StatusCode::SEE_OTHER, h, "")
}

async fn settings_get(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let email = session_email(&s, &headers).await;
    if email == "guest" || email.is_empty() {
        return redirect_to("/login");
    }
    let csrf = csrf_of(&headers);
    let body = format!(
        r##"<div class=sec><div class=sec-h><h2>Pengaturan — Ganti Password</h2><span class=see>{email}</span></div>
<form method=post action="/settings/password">
<input type=hidden name=csrf value="{csrf}">
<p><label>Password saat ini<br><input type=password name=old required style="width:100%;box-sizing:border-box"></label></p>
<p><label>Password baru (minimal 8 karakter)<br><input type=password name=newpwd minlength=8 required style="width:100%;box-sizing:border-box"></label></p>
<p><label>Ulangi password baru<br><input type=password name=confirm required style="width:100%;box-sizing:border-box"></label></p>
<p><button class=btn type=submit>Simpan Password</button></p>
</form></div>"##,
        email = email,
        csrf = csrf
    );
    Html(dc_academy_rust::course_render::render_shell(
        "Pengaturan",
        &body,
        Some(&email),
        require_admin(&s, &headers).await,
    ))
    .into_response()
}

async fn settings_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    let email = session_email(&s, &headers).await;
    if email == "guest" || email.is_empty() {
        return redirect_to("/login");
    }
    let csrf = csrf_of(&headers);
    if f.get("csrf").map(|x| x.as_str()) != Some(csrf.as_str()) {
        return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
    }
    let old = f.get("old").cloned().unwrap_or_default();
    let np = f.get("newpwd").cloned().unwrap_or_default();
    let cf = f.get("confirm").cloned().unwrap_or_default();
    if np.len() < 8 || np != cf {
        return redirect_to("/settings?msg=Password%20baru%20tidak%20valid");
    }
    // verifikasi password lama
    if !s.auth.verify_password(&email, &old).await {
        return redirect_to("/settings?msg=Password%20lama%20salah");
    }
    let hash = match hash_password(&np) {
        Ok(h) => h,
        Err(_) => return redirect_to("/settings?msg=Gagal%20hash"),
    };
    let (_, role, active) = match s.db.user_get(&email).await {
        Some(u) => u,
        None => return redirect_to("/settings?msg=User%20tidak%20ditemukan"),
    };
    match s.db.user_put(&email, &hash, &role, active).await {
        Ok(_) => redirect_to("/settings?msg=Password%20berhasil%20diubah"),
        Err(_) => redirect_to("/settings?msg=Gagal%20simpan"),
    }
}

fn is_https(headers: &HeaderMap) -> bool {
    // Cloudflare mengirim X-Forwarded-Proto: https
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("https"))
        .unwrap_or(false)
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn redirect_to(path: &str) -> axum::response::Response {
    let mut h = axum::http::HeaderMap::new();
    h.insert(axum::http::header::LOCATION, path.parse().unwrap());
    (StatusCode::SEE_OTHER, h, "").into_response()
}

async fn session_email(s: &AppState, headers: &HeaderMap) -> String {
    let sid = csrf_of(headers);
    s.db.session_email(&sid).await.unwrap_or_default()
}
async fn require_admin(s: &AppState, headers: &HeaderMap) -> bool {
    s.auth.is_admin(headers).await
}

/// Semua skor quiz dari semua user (import WP + hasil kuis Rust).
async fn admin_quiz_scores(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let cat = s.catalog.read().await;
    // index lesson_id -> (slug course, judul course, judul quiz)
    let mut idx: std::collections::HashMap<String, (String, String, String)> =
        std::collections::HashMap::new();
    for c in &cat.courses {
        for l in &c.lessons {
            if l.quiz.is_some() {
                idx.insert(
                    l.id.clone(),
                    (c.slug.clone(), c.title.clone(), l.title.clone()),
                );
            }
            for (i, v) in l.videos.iter().enumerate() {
                if v.quiz.is_some() {
                    idx.insert(
                        format!("{}#{}", l.id, i),
                        (
                            c.slug.clone(),
                            c.title.clone(),
                            format!("{} (Kuis Video)", v.title),
                        ),
                    );
                }
            }
        }
    }
    let mut rows: Vec<(String, String, String, u8, String, String)> = Vec::new();
    for (em, data) in s.db.progress_all().await {
        if let Some(obj) = data.get("quiz_scores").and_then(|v| v.as_object()) {
            for (lid, val) in obj {
                if let Some(score) = val.as_u64() {
                    let (slug, ctitle, qtitle) = idx.get(lid).cloned().unwrap_or_else(|| {
                        (
                            String::new(),
                            "(course tidak ditemukan)".into(),
                            lid.clone(),
                        )
                    });
                    rows.push((em.clone(), slug, lid.clone(), score as u8, qtitle, ctitle));
                }
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
    Html(dc_academy_rust::admin_render::quiz_scores_page(
        &rows,
        &session_email(&s, &headers).await,
    ))
    .into_response()
}

async fn admin_dashboard(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let rows = s.db.progress_all().await;
    let watch = s.db.watch_all().await;
    let email = s
        .auth
        .email_of(&headers)
        .await
        .unwrap_or_else(|| "admin".into());
    Html(dc_academy_rust::course_render::admin_page(
        &email,
        &rows,
        &s.catalog.read().await.courses,
        &watch,
    ))
    .into_response()
}

async fn admin_users(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    Html(dc_academy_rust::admin_render::users_page(
        &s.db.user_list().await,
        q.get("msg").map(|x| x.as_str()),
        &session_email(&s, &headers).await,
    ))
    .into_response()
}
async fn admin_user_new(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    Html(dc_academy_rust::admin_render::user_edit(
        "", "user", true, true,
    ))
    .into_response()
}
async fn admin_user_edit(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = q.get("email").cloned().unwrap_or_default();
    let (_, role, active) =
        s.db.user_get(&email)
            .await
            .unwrap_or_else(|| (String::new(), "user".into(), true));
    Html(dc_academy_rust::admin_render::user_edit(
        &email, &role, active, false,
    ))
    .into_response()
}
async fn admin_user_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = f.get("email").cloned().unwrap_or_default().to_lowercase();
    if !email.contains('@') || email.len() > 200 {
        return (StatusCode::BAD_REQUEST, Html("email invalid".to_string())).into_response();
    }
    let role = match f.get("role").map(|r| r.as_str()) {
        Some("admin") => "admin",
        Some("internal") => "internal",
        _ => "user",
    };
    let active = f.get("active").is_some();
    let hash = match f.get("password") {
        Some(p) if !p.is_empty() => match dc_academy_rust::auth::hash_password(p) {
            Ok(h) => h,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Html("hash error".to_string()),
                )
                    .into_response()
            }
        },
        _ => String::new(),
    };
    // user baru wajib password
    if hash.is_empty() && s.db.user_get(&email).await.is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Html("password wajib untuk user baru".to_string()),
        )
            .into_response();
    }
    match s.db.user_put(&email, &hash, role, active).await {
        Ok(_) => (
            StatusCode::SEE_OTHER,
            [(axum::http::header::LOCATION, "/admin".to_string())],
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Html(e)).into_response(),
    }
}
async fn admin_user_delete(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = f.get("email").cloned().unwrap_or_default();
    match s.db.user_del(&email).await {
        Ok(_) => (
            StatusCode::SEE_OTHER,
            [(axum::http::header::LOCATION, "/admin".to_string())],
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Html(e)).into_response(),
    }
}

async fn admin_courses(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    Html(dc_academy_rust::admin_render::courses_page(
        &s.db.course_meta_all().await,
        &s.db.assign_list().await,
        q.get("msg").map(|x| x.as_str()),
        &session_email(&s, &headers).await,
    ))
    .into_response()
}
async fn admin_course_edit(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = q.get("slug").cloned().unwrap_or_default();
    let meta =
        s.db.course_meta_all()
            .await
            .into_iter()
            .find(|c| c.0 == slug)
            .unwrap_or_else(|| {
                (
                    slug.clone(),
                    slug.clone(),
                    String::new(),
                    true,
                    "Academy".into(),
                )
            });
    Html(dc_academy_rust::admin_render::course_edit(
        &meta.0,
        &meta.1,
        meta.3,
        &meta.4,
        &session_email(&s, &headers).await,
    ))
    .into_response()
}
async fn admin_course_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = f.get("slug").cloned().unwrap_or_default();
    let title = f.get("title").cloned().unwrap_or_default();
    let active = f.get("active").is_some();
    let audience = f
        .get("audience")
        .cloned()
        .unwrap_or_else(|| "Academy".into());
    let _ = s.db.course_untombstone(&slug).await;
    match s
        .db
        .course_meta_put_audience(&slug, &title, active, &audience)
        .await
    {
        Ok(_) => {
            if let Some(c) = s
                .catalog
                .write()
                .await
                .courses
                .iter_mut()
                .find(|c| c.slug == slug)
            {
                c.title = title.clone();
            }
            redirect_to("/admin/courses?msg=Course%20disimpan")
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Html(e)).into_response(),
    }
}
async fn admin_course_delete(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = f.get("slug").cloned().unwrap_or_default();
    let _ = s.db.course_override_del(&slug).await;
    let _ = s.db.course_meta_del(&slug).await;
    if !slug.is_empty() {
        let _ = s.db.course_tombstone(&slug).await;
    }
    s.catalog.write().await.courses.retain(|x| x.slug != slug);
    redirect_to("/admin/courses?msg=Course%20dihapus")
}
async fn admin_assign(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = q.get("slug").cloned().unwrap_or_default();
    let assigned: Vec<String> =
        s.db.assign_list()
            .await
            .into_iter()
            .filter(|(_, s)| s == &slug)
            .map(|(e, _)| e)
            .collect();
    Html(dc_academy_rust::admin_render::assign_page(
        &slug,
        &s.db.user_list().await,
        &assigned,
    ))
    .into_response()
}
#[derive(Deserialize)]
struct AssignForm {
    slug: String,
    #[serde(default, deserialize_with = "one_or_many")]
    email: Vec<String>,
}
// helper: terima satu atau banyak nilai `email`
fn one_or_many<'de, D>(d: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum E {
        One(String),
        Many(Vec<String>),
    }
    Ok(match E::deserialize(d)? {
        E::One(s) => vec![s],
        E::Many(v) => v,
    })
}
async fn admin_assign_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<AssignForm>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = f.slug.clone();
    if slug.is_empty() {
        return (StatusCode::BAD_REQUEST, Html("slug kosong".to_string())).into_response();
    }
    s.db.course_meta_put(&slug, &slug, true).await.ok();
    let wanted: Vec<String> = f.email.iter().map(|s| s.to_lowercase()).collect();
    let current: Vec<String> =
        s.db.assign_list()
            .await
            .into_iter()
            .filter(|(_, s)| s == &slug)
            .map(|(e, _)| e)
            .collect();
    for e in current.iter().filter(|e| !wanted.contains(e)) {
        s.db.assign_del(e, &slug).await.ok();
    }
    for e in &wanted {
        s.db.assign_add(e, &slug, None).await.ok();
    }
    (
        StatusCode::SEE_OTHER,
        [(axum::http::header::LOCATION, "/admin/courses".to_string())],
    )
        .into_response()
}

#[derive(Deserialize)]
struct WatchForm {
    email: String,
    video_id: String,
    csrf: String,
    seconds: i32,
}

/// Minggu ISO (Senin) dalam UTC, format YYYY-MM-DD.
fn iso_week() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86400;
    let weekday = ((days + 3) % 7) as i64; // 0 = Senin
    let monday = (days as i64 - weekday) as u64;
    // konversi hari → tanggal sipil (Howard Hinnant)
    let z = monday as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    format!("{:04}-{:02}-{:02}", y + if m <= 2 { 1 } else { 0 }, m, d)
}

async fn admin_durasi(State(s): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let rows = s.db.progress_all().await;
    let watch = s.db.watch_all().await;
    let email = s
        .auth
        .email_of(&headers)
        .await
        .unwrap_or_else(|| "admin".into());
    Html(dc_academy_rust::course_render::admin_page(
        &email,
        &rows,
        &s.catalog.read().await.courses,
        &watch,
    ))
    .into_response()
}

/// Tabel progres seluruh peserta dengan filter email + course.
async fn admin_progress(
    State(s): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    // Parse manual: serde_urlencoded gagal kalau multi-select cuma kirim 1 nilai (string, bukan sequence).
    let mut fe: Vec<String> = Vec::new();
    let mut fs: Vec<String> = Vec::new();
    if let Some(ref q) = raw {
        for (k, v) in form_urlencoded::parse(q.as_bytes()) {
            if !v.is_empty() {
                if k == "emails[]" {
                    fe.push(v.into_owned());
                } else if k == "courses[]" {
                    fs.push(v.into_owned());
                }
            }
        }
    }
    Html(admin_progress_page(
        &session_email(&s, &headers).await,
        &s.db.progress_all().await,
        &s.catalog.read().await.courses,
        &fe,
        &fs,
    ))
    .into_response()
}

/// Laporan 1 user: durasi + progress per video pada course yang diaksesnya.
async fn admin_user_report(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = session_email(&s, &headers).await;
    let user = q.get("user").cloned().unwrap_or_default();
    let course = q.get("course").cloned().unwrap_or_default();
    let progress: dc_academy_rust::course::Progress = if user.is_empty() {
        Default::default()
    } else {
        serde_json::from_value(s.db.progress_get(&user).await).unwrap_or_default()
    };
    let watch: Vec<_> = if user.is_empty() {
        vec![]
    } else {
        s.db.watch_all()
            .await
            .into_iter()
            .filter(|(e, _, _, _)| e.eq_ignore_ascii_case(&user))
            .collect()
    };
    let assigned: Vec<String> = if user.is_empty() {
        vec![]
    } else {
        s.db.assign_list()
            .await
            .into_iter()
            .filter(|(e, _)| e.eq_ignore_ascii_case(&user))
            .map(|(_, slug)| slug)
            .collect()
    };
    Html(admin_user_report_page(
        &email,
        &user,
        &s.db.user_list().await,
        &s.catalog.read().await.courses,
        &assigned,
        &course,
        &progress,
        &watch,
    ))
    .into_response()
}

async fn watch(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<WatchForm>,
) -> impl IntoResponse {
    let Some(session_email) = s.auth.email_of(&headers).await else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if !session_email.eq_ignore_ascii_case(&f.email) || !s.auth.csrf_ok(&headers, &f.csrf).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    if f.video_id.is_empty()
        || f.video_id.len() > 32
        || !f
            .video_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match s
        .db
        .watch_add(&session_email, &f.video_id, &iso_week(), f.seconds)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn progress_json(
    State(s): State<AppState>,
    Query(access): Query<Access>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let email = match who(&s, &headers, access.email.as_ref()).await {
        Some(e) => e,
        None => return redirect_to("/login"),
    };
    let assigned: Vec<String> =
        s.db.assign_list_active()
            .await
            .into_iter()
            .filter(|(e, _)| e == &email)
            .map(|(_, sl)| sl)
            .collect();
    let is_admin = require_admin(&s, &headers).await;
    let my_courses: Vec<_> = s
        .catalog
        .read()
        .await
        .courses
        .iter()
        .filter(|c| is_admin || assigned.iter().any(|a| a == &c.slug))
        .cloned()
        .collect();
    let v = s.db.progress_get(&email).await;
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(progress_page(&my_courses, &p, &email, is_admin)).into_response()
}

async fn admin_content(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let overridden: Vec<String> =
        s.db.course_override_all()
            .await
            .into_iter()
            .map(|x| x.0)
            .collect();
    Html(dc_academy_rust::admin_render::content_list_page(
        &s.catalog.read().await.courses,
        &overridden,
        &session_email(&s, &headers).await,
        q.get("msg").map(|x| x.as_str()),
    ))
    .into_response()
}

async fn admin_content_edit(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = q.get("slug").cloned().unwrap_or_default();
    let (title, sku, lessons_json, is_new) = if slug.is_empty() {
        (String::new(), String::new(), String::new(), true)
    } else if let Some(o) = s.db.course_override_get(&slug).await {
        (o.1, o.2, o.3, false)
    } else if let Some(c) = s.catalog.read().await.find(&slug) {
        let j = serde_json::to_string(&c.lessons).unwrap_or_else(|_| "[]".into());
        (c.title.clone(), c.sku.clone(), j, false)
    } else {
        (String::new(), String::new(), String::new(), true)
    };
    Html(dc_academy_rust::admin_render::content_edit_page(
        &slug,
        &title,
        &sku,
        &lessons_json,
        is_new,
        &session_email(&s, &headers).await,
    ))
    .into_response()
}

async fn admin_content_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = f
        .get("slug")
        .cloned()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let title = f
        .get("title")
        .cloned()
        .unwrap_or_default()
        .trim()
        .to_string();
    let sku = f.get("sku").cloned().unwrap_or_default().trim().to_string();
    let lessons_json = f.get("lessons_json").cloned().unwrap_or_default();
    let active = f.get("active").is_some();
    if slug.is_empty() || title.is_empty() {
        return redirect_to("/admin/content?msg=Slug%20dan%20judul%20wajib");
    }
    let parsed: Result<Vec<dc_academy_rust::course::Lesson>, _> =
        serde_json::from_str(&lessons_json);
    if let Err(e) = parsed {
        return redirect_to(&format!("/admin/content?msg=JSON%20invalid%3A%20{}", e));
    }
    let _ = s.db.course_untombstone(&slug).await;
    match s
        .db
        .course_override_put(&slug, &title, &sku, &lessons_json, active)
        .await
    {
        Ok(_) => {
            // course meta juga ikut, supaya assignment & daftar course konsisten
            let _ = s.db.course_meta_put(&slug, &title, active).await;
            {
                let mut cat = s.catalog.write().await;
                let lessons: Vec<dc_academy_rust::course::Lesson> =
                    serde_json::from_str(&lessons_json).unwrap_or_default();
                let gate = cat
                    .courses
                    .iter()
                    .find(|x| x.slug == slug)
                    .and_then(|x| x.gate.clone());
                let nc = dc_academy_rust::course::Course {
                    slug: slug.clone(),
                    title: title.clone(),
                    sku: sku.clone(),
                    gate,
                    lessons,
                };
                if let Some(pos) = cat.courses.iter().position(|x| x.slug == slug) {
                    cat.courses[pos] = nc;
                } else {
                    cat.courses.push(nc);
                }
            }
            redirect_to("/admin/content?msg=Course%20berhasil%20disimpan")
        }
        Err(_) => redirect_to("/admin/content?msg=Gagal%20simpan%20course"),
    }
}

async fn admin_content_delete(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let slug = f.get("slug").cloned().unwrap_or_default();
    let _ = s.db.course_override_del(&slug).await;
    let _ = s.db.course_meta_del(&slug).await;
    if !slug.is_empty() {
        let _ = s.db.course_tombstone(&slug).await;
    }
    s.catalog.write().await.courses.retain(|x| x.slug != slug);
    redirect_to("/admin/content?msg=Course%20dihapus")
}

async fn admin_access(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = q.get("email").cloned().unwrap_or_default().to_lowercase();
    if email.is_empty() {
        return redirect_to("/admin/users");
    }
    let assigned = s.db.assign_detail_all().await
            .into_iter()
            .filter(|(e, _, _, _, _)| e == &email)
            .collect::<Vec<_>>();
    let courses: Vec<dc_academy_rust::course::Course> = s.catalog.read().await.courses.clone();
    Html(dc_academy_rust::admin_render::access_page(
        &email,
        &courses,
        &assigned,
        &session_email(&s, &headers).await,
    ))
    .into_response()
}

async fn admin_access_save(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = f.get("email").cloned().unwrap_or_default().to_lowercase();
    let slug = f.get("slug").cloned().unwrap_or_default();
    let act = f.get("act").cloned().unwrap_or_default();
    let duration = f.get("duration").and_then(|d| d.parse::<i16>().ok()).filter(|m| [1,3,6,12].contains(m));
    if email.is_empty() || slug.is_empty() {
        return redirect_to("/admin/users");
    }
    let res = if act == "del" {
        s.db.assign_del(&email, &slug).await
    } else {
        s.db.assign_add(&email, &slug, duration).await
    };
    let msg = if res.is_ok() {
        "akses%20berhasil%20diubah"
    } else {
        "gagal%20ubah%20akses"
    };
    redirect_to(&format!("/admin/access?email={}&msg={}", email, msg))
}

// ---- CRM Email: impor kontak dari CSV lokal (whitelist) ----
fn crm_csv_files() -> Vec<(String, String)> {
    let base = std::path::Path::new("/home/ubuntu/dconsulting/data/audience_csv");
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(base) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("csv") {
                let name = p
                    .file_name()
                    .and_then(|x| x.to_str())
                    .unwrap_or("")
                    .to_string();
                if name.starts_with('.') {
                    continue;
                }
                let rel = format!("audience_csv/{}", name);
                out.push((rel, name));
            }
        }
    }
    out.sort();
    out.push((
        "__allowed_email".into(),
        "dc_allowed_email (tabel lokal, 156 email)".into(),
    ));
    out
}

fn crm_csv_path(src: &str) -> Option<std::path::PathBuf> {
    if src == "__allowed_email" {
        return None;
    }
    // whitelist ketat: hanya audience_csv/<nama>.csv, tanpa path traversal
    let name = src.strip_prefix("audience_csv/")?;
    if name.is_empty() || name.contains('/') || name.contains('\\') || !name.ends_with(".csv") {
        return None;
    }
    let p = std::path::Path::new("/home/ubuntu/dconsulting/data/audience_csv").join(name);
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

/// Baca kontak dari sumber. Kembalikan (baris, valid, skip, contoh_email, rows_untuk_db).
async fn crm_read_source(
    s: &AppState,
    src: &str,
) -> (
    usize,
    usize,
    usize,
    Vec<String>,
    Vec<(String, String, String)>,
) {
    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut skip = 0usize;
    let mut total = 0usize;
    let mut add = |email: &str, name: &str, phone: &str, total: &mut usize, skip: &mut usize| {
        *total += 1;
        let e = email.trim().to_lowercase();
        if e.is_empty()
            || !e.contains('@')
            || e.len() > 250
            || e.contains(char::is_whitespace)
            || !seen.insert(e.clone())
        {
            *skip += 1;
            return;
        }
        rows.push((e, name.trim().to_string(), phone.trim().to_string()));
    };
    if src == "__allowed_email" {
        let emails = s.db.crm_allowed_emails().await;
        for e in emails {
            add(&e, "", "", &mut total, &mut skip);
        }
    } else if let Some(path) = crm_csv_path(src) {
        if let Ok(mut rdr) = csv::Reader::from_path(&path) {
            for rec in rdr.records().flatten() {
                let email = rec.get(0).unwrap_or("");
                let phone = rec.get(1).unwrap_or("");
                add(email, "", phone, &mut total, &mut skip);
            }
        }
    }
    let valid = rows.len();
    let sample = rows.iter().take(5).map(|r| r.0.clone()).collect();
    (total, valid, skip, sample, rows)
}

async fn admin_crm_import(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let get = |k: &str| q.get(k).cloned().unwrap_or_default().trim().to_string();
    let src = get("src");
    let files = crm_csv_files();
    if src.is_empty() || (src != "__allowed_email" && crm_csv_path(&src).is_none()) {
        let preview: dc_academy_rust::admin_render::CrmImportPreview = (0, 0, 0, vec![]);
        return Html(dc_academy_rust::admin_render::crm_import_page(
            &files,
            "",
            &s.db.crm_groups("list").await,
            &s.db.crm_groups("tag").await,
            Some(&preview),
            0,
            0,
            Some("pilih file CSV dulu"),
            &session_email(&s, &headers).await,
        ))
        .into_response();
    }
    let (total, valid, skip, sample, _) = crm_read_source(&s, &src).await;
    let preview = (total, valid, skip, sample);
    let sel_list = get("list_id").parse::<i64>().unwrap_or(0);
    let sel_tag = get("tag_id").parse::<i64>().unwrap_or(0);
    Html(dc_academy_rust::admin_render::crm_import_page(
        &files,
        &src,
        &s.db.crm_groups("list").await,
        &s.db.crm_groups("tag").await,
        Some(&preview),
        sel_list,
        sel_tag,
        None,
        &session_email(&s, &headers).await,
    ))
    .into_response()
}

async fn admin_crm_import_run(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
    let src = get("src");
    if src != "__allowed_email" && crm_csv_path(&src).is_none() {
        return redirect_to("/admin/crm/import?msg=sumber%20tidak%20diizinkan");
    }
    let dry = get("dry") == "1";
    let (_, _, _, _, rows) = crm_read_source(&s, &src).await;
    let list_id = get("list_id").parse::<i64>().ok().filter(|x| *x > 0);
    let tag_id = get("tag_id").parse::<i64>().ok().filter(|x| *x > 0);
    let source_label = if src == "__allowed_email" {
        "allowed_email".to_string()
    } else {
        src.trim_start_matches("audience_csv/")
            .trim_end_matches(".csv")
            .to_lowercase()
    };
    match s
        .db
        .crm_import(&rows, &source_label, list_id, tag_id, dry)
        .await
    {
        Ok((n, baru, upd, _)) => {
            let m = if dry {
                format!("dry run: {} valid ({} baru, {} update)", n, baru, upd)
            } else {
                format!("impor {} kontak ({} baru, {} update)", n, baru, upd)
            };
            redirect_to(&format!("/admin/crm/import?msg={}", urlencode(&m)))
        }
        Err(e) => redirect_to(&format!("/admin/crm/import?msg={}", urlencode(&e))),
    }
}

// ---- CRM Email (admin): kontak + list/tag. Tidak mengirim email. ----
async fn admin_crm(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let filter = q.get("filter").cloned().unwrap_or_default();
    let (list_id, tag_id) = if let Some(v) = filter.strip_prefix("l:") {
        (v.parse::<i64>().ok(), None)
    } else if let Some(v) = filter.strip_prefix("t:") {
        (None, v.parse::<i64>().ok())
    } else {
        (None, None)
    };
    let page = q
        .get("page")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1)
        .max(1);
    let per_page = 50i64;
    let (total, contacts) = s.db.crm_contacts(list_id, tag_id, page, per_page).await;
    let labels = s.db.crm_labels().await;
    let lists = s.db.crm_groups("list").await;
    let tags = s.db.crm_groups("tag").await;
    let msg = q.get("msg").map(|x| x.as_str());
    Html(dc_academy_rust::admin_render::crm_page(
        &contacts,
        &labels,
        &lists,
        &tags,
        if filter.is_empty() {
            None
        } else {
            Some(&filter)
        },
        msg,
        &session_email(&s, &headers).await,
        total,
        page,
        per_page,
    ))
    .into_response()
}

async fn admin_crm_contact(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
    let email = get("email").to_lowercase();
    if !email.contains('@') || email.len() > 250 {
        return redirect_to("/admin/crm?msg=email%20tidak%20valid");
    }
    let orig = get("orig");
    if !orig.is_empty() && orig.to_lowercase() != email {
        // email diubah: pindahkan ke email baru
        if let Err(e) = s.db.crm_contact_put(&orig.to_lowercase(), "", "", "").await {
            return redirect_to(&format!("/admin/crm?msg={}", urlencode(&e)));
        }
        let labels = s.db.crm_labels().await;
        if let Some((ls, ts)) = labels.get(&orig) {
            for name in ls {
                if let Some((id, _, _)) =
                    s.db.crm_groups("list")
                        .await
                        .iter()
                        .find(|(_, n, _)| n == name)
                {
                    let _ = s.db.crm_link(&email, "list", *id, true).await;
                }
            }
            for name in ts {
                if let Some((id, _, _)) =
                    s.db.crm_groups("tag")
                        .await
                        .iter()
                        .find(|(_, n, _)| n == name)
                {
                    let _ = s.db.crm_link(&email, "tag", *id, true).await;
                }
            }
        }
        let _ = s.db.crm_contact_del(&orig.to_lowercase()).await;
    }
    match s
        .db
        .crm_contact_put(&email, &get("name"), &get("phone"), &get("source"))
        .await
    {
        Ok(_) => redirect_to("/admin/crm?msg=kontak%20disimpan"),
        Err(e) => redirect_to(&format!("/admin/crm?msg={}", urlencode(&e))),
    }
}

async fn admin_crm_contact_edit(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = q.get("email").cloned().unwrap_or_default().to_lowercase();
    let contact =
        s.db.crm_contact_get(&email)
            .await
            .unwrap_or_else(|| serde_json::json!({ "email": email }));
    let (cur_lists, cur_tags) = s.db.crm_labels_for(&email).await;
    let lists = s.db.crm_groups("list").await;
    let tags = s.db.crm_groups("tag").await;
    Html(dc_academy_rust::admin_render::crm_contact_edit(
        &contact,
        &session_email(&s, &headers).await,
        &lists,
        &tags,
        &cur_lists,
        &cur_tags,
    ))
    .into_response()
}

async fn admin_crm_contact_delete(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = f.get("email").cloned().unwrap_or_default().to_lowercase();
    match s.db.crm_contact_del(&email).await {
        Ok(_) => redirect_to("/admin/crm?msg=kontak%20dihapus"),
        Err(e) => redirect_to(&format!("/admin/crm?msg={}", urlencode(&e))),
    }
}

async fn admin_crm_group_add(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let kind = f.get("kind").cloned().unwrap_or_default();
    let name = f
        .get("name")
        .cloned()
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() || (kind != "list" && kind != "tag") {
        return redirect_to("/admin/crm?msg=nama%20kosong");
    }
    match s.db.crm_group_add(&kind, &name).await {
        Ok(_) => redirect_to("/admin/crm?msg=grup%20ditambah"),
        Err(e) => redirect_to(&format!("/admin/crm?msg={}", urlencode(&e))),
    }
}

async fn admin_crm_group_delete(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let kind = f.get("kind").cloned().unwrap_or_default();
    let id = f.get("id").and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    match s.db.crm_group_del(&kind, id).await {
        Ok(_) => redirect_to("/admin/crm?msg=grup%20dihapus"),
        Err(e) => redirect_to(&format!("/admin/crm?msg={}", urlencode(&e))),
    }
}

async fn admin_crm_link(
    State(s): State<AppState>,
    headers: HeaderMap,
    Form(f): Form<HashMap<String, String>>,
) -> impl IntoResponse {
    if !require_admin(&s, &headers).await {
        return admin_deny();
    }
    let email = f.get("email").cloned().unwrap_or_default().to_lowercase();
    let kind = f.get("kind").cloned().unwrap_or_default();
    let id = f.get("id").and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let add = f.get("act").map(|x| x == "add").unwrap_or(false);
    if email.is_empty() || id == 0 || (kind != "list" && kind != "tag") {
        return redirect_to("/admin/crm?msg=data%20tidak%20lengkap");
    }
    match s.db.crm_link(&email, &kind, id, add).await {
        Ok(_) => redirect_to("/admin/crm?msg=segmentasi%20diubah"),
        Err(e) => redirect_to(&format!("/admin/crm?msg={}", urlencode(&e))),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let root = std::env::var("DC_DATA_ROOT").unwrap_or_else(|_| ".".into());
    let products = load_products(&root).expect("gagal memuat produk.csv");
    let insights = load_insights(&root).expect("gagal memuat wawasan.csv");
    let mut catalog = load_courses(&root, &products);
    if let Some(w) = &catalog.warning {
        tracing::warn!("katalog course: {}", w);
    }
    if catalog.courses.is_empty() {
        tracing::warn!("katalog kosong — tidak ada course ditampilkan");
    }
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let db = Arc::new(
        Db::connect(&db_url)
            .await
            .expect("gagal konek Postgres (DATABASE_URL)"),
    );
    // Course yang dihapus admin tidak boleh muncul lagi walaupun ada di courses.json.
    {
        let deleted = db.course_deleted().await;
        if !deleted.is_empty() {
            catalog.courses.retain(|c| !deleted.contains(&c.slug));
        }
    }
    // Override isi course dari DB (admin bisa buat/edit/hapus course & video).
    for (slug, title, sku, lessons_json, _active) in db.course_override_all().await {
        let lessons: Vec<dc_academy_rust::course::Lesson> =
            serde_json::from_str(&lessons_json).unwrap_or_default();
        if let Some(c) = catalog.courses.iter_mut().find(|c| c.slug == slug) {
            c.title = title;
            if !sku.is_empty() {
                c.sku = sku;
            }
            if !lessons.is_empty() {
                c.lessons = lessons;
            }
        } else {
            catalog.courses.push(dc_academy_rust::course::Course {
                slug: slug.clone(),
                sku,
                title,
                lessons,
                gate: None,
            });
        }
    }
    let state = AppState {
        products: Arc::new(products),
        insights: Arc::new(insights),
        catalog: Arc::new(tokio::sync::RwLock::new(catalog)),
        db: db.clone(),
        auth: Arc::new(AuthState::new(&root, db)),
    };

    async fn smtp_config(s: &AppState) -> Option<dc_academy_rust::mailer::SmtpConfig> {
        if let Some(v) = s.db.smtp_get().await {
            if let Some(c) = dc_academy_rust::mailer::SmtpConfig::from_db(&v) {
                return Some(c);
            }
        }
        dc_academy_rust::mailer::SmtpConfig::from_env()
    }

    fn chrono_date_today() -> String {
        // UTC YYYY-MM-DD dari SystemTime, tanpa dependency chrono.
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let days = secs / 86400;
        let (y, m, d) = civil_from_days(days);
        format!("{:04}-{:02}-{:02}", y, m, d)
    }
    fn civil_from_days(z: i64) -> (i64, i64, i64) {
        let z = z + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        (y + if m <= 2 { 1 } else { 0 }, m, d)
    }

    // ---- Campaign & Automation admin handlers ----
    async fn admin_campaign(
        State(s): State<AppState>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let msg = q.get("msg").map(|x| x.as_str());
        let rows = s.db.crm_campaigns().await;
        Html(dc_academy_rust::admin_render::campaign_page(
            &rows,
            msg,
            &session_email(&s, &headers).await,
            &csrf_of(&headers),
        ))
        .into_response()
    }

    async fn admin_campaign_edit(
        State(s): State<AppState>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let id = q.get("id").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let row = if id > 0 {
            s.db.crm_campaign_get(id).await
        } else {
            None
        };
        let msg = q.get("msg").map(|x| x.as_str());
        let ready = smtp_config(&s).await.is_some();
        let quota = s.db.campaign_send_count(&chrono_date_today()).await;
        let log = if id > 0 {
            s.db.campaign_send_log(id, 20).await
        } else {
            vec![]
        };
        Html(dc_academy_rust::admin_render::campaign_edit(
            row.as_ref(),
            msg,
            &session_email(&s, &headers).await,
            &csrf_of(&headers),
            ready,
            quota,
            &log,
        ))
        .into_response()
    }

    async fn admin_campaign_save(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
        if !s.auth.csrf_ok(&headers, &get("csrf")).await {
            return admin_deny();
        }
        let id = get("id").parse::<i64>().unwrap_or(0);
        let title = get("title");
        if title.is_empty() {
            return redirect_to("/admin/campaign/edit?id=0&msg=judul%20kosong");
        }
        let r =
            s.db.crm_campaign_put(
                id,
                &title,
                &get("slug"),
                &get("status"),
                &get("subject"),
                &get("pre_header"),
                f.get("body").map(|x| x.as_str()).unwrap_or(""),
            )
            .await;
        match r {
            Ok(_) => redirect_to("/admin/campaign?msg=campaign%20disimpan"),
            Err(e) => redirect_to(&format!("/admin/campaign?msg={}", urlencode(&e))),
        }
    }

    async fn admin_campaign_delete(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
        if !s.auth.csrf_ok(&headers, &get("csrf")).await {
            return admin_deny();
        }
        match s
            .db
            .crm_campaign_del(get("id").parse::<i64>().unwrap_or(0))
            .await
        {
            Ok(_) => redirect_to("/admin/campaign?msg=campaign%20dihapus"),
            Err(e) => redirect_to(&format!("/admin/campaign?msg={}", urlencode(&e))),
        }
    }

    async fn admin_automation(
        State(s): State<AppState>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let msg = q.get("msg").map(|x| x.as_str());
        let rows = s.db.crm_automations().await;
        Html(dc_academy_rust::admin_render::automation_page(
            &rows,
            msg,
            &session_email(&s, &headers).await,
            &csrf_of(&headers),
        ))
        .into_response()
    }

    async fn admin_automation_edit(
        State(s): State<AppState>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let id = q.get("id").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let row = if id > 0 {
            s.db.crm_automation_get(id).await
        } else {
            None
        };
        let tags: Vec<(i64, String)> =
            s.db.crm_groups("tag")
                .await
                .iter()
                .map(|(i, n, _)| (*i, n.clone()))
                .collect();
        let tag_map: Vec<(i64, i64)> = {
            let mut m = vec![];
            if let Ok(txt) = std::fs::read_to_string("data/fluentcrm_groups.json") {
                if let Ok(gj) = serde_json::from_str::<serde_json::Value>(&txt) {
                    if let Some(ts) = gj["tags"].as_array() {
                        for t in ts {
                            let sid = t["id"].as_i64().unwrap_or(0);
                            let nm = t["name"].as_str().unwrap_or("");
                            if let Some((lid, _)) = tags.iter().find(|(_, n)| n == nm) {
                                m.push((sid, *lid));
                            }
                        }
                    }
                }
            }
            m
        };
        let steps = s.db.automation_steps(id).await;
        let campaigns: Vec<(i64, String)> =
            s.db.crm_campaigns()
                .await
                .iter()
                .map(|c| {
                    (
                        c["id"].as_i64().unwrap_or(0),
                        c["title"].as_str().unwrap_or("").to_string(),
                    )
                })
                .collect();
        let enrollments = s.db.enrollments(id).await;
        let runs = s.db.automation_runs(id, 50).await;
        let msg = q.get("msg").map(|x| x.as_str());
        Html(dc_academy_rust::admin_render::automation_edit(
            row.as_ref(),
            &tags,
            &tag_map,
            &steps,
            &campaigns,
            &enrollments,
            &runs,
            msg,
            &session_email(&s, &headers).await,
            &csrf_of(&headers),
        ))
        .into_response()
    }

    /// Jalankan satu tick automation: proses semua enrollment yang sudah due.
    /// Konsep FluentCRM: wait → send email → goal → condition (Ya lanjut / Tidak berhenti).
    async fn automation_run_tick(s: &AppState) -> (i64, i64, String) {
        let due = s.db.enroll_due(50).await;
        let mut ok = 0i64;
        let mut err = 0i64;
        let mut lines = Vec::new();
        for en in due {
            let eid = en["id"].as_i64().unwrap_or(0);
            let aid = en["automation_id"].as_i64().unwrap_or(0);
            let email = en["email"].as_str().unwrap_or("").to_string();
            let idx = en["step_idx"].as_i64().unwrap_or(0) as usize;
            let mut steps = s.db.automation_steps(aid).await;
            steps.sort_by_key(|x| x["urut"].as_i64().unwrap_or(0));
            if steps.is_empty() {
                let _ = s.db.enroll_update(eid, 0, "NOW()", "completed").await;
                lines.push(format!("{}: tidak ada langkah", email));
                continue;
            }
            if idx >= steps.len() {
                let _ =
                    s.db.enroll_update(eid, idx as i64, "NOW()", "completed")
                        .await;
                lines.push(format!("{}: selesai", email));
                continue;
            }
            let st = &steps[idx];
            let kind = st["kind"].as_str().unwrap_or("wait").to_string();
            let cfg: serde_json::Value = st["cfg"]
                .as_str()
                .and_then(|x| serde_json::from_str(x).ok())
                .unwrap_or_default();
            let g = |k: &str| cfg[k].as_str().unwrap_or("").to_string();
            let mut next_idx = idx as i64 + 1;
            let mut next_sql = "NOW()".to_string();
            let mut status = "active";
            let (result, detail) = match kind.as_str() {
                "wait" => {
                    let wt = g("wait_type");
                    if wt == "date" {
                        let d = g("date");
                        let t = if g("time").is_empty() {
                            "00:00:00".into()
                        } else {
                            format!("{}:00", g("time"))
                        };
                        next_sql = format!("'{} {}'", d, t);
                    } else if wt == "weekday" {
                        next_sql = "DATE_ADD(NOW(), INTERVAL 1 DAY)".into();
                    } else if wt == "custom_field" {
                        next_sql = "DATE_ADD(NOW(), INTERVAL 1 HOUR)".into();
                    } else {
                        let n = g("amount").parse::<i64>().unwrap_or(1).max(1);
                        let u = match g("unit").as_str() {
                            "menit" => "MINUTE",
                            "jam" => "HOUR",
                            "bulan" => "MONTH",
                            _ => "DAY",
                        };
                        next_sql = format!("DATE_ADD(NOW(), INTERVAL {} {})", n, u);
                    }
                    ("wait", format!("tunggu → {}", next_sql))
                }
                "email" => match smtp_config(s).await {
                    None => {
                        status = "failed";
                        ("fail", "SMTP belum terkonfigurasi".into())
                    }
                    Some(cfg_smtp) => {
                        let subject = if g("campaign_id").is_empty() {
                            g("subject")
                        } else {
                            let cid = g("campaign_id").parse::<i64>().unwrap_or(0);
                            s.db.crm_campaign_get(cid)
                                .await
                                .map(|c| c["subject"].as_str().unwrap_or("").to_string())
                                .unwrap_or_default()
                        };
                        let body = if g("campaign_id").is_empty() {
                            g("body")
                        } else {
                            let cid = g("campaign_id").parse::<i64>().unwrap_or(0);
                            s.db.crm_campaign_get(cid)
                                .await
                                .map(|c| c["body"].as_str().unwrap_or("").to_string())
                                .unwrap_or_default()
                        };
                        match dc_academy_rust::mailer::send(&cfg_smtp, &email, &subject, &body)
                            .await
                        {
                            Ok(_) => {
                                ok += 1;
                                ("sent", subject)
                            }
                            Err(e) => {
                                err += 1;
                                status = "failed";
                                ("fail", e)
                            }
                        }
                    }
                },
                "goal" => {
                    let gt = g("goal_type");
                    let reached = match gt.as_str() {
                        "tag_applied" => {
                            let tid = g("tag").parse::<i64>().unwrap_or(0);
                            tid == 0 || s.db.contact_has_tag(&email, tid).await
                        }
                        "tag_removed" => {
                            let tid = g("tag").parse::<i64>().unwrap_or(0);
                            tid == 0 || !s.db.contact_has_tag(&email, tid).await
                        }
                        _ => true, // tipe order/click/sequence butuh event dari webhook; default lanjut
                    };
                    if reached {
                        ("goal_reached", gt)
                    } else if g("benchmark") == "required" {
                        next_sql = "DATE_ADD(NOW(), INTERVAL 1 HOUR)".into();
                        ("goal_pending", format!("{} — cek lagi 1 jam", gt))
                    } else {
                        ("goal_skipped", format!("{} (optional)", gt))
                    }
                }
                "condition" => {
                    let rules = cfg["rules"].as_array().cloned().unwrap_or_default();
                    let all = g("match_mode") != "any";
                    let mut matched = if all { !rules.is_empty() } else { false };
                    let mut hit_count = 0;
                    for r in &rules {
                        let p = r["param"].as_str().unwrap_or("");
                        let op = r["op"].as_str().unwrap_or("equals");
                        let want = r["value"].as_str().unwrap_or("");
                        let tag_hit = if p == "tags" {
                            let tid = want.parse::<i64>().unwrap_or(0);
                            Some(tid > 0 && s.db.contact_has_tag(&email, tid).await)
                        } else { None };
                        let have = if p == "tags" {
                            if tag_hit == Some(true) { want.to_string() } else { String::new() }
                        } else {
                            s.db.contact_field(&email, p).await
                        };
                        let hit = match op {
                            "equals" => have == want,
                            "not_equals" => have != want,
                            "includes" => !want.is_empty() && have.contains(want),
                            "not_includes" => !want.is_empty() && !have.contains(want),
                            "empty" => have.is_empty(),
                            "not_empty" => !have.is_empty(),
                            "greater_than" => {
                                have.parse::<f64>().unwrap_or(0.0)
                                    > want.parse::<f64>().unwrap_or(0.0)
                            }
                            "less_than" => {
                                have.parse::<f64>().unwrap_or(0.0)
                                    < want.parse::<f64>().unwrap_or(0.0)
                            }
                            _ => false,
                        };
                        if hit { hit_count += 1; }
                        if all {
                            matched = matched && hit;
                        } else {
                            matched = matched || hit;
                        }
                    }
                    let branch = if matched { "yes" } else { "no" };
                    let parent = st["id"].as_i64().unwrap_or(0);
                    let child = steps.iter().position(|x| {
                        x["parent_step_id"].as_i64().unwrap_or(0) == parent
                            && x["branch"].as_str().unwrap_or("") == branch
                    });
                    if let Some(ci) = child {
                        next_idx = ci as i64;
                        (if matched { "condition_yes" } else { "condition_no" },
                         format!("{} rule cocok → cabang {}", hit_count, branch))
                    } else {
                        status = "completed";
                        (if matched { "condition_yes" } else { "condition_no" },
                         format!("cabang {} tanpa langkah → selesai", branch))
                    }
                }
                _ => ("skip", kind.clone()),
            };
            let _ = s.db.enroll_update(eid, next_idx, &next_sql, status).await;
            s.db.run_log(aid, &email, idx as i64, &kind, &result, &detail)
                .await;
            lines.push(format!("{}: {} {}", email, kind, result));
        }
        if lines.is_empty() {
            lines.push("tidak ada yang due".into());
        }
        (ok, err, lines.join(" | "))
    }

    async fn admin_automation_run(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let csrf = f.get("csrf").map(|x| x.as_str()).unwrap_or("");
        if csrf != csrf_of(&headers) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let aid = f
            .get("automation_id")
            .and_then(|x| x.parse::<i64>().ok())
            .unwrap_or(0);
        let (ok, err, detail) = automation_run_tick(&s).await;
        redirect_to(&format!(
            "/admin/automation/edit?id={aid}&msg=run%20ok%20{ok}%20fail%20{err}%20{}",
            urlencode(&detail)
        ))
    }

    async fn admin_automation_enroll(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let csrf = f.get("csrf").map(|x| x.as_str()).unwrap_or("");
        if csrf != csrf_of(&headers) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let aid = f
            .get("automation_id")
            .and_then(|x| x.parse::<i64>().ok())
            .unwrap_or(0);
        let emails: Vec<String> = f
            .get("emails")
            .map(|x| {
                x.lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| l.contains('@'))
                    .collect()
            })
            .unwrap_or_default();
        let mut n = 0;
        for e in &emails {
            if s.db.enroll_add(aid, e).await.is_ok() {
                n += 1;
            }
        }
        redirect_to(&format!("/admin/automation/edit?id={aid}&msg=enroll%20{n}"))
    }

    async fn admin_automation_step_add(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let csrf = csrf_of(&headers);
        if f.get("csrf").map(|x| x.as_str()) != Some(csrf.as_str()) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let aid = f
            .get("automation_id")
            .and_then(|x| x.parse::<i64>().ok())
            .unwrap_or(0);
        let kind = f
            .get("kind")
            .map(|x| x.as_str())
            .filter(|x| ["wait", "email", "goal", "condition"].contains(x))
            .unwrap_or("wait");
        let cfg = match kind {
            "wait" => serde_json::json!({"wait_type": "period", "amount": "1", "unit": "hari"}),
            "email" => {
                serde_json::json!({"campaign_id": "", "subject": "", "preheader": "", "body": ""})
            }
            "goal" => {
                serde_json::json!({"goal_type": "tag_applied", "benchmark": "required", "direct_entry": "1", "tag": "", "run_when": "any"})
            }
            "condition" => {
                serde_json::json!({"match_mode": "any", "rules": [{"param": "tags", "op": "includes", "value": ""}]})
            }
            _ => serde_json::json!({}),
        };
        let parent_step_id = f.get("parent_step_id").and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        let branch = f.get("branch").map(|x| x.as_str()).filter(|x| ["yes", "no"].contains(x)).unwrap_or("");
        let mut steps = s.db.automation_steps(aid).await;
        steps.push(serde_json::json!({"kind": kind, "cfg": cfg.to_string(), "parent_step_id": parent_step_id, "branch": branch}));
        match s.db.automation_steps_replace(aid, &steps).await {
            Ok(_) => redirect_to(&format!("/admin/automation/edit?id={aid}")),
            Err(e) => redirect_to(&format!(
                "/admin/automation/edit?id={aid}&msg={}",
                urlencode(&e)
            )),
        }
    }
    async fn admin_automation_step_edit(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let csrf = csrf_of(&headers);
        if f.get("csrf").map(|x| x.as_str()) != Some(csrf.as_str()) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let get = |k: &str| {
            f.get(k)
                .map(|x| x.as_str().trim().to_string())
                .unwrap_or_default()
        };
        let sid = get("sid").parse::<i64>().unwrap_or(0);
        let act = get("act");
        // cari automation_id dari langkah
        let mut aid = 0i64;
        let mut steps: Vec<serde_json::Value> = vec![];
        for row in s.db.crm_automations().await {
            let st = s.db.automation_steps(row["id"].as_i64().unwrap_or(0)).await;
            if st.iter().any(|x| x["id"].as_i64() == Some(sid)) {
                aid = row["id"].as_i64().unwrap_or(0);
                steps = st;
                break;
            }
        }
        if let Some(pos) = steps.iter().position(|x| x["id"].as_i64() == Some(sid)) {
            if act == "del" {
                steps.remove(pos);
            } else {
                let kind = steps[pos]["kind"].as_str().unwrap_or("wait").to_string();
                let cfg = match kind.as_str() {
                    "wait" => {
                        serde_json::json!({"wait_type": get("f_wait_type"), "amount": get("f_amount"), "unit": get("f_unit"), "date": get("f_date"), "time": get("f_time"), "weekday": get("f_weekday"), "custom_field": get("f_custom_field")})
                    }
                    "email" => {
                        serde_json::json!({"campaign_id": get("f_campaign_id"), "subject": get("f_subject"), "preheader": get("f_preheader"), "body": get("f_body")})
                    }
                    "goal" => {
                        serde_json::json!({"goal_type": get("f_goal_type"), "benchmark": get("f_benchmark"), "direct_entry": get("f_direct_entry"), "tag": get("f_tag"), "run_when": get("f_run_when"), "list_ids": get("f_list_ids"), "link": get("f_link"), "redirect": get("f_redirect"), "sequence_ids": get("f_sequence_ids"), "products": get("f_products"), "purchase": get("f_purchase")})
                    }
                    "condition" => {
                        let n = get("f_rule_count")
                            .parse::<usize>()
                            .unwrap_or(1)
                            .min(10)
                            .max(1);
                        let mut rules = Vec::new();
                        for j in 0..n {
                            let p = get(&format!("f_param_{j}"));
                            let o = get(&format!("f_op_{j}"));
                            let v = get(&format!("f_value_{j}"));
                            if !p.is_empty() {
                                rules.push(serde_json::json!({"param": p, "op": o, "value": v}));
                            }
                        }
                        serde_json::json!({"match_mode": get("f_match_mode"), "rules": rules})
                    }
                    _ => serde_json::json!({}),
                };
                steps[pos]["cfg"] = serde_json::Value::String(cfg.to_string());
                if act == "up" && pos > 0 {
                    steps.swap(pos, pos - 1);
                }
                if act == "down" && pos + 1 < steps.len() {
                    steps.swap(pos, pos + 1);
                }
            }
            let _ = s.db.automation_steps_replace(aid, &steps).await;
        }
        redirect_to(&format!("/admin/automation/edit?id={aid}"))
    }

    async fn admin_automation_save(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
        if !s.auth.csrf_ok(&headers, &get("csrf")).await {
            return admin_deny();
        }
        let id = get("id").parse::<i64>().unwrap_or(0);
        let title = get("title");
        if title.is_empty() {
            return redirect_to("/admin/automation/edit?id=0&msg=judul%20kosong");
        }
        let tags: Vec<serde_json::Value> = f
            .iter()
            .filter(|(k, _)| k.as_str() == "trigger_tags")
            .map(|(_, v)| serde_json::json!(v.parse::<i64>().unwrap_or(0)))
            .collect();
        let settings = serde_json::json!({
            "tags": tags, "select_type": get("select_type"),
            "run_multiple": get("run_multiple"), "__force_run_actions": get("force"),
        })
        .to_string();
        let conditions = serde_json::json!({ "run_multiple": get("run_multiple") }).to_string();
        let subs = if id > 0 {
            s.db.crm_automation_get(id)
                .await
                .and_then(|v| v["subscribers_count"].as_i64())
                .unwrap_or(0)
        } else {
            0
        };
        let local_tags: Vec<(i64, String)> =
            s.db.crm_groups("tag")
                .await
                .iter()
                .map(|(i, n, _)| (*i, n.clone()))
                .collect();
        let mut src_ids: Vec<String> = vec![];
        if let Ok(txt) = std::fs::read_to_string("data/fluentcrm_groups.json") {
            if let Ok(gj) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(ts) = gj["tags"].as_array() {
                    for v in &tags {
                        let lid = v.as_i64().unwrap_or(0);
                        if let Some(nm) = local_tags.iter().find(|(i, _)| *i == lid).map(|(_, n)| n)
                        {
                            if let Some(sid) = ts
                                .iter()
                                .find(|t| t["name"].as_str() == Some(nm.as_str()))
                                .and_then(|t| t["id"].as_i64())
                            {
                                src_ids.push(sid.to_string());
                            }
                        }
                    }
                }
            }
        }
        let src = src_ids.join(",");
        let r =
            s.db.crm_automation_put(
                id,
                &title,
                &get("status"),
                &conditions,
                &settings,
                subs,
                &get("description"),
                &src,
            )
            .await;
        match r {
            Ok(_) => redirect_to("/admin/automation?msg=automation%20disimpan"),
            Err(e) => redirect_to(&format!("/admin/automation?msg={}", urlencode(&e))),
        }
    }

    async fn admin_automation_delete(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let get = |k: &str| f.get(k).cloned().unwrap_or_default().trim().to_string();
        if !s.auth.csrf_ok(&headers, &get("csrf")).await {
            return admin_deny();
        }
        match s
            .db
            .crm_automation_del(get("id").parse::<i64>().unwrap_or(0))
            .await
        {
            Ok(_) => redirect_to("/admin/automation?msg=automation%20dihapus"),
            Err(e) => redirect_to(&format!("/admin/automation?msg={}", urlencode(&e))),
        }
    }

    /// Webhook SMTP2GO — terima event delivered/open/click/bounce dll.
    /// Validasi: header X-Smtp2go-Api-Key harus sama dengan API key di DB.
    async fn smtp2go_webhook(
        State(s): State<AppState>,
        headers: HeaderMap,
        body: axum::body::Bytes,
    ) -> impl IntoResponse {
        let provided = headers
            .get("x-smtp2go-api-key")
            .and_then(|v| v.to_str().ok())
            .or_else(|| {
                headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.strip_prefix("Bearer ").map(|x| x.trim()))
            })
            .unwrap_or("");
        let key_ok = match smtp_config(&s).await {
            Some(c) => c.mode == "api" && !provided.is_empty() && provided == c.pass,
            None => false,
        };
        if !key_ok {
            return (StatusCode::UNAUTHORIZED, "invalid webhook key".to_string());
        }
        let raw = String::from_utf8_lossy(&body).to_string();
        let is_form = headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("form-urlencoded"))
            .unwrap_or(false);
        let v: serde_json::Value = if is_form {
            let mut m = serde_json::Map::new();
            for pair in raw.split('&') {
                let mut it = pair.splitn(2, '=');
                let k = it.next().unwrap_or("");
                let val = it.next().unwrap_or("");
                let dec = |x: &str| {
                    let mut out = String::new();
                    let b = x.as_bytes();
                    let mut i = 0;
                    while i < b.len() {
                        if b[i] == b'%' && i + 2 < b.len() {
                            if let Ok(h) = u8::from_str_radix(&x[i + 1..i + 3], 16) {
                                out.push(h as char);
                                i += 3;
                                continue;
                            }
                        }
                        if b[i] == b'+' {
                            out.push(' ');
                        } else {
                            out.push(b[i] as char);
                        }
                        i += 1;
                    }
                    out
                };
                m.insert(dec(k), serde_json::Value::String(dec(val)));
            }
            serde_json::Value::Object(m)
        } else {
            match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(_) => return (StatusCode::BAD_REQUEST, "invalid json".to_string()),
            }
        };
        let event = v["event"].as_str().unwrap_or("").to_string();
        let email = v["email"]
            .as_str()
            .or_else(|| v["rcpt"].as_str())
            .or_else(|| v["recipient"].as_str())
            .or_else(|| v["recipients"][0].as_str())
            .or_else(|| v["to"].as_str())
            .unwrap_or("")
            .to_string();
        let email_id = v["email_id"].as_str().unwrap_or("").to_string();
        let subject = v["subject"].as_str().unwrap_or("").to_string();
        let bounce = v["bounce"].as_str().unwrap_or("").to_string();
        if event.is_empty() {
            return (StatusCode::BAD_REQUEST, "missing event".to_string());
        }
        match s
            .db
            .smtp_event_add(&email, &event, &email_id, &subject, &bounce, &raw)
            .await
        {
            Ok(_) => (StatusCode::OK, "ok".to_string()),
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e),
        }
    }

    async fn admin_smtp(
        State(s): State<AppState>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let cfg = s.db.smtp_get().await;
        let ready = smtp_config(&s).await.is_some();
        let msg = q.get("msg").map(|x| x.as_str());
        Html(dc_academy_rust::admin_render::smtp_page(
            cfg.as_ref(),
            ready,
            msg,
            &session_email(&s, &headers).await,
            &csrf_of(&headers),
        ))
        .into_response()
    }
    async fn admin_smtp_save(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        if !require_admin(&s, &headers).await {
            return admin_deny();
        }
        let csrf = csrf_of(&headers);
        if f.get("csrf").map(|x| x.as_str()) != Some(csrf.as_str()) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let get = |k: &str| {
            f.get(k)
                .map(|x| x.as_str().trim().to_string())
                .unwrap_or_default()
        };
        let port = get("port").parse::<i64>().unwrap_or(587).clamp(1, 65535);
        let secure = if get("secure") == "1" { 1 } else { 0 };
        let mode = if get("mode") == "api" { "api" } else { "smtp" };
        match s
            .db
            .smtp_put(
                &get("host"),
                port,
                &get("user"),
                &get("pass"),
                &get("from"),
                secure,
                mode,
            )
            .await
        {
            Ok(_) => redirect_to("/admin/smtp?msg=konfigurasi%20tersimpan"),
            Err(e) => redirect_to(&format!("/admin/smtp?msg={}", urlencode(&e))),
        }
    }

    async fn campaign_send_common(
        s: &AppState,
        headers: &HeaderMap,
        f: &HashMap<String, String>,
        segmen: bool,
    ) -> axum::response::Response {
        if !require_admin(s, headers).await {
            return admin_deny();
        }
        let csrf = csrf_of(headers);
        if f.get("csrf").map(|x| x.as_str()) != Some(csrf.as_str()) {
            return Html("<h1>403 — CSRF tidak valid</h1>".to_string()).into_response();
        }
        let Some(cfg) = smtp_config(s).await else {
            return redirect_to("/admin/campaign?msg=SMTP%20belum%20terkonfigurasi");
        };
        let id: i64 = f.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
        let Some(camp) = s.db.crm_campaign_get(id).await else {
            return redirect_to("/admin/campaign?msg=campaign%20tidak%20ditemukan");
        };
        let subject = camp["subject"].as_str().unwrap_or("").to_string();
        let body = camp["body"].as_str().unwrap_or("").to_string();
        if subject.is_empty() || body.is_empty() {
            return redirect_to(&format!(
                "/admin/campaign/edit?id={id}&msg=subject/body%20kosong",
                id = id
            ));
        }
        let quota = s.db.campaign_send_count(&chrono_date_today()).await;
        let emails: Vec<String> = if segmen {
            let limit: i64 = f
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(25)
                .clamp(1, 200);
            let left = (200 - quota).min(limit);
            if left <= 0 {
                return redirect_to("/admin/campaign?msg=kuota%20harian%20habis");
            }
            s.db.crm_contacts(None, None, 1, left)
                .await
                .1
                .iter()
                .filter_map(|r| r["email"].as_str().map(|x| x.to_string()))
                .filter(|e| e.contains('@'))
                .collect()
        } else {
            vec![f
                .get("email")
                .map(|x| x.trim().to_string())
                .unwrap_or_default()]
            .into_iter()
            .filter(|e| e.contains('@'))
            .collect()
        };
        let mut ok = 0;
        let mut fail = 0;
        for em in &emails {
            let html = format!("{}<div style=\"font:12px sans-serif;color:#888;margin-top:24px\"><a href=\"{{unsubscribe_url}}\">Berhenti berlangganan</a></div>", body);
            match dc_academy_rust::mailer::send(&cfg, em, &subject, &html).await {
                Ok(_) => {
                    ok += 1;
                    let _ = s.db.campaign_send_add(id, em, "ok", "").await;
                }
                Err(e) => {
                    fail += 1;
                    let _ = s.db.campaign_send_add(id, em, "fail", &e).await;
                }
            }
            if segmen {
                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            }
        }
        redirect_to(&format!(
            "/admin/campaign/edit?id={id}&msg=terkirim%20{ok}%20gagal%20{fail}",
            id = id,
            ok = ok,
            fail = fail
        ))
    }
    async fn admin_campaign_send_test(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        campaign_send_common(&s, &headers, &f, false).await
    }
    async fn admin_campaign_send_segment(
        State(s): State<AppState>,
        headers: HeaderMap,
        Form(f): Form<HashMap<String, String>>,
    ) -> impl IntoResponse {
        campaign_send_common(&s, &headers, &f, true).await
    }

    let app = Router::new()
        .route("/webhook/smtp2go", post(smtp2go_webhook))
        .route("/healthz", get(health))
        .route("/", get(index))
        .route("/katalog", get(courses))
        .route("/p/{slug}", get(product))
        .route("/daftar/{slug}", get(enroll))
        .route("/daftar/{slug}/kirim", post(enroll_submit))
        .route("/leads", post(lead))
        .route("/courses", get(courses))
        .route("/courses/{slug}", get(course_detail))
        .route("/courses/{slug}/lessons/{lid}", get(lesson_detail))
        .route(
            "/courses/{slug}/lessons/{lid}/videos/{vi}",
            get(lesson_video),
        )
        .route("/courses/{slug}/complete", post(complete))
        .route("/courses/{slug}/quiz", post(quiz))
        .route("/courses/{slug}/certificate", get(certificate))
        .route("/login", get(login_get).post(login))
        .route("/logout", get(logout))
        .route("/settings", get(settings_get))
        .route("/settings/password", post(settings_save))
        .route("/progress", get(progress_json))
        .route("/admin", get(admin_dashboard))
        .route("/admin/users", get(admin_users))
        .route("/admin/crm", get(admin_crm))
        .route("/admin/smtp", get(admin_smtp))
        .route("/admin/smtp/save", post(admin_smtp_save))
        .route("/admin/campaign", get(admin_campaign))
        .route("/admin/campaign/edit", get(admin_campaign_edit))
        .route("/admin/campaign/save", post(admin_campaign_save))
        .route("/admin/campaign/send_test", post(admin_campaign_send_test))
        .route(
            "/admin/campaign/send_segment",
            post(admin_campaign_send_segment),
        )
        .route("/admin/campaign/delete", post(admin_campaign_delete))
        .route("/admin/automation", get(admin_automation))
        .route("/admin/automation/edit", get(admin_automation_edit))
        .route("/admin/automation/run", post(admin_automation_run))
        .route("/admin/automation/enroll", post(admin_automation_enroll))
        .route(
            "/admin/automation/step/add",
            post(admin_automation_step_add),
        )
        .route(
            "/admin/automation/step/edit",
            post(admin_automation_step_edit),
        )
        .route("/admin/automation/save", post(admin_automation_save))
        .route("/admin/automation/delete", post(admin_automation_delete))
        .route(
            "/admin/crm/contact",
            get(admin_crm_contact_edit).post(admin_crm_contact),
        )
        .route(
            "/admin/crm/import",
            get(admin_crm_import).post(admin_crm_import_run),
        )
        .route("/admin/crm/contact/delete", post(admin_crm_contact_delete))
        .route("/admin/crm/group/add", post(admin_crm_group_add))
        .route("/admin/crm/group/delete", post(admin_crm_group_delete))
        .route("/admin/crm/link", post(admin_crm_link))
        .route("/admin/quiz-scores", get(admin_quiz_scores))
        .route("/admin/user/new", get(admin_user_new))
        .route("/admin/user/edit", get(admin_user_edit))
        .route("/admin/user/save", post(admin_user_save))
        .route("/admin/user/delete", post(admin_user_delete))
        .route("/admin/courses", get(admin_courses))
        .route("/admin/course/edit", get(admin_course_edit))
        .route("/admin/course/save", post(admin_course_save))
        .route("/admin/course/delete", post(admin_course_delete))
        .route("/admin/assign", get(admin_assign).post(admin_assign_save))
        .route("/admin/access", get(admin_access).post(admin_access_save))
        .route("/admin/content", get(admin_content))
        .route("/admin/content/edit", get(admin_content_edit))
        .route("/admin/content/save", post(admin_content_save))
        .route("/admin/content/delete", post(admin_content_delete))
        .route("/admin/durasi", get(admin_durasi))
        .route("/admin/progress", get(admin_progress))
        .route("/admin/user-report", get(admin_user_report))
        .route("/watch", post(watch))
        .fallback(|| async { (StatusCode::NOT_FOUND, Html(not_found())) })
        .with_state(state);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("bind gagal");
    tracing::info!("dc-academy-rust listen {}", addr);
    axum::serve(listener, app).await.expect("server gagal");
}
