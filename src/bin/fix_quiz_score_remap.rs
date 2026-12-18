//! Remap ulang skor dari backup (perbaikan tipe u8). Baca backup progress, tulis ke DB.
use dc_academy_rust::db::Db;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::fs;

#[tokio::main]
async fn main() {
    let apply = std::env::args().skip(1).any(|a| a == "--apply");
    let map: Value =
        serde_json::from_str(&fs::read_to_string("/tmp/quiz_embed_map.json").unwrap()).unwrap();
    let remap: HashMap<String, String> = serde_json::from_value(
        serde_json::to_value(
            map["remap"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v["target"].as_str().unwrap_or(k).to_string()))
                .collect::<HashMap<_, _>>(),
        )
        .unwrap(),
    )
    .unwrap();
    let backup: Vec<(String, Value)> =
        serde_json::from_str(&fs::read_to_string("/tmp/quiz_embed_backup/progress.json").unwrap())
            .unwrap();

    let url = env::var("DATABASE_URL").unwrap();
    let db = Db::connect(&url).await.unwrap();
    let mut changed = 0;
    let mut scores = 0;
    for (email, val) in &backup {
        let mut p: Value = serde_json::from_value(val.clone()).unwrap_or_default();
        let old = match p.get("quiz_scores").and_then(|x| x.as_object()) {
            Some(o) => o.clone(),
            None => continue,
        };
        let mut new = serde_json::Map::new();
        for (k, v) in &old {
            let tgt = remap.get(k).cloned().unwrap_or_else(|| k.clone());
            let sv = v.as_u64().unwrap_or(0) as u8;
            let e = new.entry(tgt).or_insert(json!(0u8));
            if sv > e.as_u64().unwrap_or(0) as u8 {
                *e = json!(sv);
            }
            scores += 1;
        }
        if Value::Object(new.clone()) != Value::Object(old) {
            p["quiz_scores"] = Value::Object(new);
            if apply {
                db.progress_put(email, &p).await.unwrap();
            }
            changed += 1;
        }
    }
    println!(
        "{}: {} progress diubah, {} skor diproses (tipe u8 benar)",
        if apply { "APPLIED" } else { "DRY-RUN" },
        changed,
        scores
    );
}
