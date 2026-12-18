//! Set password semua user (role != admin) ke template "coursedbc123".
//! Default DRY-RUN; --apply untuk menulis. Admin tidak disentuh.
use dc_academy_rust::auth::hash_password;
use dc_academy_rust::db::Db;
use std::env;

const NEW_PASS: &str = "coursedbc123";

#[tokio::main]
async fn main() {
    let apply = std::env::args().skip(1).any(|a| a == "--apply");
    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect DB");

    let users = db.user_list().await;
    let targets: Vec<String> = users
        .iter()
        .filter_map(|u| {
            let email = u.get("email")?.as_str()?.to_string();
            let role = u.get("role").and_then(|r| r.as_str()).unwrap_or("user");
            if role == "admin" {
                None
            } else {
                Some(email)
            }
        })
        .collect();
    let n_admin = users.len() - targets.len();
    println!(
        "DRY-RUN: {} user akan direset (role != admin), {} admin tidak disentuh, password='{}'",
        targets.len(),
        n_admin,
        NEW_PASS
    );
    if !apply {
        for e in targets.iter().take(6) {
            println!("  {e}");
        }
        return;
    }

    let hash = hash_password(NEW_PASS).expect("hash");
    let mut ok = 0usize;
    for e in &targets {
        match db.user_put(e, &hash, "user", true).await {
            Ok(_) => ok += 1,
            Err(err) => println!("GAGAL {e}: {err}"),
        }
    }
    println!("APPLIED: {ok}/{} user direset.", targets.len());
}
