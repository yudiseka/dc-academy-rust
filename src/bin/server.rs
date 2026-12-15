//! Axum server — parallel rewrite, tidak menyentuh produksi.
//! Data CSV dibaca saat startup (read-only). Harga tidak diubah.
//! Auth/progress = DEV ONLY, belum produksi.
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::{Form, Router};
use dc_academy_rust::course_data::{load_courses, Catalog};
use dc_academy_rust::course_render::{course_list, course_page};
use dc_academy_rust::data::{load_insights, load_products};
use dc_academy_rust::model::Lead;
use dc_academy_rust::progress_store::ProgressStore;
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
    progress: Arc<ProgressStore>,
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
    // Prototipe: belum disimpan permanen / belum dikirim ke Jojo.
    (
        StatusCode::OK,
        Json(json!({"ok": true, "received": l.name, "sku": l.product_sku})),
    )
        .into_response()
}

// ---- Course & progress (DEV ONLY) ----

async fn courses(State(s): State<AppState>) -> Html<String> {
    Html(course_list(
        &s.catalog.courses,
        s.catalog.warning.as_deref(),
    ))
}

#[derive(Deserialize)]
struct Who {
    /// DEV ONLY: email dikirim plaintext via query. Produksi wajib session cookie.
    email: String,
}

async fn course_detail(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Query(who): Query<Who>,
) -> impl IntoResponse {
    match s.catalog.find(&slug) {
        Some(c) => Html(course_page(c, &s.progress.get(&who.email), &who.email)).into_response(),
        None => (StatusCode::NOT_FOUND, Html(not_found())).into_response(),
    }
}

#[derive(Deserialize)]
struct CompleteForm {
    email: String,
    lesson_id: String,
}

async fn complete(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    Form(f): Form<CompleteForm>,
) -> impl IntoResponse {
    let course = match s.catalog.find(&slug) {
        Some(c) => c,
        None => return (StatusCode::NOT_FOUND, Json(json!({"ok": false}))).into_response(),
    };
    if course.lesson(&f.lesson_id).is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"ok": false, "error": "lesson tidak dikenal"})),
        )
            .into_response();
    }
    let mut p = s.progress.get(&f.email);
    if !p.complete(&f.lesson_id) {
        return (StatusCode::OK, Json(json!({"ok": true, "already": true}))).into_response();
    }
    match s.progress.save(&f.email, &p) {
        Ok(()) => {
            let pct = p.percent(course);
            (
                StatusCode::OK,
                Json(json!({"ok": true, "percent": pct, "done": p.is_done(course)})),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"ok": false, "error": e})),
        )
            .into_response(),
    }
}

async fn progress_json(State(s): State<AppState>, Query(who): Query<Who>) -> impl IntoResponse {
    Json(s.progress.get(&who.email))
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
    let state = AppState {
        products: Arc::new(products),
        insights: Arc::new(insights),
        catalog: Arc::new(catalog),
        progress: Arc::new(ProgressStore::new(&root)),
    };
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/", get(index))
        .route("/katalog", get(index))
        .route("/p/{slug}", get(product))
        .route("/leads", post(lead))
        .route("/courses", get(courses))
        .route("/courses/{slug}", get(course_detail))
        .route("/courses/{slug}/complete", post(complete))
        .route("/progress", get(progress_json))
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
