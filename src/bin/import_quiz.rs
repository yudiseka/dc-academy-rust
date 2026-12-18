//! Tambah lesson Quiz dari /tmp/quiz_lessons.json ke dc_course_override.
//! Idempoten:skip lesson id yang sudah ada. Default DRY-RUN; --apply untuk menulis.
use dc_academy_rust::db::Db;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let apply = args.iter().any(|a| a == "--apply");
    let raw = fs::read_to_string("/tmp/quiz_lessons.json").expect("baca quiz staging");
    let quiz: HashMap<String, Vec<serde_json::Value>> =
        serde_json::from_str(&raw).expect("parse quiz");

    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect DB");
    let all = db.course_override_all().await;

    let mut plan = Vec::new();
    let mut total_add = 0usize;
    for (slug, _t, _sku, lj, active) in &all {
        let adds = match quiz.get(slug) {
            Some(v) => v,
            None => continue,
        };
        let mut lessons: Vec<serde_json::Value> = serde_json::from_str(lj).unwrap_or_default();
        let have: HashSet<String> = lessons
            .iter()
            .filter_map(|l| l.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()))
            .collect();
        let mut n = 0;
        for q in adds {
            let id = q.get("id").and_then(|x| x.as_str()).unwrap_or("");
            if id.is_empty() || have.contains(id) {
                continue;
            }
            lessons.push(q.clone());
            n += 1;
        }
        if n == 0 {
            continue;
        }
        total_add += n;
        plan.push((
            slug.clone(),
            _t.clone(),
            _sku.clone(),
            serde_json::to_string(&lessons).unwrap(),
            *active,
            n,
        ));
    }
    println!(
        "DRY-RUN: {} course, {} quiz lesson baru",
        plan.len(),
        total_add
    );
    if !apply {
        for (s, _t, _sk, _lj, _a, n) in plan.iter().take(10) {
            println!("  {s}: +{n} quiz");
        }
        return;
    }
    let backup: Vec<_> = all
        .iter()
        .map(|(s, t, sk, lj, a)| (s.clone(), t.clone(), sk.clone(), lj.clone(), *a))
        .collect();
    fs::write(
        "/tmp/quiz_import_backup.json",
        serde_json::to_string(&backup).unwrap(),
    )
    .unwrap();
    for (slug, t, sk, lj, a, _n) in &plan {
        db.course_override_put(slug, t, sk, lj, *a)
            .await
            .expect("put");
    }
    println!(
        "APPLIED: {} course diupdate. Backup: /tmp/quiz_import_backup.json",
        plan.len()
    );

    // verify
    let mut tq = 0usize;
    let mut qlessons = 0usize;
    for (_s, _t, _sk, lj, _a) in db.course_override_all().await {
        let ls: Vec<serde_json::Value> = serde_json::from_str(&lj).unwrap_or_default();
        for l in ls {
            if l.get("kind").and_then(|x| x.as_str()) == Some("Quiz") {
                qlessons += 1;
                tq += l
                    .get("quiz")
                    .and_then(|q| q.get("questions"))
                    .and_then(|q| q.as_array())
                    .map_or(0, |a| a.len());
            }
        }
    }
    println!("VERIFY: {} lesson Quiz, {} pertanyaan", qlessons, tq);
}
