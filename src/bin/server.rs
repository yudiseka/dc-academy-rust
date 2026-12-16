//! Axum server — parallel rewrite, tidak menyentuh produksi.
//! Data CSV/JSON dibaca saat startup (read-only). Harga tidak diubah.
//! Auth/progress = DEV-grade (cookie HttpOnly + CSRF, tanpa expiry server-side).
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::{Form, Router};
use dc_academy_rust::auth::{
    make_certificate, token_from_query, AuthState,
};
use dc_academy_rust::course_data::{load_courses, Catalog};
use dc_academy_rust::course_render::{
    admin_page, certificate_page, course_list, course_page, lesson_page, login_done, login_page,
};
use dc_academy_rust::data::{load_insights, load_products};
use dc_academy_rust::model::Lead;
use dc_academy_rust::db::Db;
use dc_academy_rust::render::{catalog, not_found, product_page, sanity};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    products: Arc<Vec<dc_academy_rust::model::Product>>,
    insights: Arc<HashMap<String, dc_academy_rust::model::Insight>>,
    catalog: Arc<Catalog>,
    db: Arc<Db>,
    auth: Arc<AuthState>,
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn index(State(s): State<AppState>) -> Html<String> {
    Html(catalog(&s.products))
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
    let email = s.auth.email_of(&headers).await.unwrap_or_else(|| "guest".to_string());
    let v = if email == "guest" { serde_json::Value::Null } else { s.db.progress_get(&email).await };
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(course_list(&s.catalog.courses, s.catalog.warning.as_deref(), Some(&p), &email))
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
    let Some(c) = s.catalog.find(&slug) else {
        return (StatusCode::NOT_FOUND, Html(not_found())).into_response();
    };
    let param = c
        .gate
        .as_ref()
        .and_then(|g| g.param.as_deref())
        .unwrap_or("token");
    let token = token_from_query(raw_query.0.as_deref(), param);
    let email = who(&s, &headers, access.email.as_ref()).await;
    if !s.auth.can_access(c, email.as_deref(), token.as_deref()).await {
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
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(course_page(c, &p, email.as_deref().unwrap_or("guest"), &csrf_of(&headers))).into_response()
}

async fn lesson_detail(
    State(s): State<AppState>,
    Path((slug, lid)): Path<(String, String)>,
    Query(access): Query<Access>,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
) -> impl IntoResponse {
    let Some(c) = s.catalog.find(&slug) else {
        return (StatusCode::NOT_FOUND, Html("404".to_string())).into_response();
    };
    let param = c.gate.as_ref().and_then(|g| g.param.as_deref()).unwrap_or("token");
    let token = token_from_query(raw_query.0.as_deref(), param);
    let email = who(&s, &headers, access.email.as_ref()).await;
    if !s.auth.can_access(c, email.as_deref(), token.as_deref()).await {
        return (StatusCode::FORBIDDEN, Html("403 — akses ditolak".to_string())).into_response();
    }
    let Some(l) = c.lesson(&lid) else {
        return (StatusCode::NOT_FOUND, Html("404 — lesson".to_string())).into_response();
    };
    let v = match email.as_deref() {
        Some(e) => s.db.progress_get(e).await,
        None => serde_json::Value::Null,
    };
    let p: dc_academy_rust::course::Progress = serde_json::from_value(v).unwrap_or_default();
    Html(lesson_page(c, l, &p, email.as_deref().unwrap_or("guest"), &csrf_of(&headers)))
        .into_response()
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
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
    Form(f): Form<LoginForm>,
) -> impl IntoResponse {
    let Some(sid) = s.auth.login(&f.email).await else {
        return (
            StatusCode::SEE_OTHER,
            [(axum::http::header::LOCATION, "/login?error=Email%20tidak%20terdaftar".to_string())],
        )
            .into_response();
    };
    use axum::http::header::SET_COOKIE;
    let mut cookies = axum::http::HeaderMap::new();
    cookies.append(
        SET_COOKIE,
        format!("dc_sid={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400")
            .parse()
            .unwrap(),
    );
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
        .and_then(|c| {
            c.split(';').find_map(|p| p.trim().strip_prefix("dc_sid="))
        })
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
    let Some(course) = s.catalog.find(&slug) else {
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
    let mut p: dc_academy_rust::course::Progress =
        serde_json::from_value(v).unwrap_or_default();
    let changed = p.complete(&f.lesson_id);
    if p.eligible_certificate(course) && p.certificate.is_none() {
        p.certificate = Some(make_certificate(course, &f.email));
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
        let _ = s
            .db
            .cert_put(
                &cert.code,
                &f.email,
                &course.slug,
                cert.issued_at as i64,
            )
            .await;
    }
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "percent": p.percent(course),
            "done": p.is_done(course),
            "certificate": p.certificate
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct QuizForm {
    email: String,
    lesson_id: String,
    answers: String, // "0,1,2"
    csrf: String,
}

async fn quiz(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Form(f): Form<QuizForm>,
) -> impl IntoResponse {
    let Some(course) = s.catalog.find(&slug) else {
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
    let Some(q) = lesson.quiz.as_ref() else {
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
    let mut p: dc_academy_rust::course::Progress =
        serde_json::from_value(v).unwrap_or_default();
    p.record_quiz(&f.lesson_id, score);
    p.complete(&f.lesson_id);
    if p.eligible_certificate(course) && p.certificate.is_none() {
        p.certificate = Some(make_certificate(course, &f.email));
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
        let _ = s
            .db
            .cert_put(
                &cert.code,
                &f.email,
                &course.slug,
                cert.issued_at as i64,
            )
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
    let Some(c) = s.catalog.find(&slug) else {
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
    let p: dc_academy_rust::course::Progress = serde_json::from_value(
        s.db.progress_get(&email).await,
    ).unwrap_or_default();
    let cert = match s.db.cert_get(&email, &c.slug).await {
        Some(v) => Some(v),
        None if p.eligible_certificate(c) => {
            let cert = make_certificate(c, &email);
            let _ = s.db.cert_put(&cert.code, &email, &c.slug, cert.issued_at as i64).await;
            Some(serde_json::to_value(&cert).unwrap())
        }
        None => None,
    };
    match cert {
        Some(v) => {
            let cert: dc_academy_rust::course::Certificate =
                serde_json::from_value(v).unwrap_or_else(|_| make_certificate(c, &email));
            Html(certificate_page(&cert, &c.title)).into_response()
        }
        None => (
            StatusCode::FORBIDDEN,
            Html("Selesaikan semua lesson dulu untuk mendapat sertifikat.".to_string()),
        )
            .into_response(),
    }
}

async fn admin_dashboard(
    State(s): State<AppState>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let expected = match std::env::var("DC_ADMIN_TOKEN") { Ok(v) => v, Err(_) => return (StatusCode::NOT_FOUND, Html(not_found())).into_response() };
    if q.get("token").map(|t| *t == expected).unwrap_or(false) {
        let rows = s.db.progress_all().await;
        let email = "admin".to_string();
        let watch = s.db.watch_all().await;
        Html(admin_page(&email, &rows, &s.catalog.courses, &watch)).into_response()
    } else {
        Html(login_page(Some("/admin"), Some("Token admin tidak valid."))).into_response()
    }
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
    let days = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / 86400;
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

async fn watch(State(s): State<AppState>, headers: HeaderMap, Form(f): Form<WatchForm>) -> impl IntoResponse {
    let Some(session_email) = s.auth.email_of(&headers).await else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if !session_email.eq_ignore_ascii_case(&f.email) || !s.auth.csrf_ok(&headers, &f.csrf).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    if f.video_id.is_empty() || f.video_id.len() > 32 || !f.video_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match s.db.watch_add(&session_email, &f.video_id, &iso_week(), f.seconds).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn progress_json(State(s): State<AppState>, Query(access): Query<Access>, headers: HeaderMap) -> impl IntoResponse {
    match who(&s, &headers, access.email.as_ref()).await {
        Some(e) => Json(s.db.progress_get(&e).await).into_response(),
        None => (StatusCode::FORBIDDEN, Json(json!({"ok": false}))).into_response(),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let root = std::env::var("DC_DATA_ROOT").unwrap_or_else(|_| ".".into());
    let products = load_products(&root).expect("gagal memuat produk.csv");
    let insights = load_insights(&root).expect("gagal memuat wawasan.csv");
    let catalog = load_courses(&root, &products);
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
    let state = AppState {
        products: Arc::new(products),
        insights: Arc::new(insights),
        catalog: Arc::new(catalog),
        db: db.clone(),
        auth: Arc::new(AuthState::new(&root, db)),
    };
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/", get(courses))
        .route("/katalog", get(courses))
        .route("/p/{slug}", get(product))
        .route("/leads", post(lead))
        .route("/courses", get(courses))
        .route("/courses/{slug}", get(course_detail))
        .route("/courses/{slug}/lessons/{lid}", get(lesson_detail))
        .route("/courses/{slug}/complete", post(complete))
        .route("/courses/{slug}/quiz", post(quiz))
        .route("/courses/{slug}/certificate", get(certificate))
        .route("/login", get(login_get).post(login))
        .route("/progress", get(progress_json))
        .route("/admin", get(admin_dashboard))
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
