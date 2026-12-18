//! Hapus Lesson.quiz gabungan lama pada lesson yang video-videonya sudah punya quiz.
//! Default DRY-RUN; --apply menulis. Backup -> /tmp/quiz_dup_cleanup_backup.json
use dc_academy_rust::db::Db;
use std::{env, fs};

#[tokio::main]
async fn main() {
    let apply = env::args().skip(1).any(|a| a == "--apply");
    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect");
    let all = db.course_override_all().await;
    let mut plan = Vec::new();
    let mut removed = 0usize;
    for (s, t, sk, lj, a) in &all {
        let mut ls: Vec<serde_json::Value> = serde_json::from_str(lj).unwrap_or_default();
        let mut changed = false;
        for l in &mut ls {
            let has_vquiz = l
                .get("videos")
                .and_then(|v| v.as_array())
                .map_or(false, |vs| {
                    vs.iter()
                        .any(|v| v.get("quiz").is_some() && !v["quiz"].is_null())
                });
            if has_vquiz && l.get("quiz").is_some() && !l["quiz"].is_null() {
                if let Some(o) = l.as_object_mut() {
                    o.remove("quiz");
                    removed += 1;
                    changed = true;
                }
            }
        }
        if changed {
            plan.push((
                s.clone(),
                t.clone(),
                sk.clone(),
                serde_json::to_string(&ls).unwrap(),
                *a,
            ));
        }
    }
    println!(
        "DRY-RUN: {} course, {} quiz gabungan akan dihapus",
        plan.len(),
        removed
    );
    if !apply {
        return;
    }
    let backup: Vec<_> = all
        .iter()
        .map(|(s, t, sk, lj, a)| (s.clone(), t.clone(), sk.clone(), lj.clone(), *a))
        .collect();
    fs::write(
        "/tmp/quiz_dup_cleanup_backup.json",
        serde_json::to_string(&backup).unwrap(),
    )
    .unwrap();
    for (s, t, sk, lj, a) in &plan {
        db.course_override_put(s, t, sk, lj, *a).await.expect("put");
    }
    println!("APPLIED. Backup /tmp/quiz_dup_cleanup_backup.json");
}
