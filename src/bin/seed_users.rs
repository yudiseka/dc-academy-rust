//! Seed user & assignment dari whitelist + courses.json.
//! Jalankan: cargo run --release --bin seed_users
use dc_academy_rust::auth::hash_password;
use dc_academy_rust::db::Db;
use std::env;

#[tokio::main]
async fn main() {
    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect");
    let admin = env::var("DC_ADMIN_EMAIL").unwrap_or_else(|_| "admin@dconsulting.id".into());
    let admin_pass = env::var("DC_ADMIN_PASSWORD").expect("DC_ADMIN_PASSWORD");
    let user_pass = env::var("DC_USER_PASSWORD").unwrap_or_else(|_| "dconsulting2026".into());

    let ah = hash_password(&admin_pass).expect("hash admin");
    db.user_put(&admin, &ah, "admin", true)
        .await
        .expect("admin put");
    println!("admin: {}", admin);

    // 156 email whitelist
    let rows = db.client_query_allowed().await.expect("whitelist");
    let uh = hash_password(&user_pass).expect("hash user");
    // course meta dulu (FK user_courses -> dc_courses)
    for slug in [
        "mahir-pajak-umkm-dalam-21-hari",
        "mahir-pajak-bonus-workshop",
    ] {
        db.course_meta_put(slug, slug, true).await.ok();
    }
    for email in &rows {
        db.user_put(email, &uh, "user", true).await.ok();
        for slug in [
            "mahir-pajak-umkm-dalam-21-hari",
            "mahir-pajak-bonus-workshop",
        ] {
            db.assign_add(email, slug, None).await.ok();
        }
    }
    // admin juga bisa akses semua course
    for slug in [
        "mahir-pajak-umkm-dalam-21-hari",
        "mahir-pajak-bonus-workshop",
    ] {
        db.assign_add(&admin, slug, None).await.ok();
    }
    println!("seeded {} users", rows.len());
}
