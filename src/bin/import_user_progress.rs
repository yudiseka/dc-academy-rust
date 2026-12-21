//! Import user + progress + quiz_scores + enrollment dari /tmp/user_import.json.
//! - User existing (berdasarkan email): pass_hash dipertahankan (user_put dengan hash="").
//! - User baru: pass_hash = hash acak (tidak bisa login; admin harus set password).
//! - Progress: merge dengan data existing (completed digabung, quiz_scores ambil tertinggi).
//! Idempoten. Default DRY-RUN; --apply untuk menulis.
use dc_academy_rust::auth::hash_password;
use dc_academy_rust::db::Db;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let apply = args.iter().any(|a| a == "--apply");
    let raw = fs::read_to_string("/tmp/user_import.json").expect("baca staging");
    let rows: Vec<Value> = serde_json::from_str(&raw).expect("parse staging");

    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect DB");
    let existing: HashSet<String> = db
        .user_list()
        .await
        .iter()
        .filter_map(|v| {
            v.get("email")
                .and_then(|e| e.as_str())
                .map(|s| s.to_lowercase())
        })
        .collect();

    // course slug yang valid di katalog Rust
    let valid_slugs: HashSet<String> = db
        .course_meta_all()
        .await
        .iter()
        .map(|(s, _t, _sku, _act, _aud)| s.clone())
        .collect();

    let mut n_user_new = 0usize;
    let mut n_user_exist = 0usize;
    let mut n_progress = 0usize;
    let mut n_enroll = 0usize;
    let mut n_quiz_scores = 0usize;

    #[derive(Clone)]
    struct Plan {
        email: String,
        new_user: bool,
        progress: Value,
        enroll: Vec<String>,
    }
    let mut plan: Vec<Plan> = Vec::new();

    for row in &rows {
        let email = row["email"].as_str().unwrap_or("").to_lowercase();
        if email.is_empty() {
            continue;
        }
        let is_new = !existing.contains(&email);
        let prog = &row["progress"];
        let completed: Vec<String> = prog["completed"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let scores: BTreeMap<String, u8> = prog["quiz_scores"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_u64().map(|n| (k.clone(), n as u8)))
                    .collect()
            })
            .unwrap_or_default();
        let enroll: Vec<String> = row["enroll"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .filter(|s| valid_slugs.contains(s))
                    .collect()
            })
            .unwrap_or_default();
        if completed.is_empty() && scores.is_empty() && enroll.is_empty() {
            continue;
        }

        // merge dengan progress existing
        let cur = db.progress_get(&email).await;
        let mut mc: Vec<String> = cur["completed"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        for c in &completed {
            if !mc.contains(c) {
                mc.push(c.clone());
            }
        }
        let mut ms: BTreeMap<String, u8> = cur["quiz_scores"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_u64().map(|n| (k.clone(), n as u8)))
                    .collect()
            })
            .unwrap_or_default();
        for (k, v) in &scores {
            let e = ms.entry(k.clone()).or_insert(0);
            if *v > *e {
                *e = *v;
            }
        }
        let cert = cur.get("certificate").cloned();
        let mut merged = json!({"completed": mc, "quiz_scores": ms});
        if let Some(c) = cert {
            merged["certificate"] = c;
        }

        if is_new {
            n_user_new += 1;
        } else {
            n_user_exist += 1;
        }
        n_progress += 1;
        n_enroll += enroll.len();
        n_quiz_scores += scores.len();
        plan.push(Plan {
            email,
            new_user: is_new,
            progress: merged,
            enroll,
        });
    }

    println!(
        "DRY-RUN: user_baru={} user_existing={} progress={} enroll={} quiz_scores={}",
        n_user_new, n_user_exist, n_progress, n_enroll, n_quiz_scores
    );
    if !apply {
        for p in plan.iter().take(6) {
            println!(
                "  {} new={} completed={} quiz={} enroll={:?}",
                p.email,
                p.new_user,
                p.progress["completed"].as_array().map_or(0, |a| a.len()),
                p.progress["quiz_scores"].as_object().map_or(0, |o| o.len()),
                p.enroll
            );
        }
        return;
    }

    // backup progress
    let mut backup = Vec::new();
    for (e, d) in db.progress_all().await {
        backup.push(json!({"email":e,"data":d}));
    }
    fs::write(
        "/tmp/user_import_progress_backup.json",
        serde_json::to_string(&backup).unwrap(),
    )
    .unwrap();

    for p in &plan {
        if p.new_user {
            // password acak: tidak bisa login sampai admin set password
            let seed = format!(
                "import-{}-{}",
                p.email,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let hash = hash_password(&seed).unwrap_or_default();
            db.user_put(&p.email, &hash, "user", true)
                .await
                .expect("user_put");
        }
        db.progress_put(&p.email, &p.progress)
            .await
            .expect("progress_put");
        for s in &p.enroll {
            db.assign_add(&p.email, s, None).await.expect("enroll");
        }
    }
    println!(
        "APPLIED: {} user diproses. Backup progress: /tmp/user_import_progress_backup.json",
        plan.len()
    );

    // verify
    let mut vc = 0usize;
    let mut vq = 0usize;
    let mut ve = 0usize;
    for (_e, d) in db.progress_all().await {
        vc += d["completed"].as_array().map_or(0, |a| a.len());
        vq += d["quiz_scores"].as_object().map_or(0, |o| o.len());
    }
    for (_e, _s) in db.assign_list().await {
        ve += 1;
    }
    println!(
        "VERIFY: completed={} quiz_scores={} enrollments={} users={}",
        vc,
        vq,
        ve,
        db.user_list().await.len()
    );
}
