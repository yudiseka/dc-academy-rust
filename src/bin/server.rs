//! Axum server — parallel rewrite, tidaksentuh produksi.
//! Data CSV dibaca saat startup (read-only). Harga tidak diubah.
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::{Form, Router};
use dc_academy_rust::data::{load_insights, load_products};
use dc_academy_rust::model::Lead;
use dc_academy_rust::render::{catalog, not_found, product_page, sanity};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    products: Arc<Vec<dc_academy_rust::model::Product>>,
    insights: Arc<HashMap<String, dc_academy_rust::model::Insight>>,
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn index(State(s): State<AppState>) -> Html<String> {
    Html(catalog(&s.products))
}

async fn product(
    State(s): State<AppState>,
    axum::extract::Path(slug): axum::extract::Path<String>,
) -> impl IntoResponse {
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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let root = std::env::var("DC_DATA_ROOT").unwrap_or_else(|_| ".".into());
    let products = load_products(&root).expect("gagal memuat produk.csv");
    let insights = load_insights(&root).expect("gagal memuat wawasan.csv");
    let state = AppState {
        products: Arc::new(products),
        insights: Arc::new(insights),
    };
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/", get(index))
        .route("/katalog", get(index))
        .route("/p/{slug}", get(product))
        .route("/leads", post(lead))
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
