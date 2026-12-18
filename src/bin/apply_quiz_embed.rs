//! Embed quiz ke lesson/video induk + hapus lesson Quiz terpisah + remap skor.
//! DRY-RUN default; --apply menulis. Backup penuh ke /tmp/quiz_embed_backup/.
use dc_academy_rust::db::Db;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::fs;

#[tokio::main]
async fn main() {
    let apply = std::env::args().skip(1).any(|a| a == "--apply");
    let map: Value =
        serde_json::from_str(&fs::read_to_string("/tmp/quiz_embed_map.json").expect("map"))
            .unwrap();
    let embed = map["embed"].as_object().unwrap();
    let remap: HashMap<String, Value> = serde_json::from_value(map["remap"].clone()).unwrap();

    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect DB");
    let all = db.course_override_all().await;

    let mut plan = Vec::new();
    for (slug, title, sku, lj, active) in &all {
        let mut lessons: Vec<Value> = serde_json::from_str(lj).unwrap_or_default();
        let before = lessons.len();
        // kumpulkan embed untuk course ini
        let mut add: HashMap<String, Value> = HashMap::new();
        for (key, v) in embed {
            let mut it = key.splitn(2, '|');
            if it.next() != Some(slug.as_str()) {
                continue;
            }
            if let Some(tid) = it.next() {
                add.insert(tid.to_string(), v.clone());
            }
        }
        if add.is_empty() {
            continue;
        }
        // hapus lesson Quiz, pasang quiz ke target
        lessons.retain(|l| l.get("kind").and_then(|x| x.as_str()) != Some("Quiz"));
        for l in lessons.iter_mut() {
            let id = l.get("id").and_then(|x| x.as_str()).unwrap_or("");
            if let Some(q) = add.get(id) {
                l["quiz"] = q.clone();
            }
        }
        plan.push((
            slug.clone(),
            title.clone(),
            sku.clone(),
            serde_json::to_string(&lessons).unwrap(),
            *active,
            before,
            lessons.len(),
            add.len(),
        ));
    }
    let total_removed: usize = plan.iter().map(|p| p.5 - p.6).sum();
    let total_embedded: usize = plan.iter().map(|p| p.7).sum();
    println!(
        "DRY-RUN: {} course, {} lesson Quiz dihapus, {} lesson dapat quiz embedded",
        plan.len(),
        total_removed,
        total_embedded
    );
    if !apply {
        for p in plan.iter().take(6) {
            println!("  {}: -{} quiz, +{} embed", p.0, p.5 - p.6, p.7);
        }
        return;
    }

    fs::create_dir_all("/tmp/quiz_embed_backup").unwrap();
    fs::write("/tmp/quiz_embed_backup/courses.json",
              serde_json::to_string(&all.iter().map(|(s,t,sk,l,a)|
                  json!({"slug":s,"title":t,"sku":sk,"lessons_json":l,"active":a})
              ).collect::<Vec<_>>()).unwrap()).unwrap();
    let prog = db.progress_all().await;
    fs::write(
        "/tmp/quiz_embed_backup/progress.json",
        serde_json::to_string(&prog).unwrap(),
    )
    .unwrap();

    for (slug, t, sk, lj, a, _, _, _) in &plan {
        db.course_override_put(slug, t, sk, lj, *a)
            .await
            .expect("put course");
    }

    // remap skor pada progress
    let mut changed = 0usize;
    for (email, val) in &prog {
        let mut p: Value = serde_json::from_value(val.clone()).unwrap_or_default();
        let Some(scores) = p.get("quiz_scores").and_then(|x| x.as_object()).cloned() else {
            continue;
        };
        let mut new_scores = serde_json::Map::new();
        for (old, s) in &scores {
            if let Some(info) = remap.get(old) {
                let tgt = info["target"].as_str().unwrap_or(old);
                let v = s.as_f64().unwrap_or(0.0);
                let e = new_scores.entry(tgt.to_string()).or_insert(json!(0.0));
                if v > e.as_f64().unwrap_or(0.0) {
                    *e = json!(v);
                }
            } else {
                new_scores.insert(old.clone(), s.clone());
            }
        }
        if serde_json::Value::Object(new_scores.clone()) != Value::Object(scores) {
            p["quiz_scores"] = Value::Object(new_scores);
            db.progress_put(email, &p).await.expect("put progress");
            changed += 1;
        }
    }
    println!(
        "APPLIED: {} course, {} progress diremap. Backup: /tmp/quiz_embed_backup/",
        plan.len(),
        changed
    );

    // verify
    let mut qlessons = 0;
    let mut embedded = 0;
    let mut questions = 0;
    for (_s, _t, _sk, lj, _a) in db.course_override_all().await {
        let ls: Vec<Value> = serde_json::from_str(&lj).unwrap_or_default();
        for l in ls {
            if l.get("kind").and_then(|x| x.as_str()) == Some("Quiz") {
                qlessons += 1;
            }
            if let Some(q) = l.get("quiz") {
                embedded += 1;
                questions += q
                    .get("questions")
                    .and_then(|x| x.as_array())
                    .map_or(0, |a| a.len());
            }
        }
    }
    println!(
        "VERIFY: {} lesson Quiz terpisah (harus 0), {} lesson dengan quiz embedded, {} soal",
        qlessons, embedded, questions
    );
}
