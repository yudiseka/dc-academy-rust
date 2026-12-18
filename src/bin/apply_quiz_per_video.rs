//! Tanam 1 quiz per video + restore quiz mandiri (tanpa video).
//! Default DRY-RUN, --apply menulis. Backup -> /tmp/quiz_per_video_backup.json
use dc_academy_rust::db::Db;
use std::{collections::HashMap, env, fs};

#[tokio::main]
async fn main() {
    let apply = env::args().skip(1).any(|a| a == "--apply");
    let map: HashMap<String, HashMap<String, serde_json::Value>> =
        serde_json::from_str(&fs::read_to_string("/tmp/quiz_per_video_order_map.json").unwrap())
            .unwrap();
    let allquiz: HashMap<String, Vec<serde_json::Value>> =
        serde_json::from_str(&fs::read_to_string("/tmp/quiz_lessons.json").unwrap()).unwrap();

    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect");
    let all = db.course_override_all().await;

    // kumpulkan id quiz yang sudah ditanam di video
    let mut used_quiz: HashMap<String, bool> = HashMap::new();
    let mut plan = Vec::new();
    let mut n_video = 0usize;
    let mut n_new_lesson = 0usize;

    for (slug, title, sku, lj, active) in &all {
        let mut lessons: Vec<serde_json::Value> = serde_json::from_str(lj).unwrap_or_default();
        let mut changed = false;
        let have: Vec<String> = lessons
            .iter()
            .filter_map(|l| l.get("id").and_then(|x| x.as_str()).map(str::to_string))
            .collect();

        for l in &mut lessons {
            let lid = match l.get("id").and_then(|x| x.as_str()) {
                Some(x) => x.to_string(),
                None => continue,
            };
            let key = format!("{}|{}", slug, lid);
            let Some(vids) = map.get(&key) else { continue };
            let Some(varr) = l.get_mut("videos").and_then(|v| v.as_array_mut()) else {
                continue;
            };
            for (vi, vm) in vids {
                let idx: usize = match vi.parse() {
                    Ok(x) => x,
                    Err(_) => continue,
                };
                if idx >= varr.len() {
                    continue;
                }
                if varr[idx].get("quiz").is_some() && !varr[idx]["quiz"].is_null() {
                    continue;
                }
                let mut q = vm.clone();
                if let Some(qid) = q.get("quiz_id").and_then(|x| x.as_str()) {
                    used_quiz.insert(qid.to_string(), true);
                }
                q.as_object_mut().map(|o| {
                    o.remove("quiz_id");
                    o.remove("quiz_title");
                });
                varr[idx]["quiz"] = q;
                n_video += 1;
                changed = true;
            }
        }

        // restore quiz mandiri: yang belum dipakai & belum ada sebagai lesson
        if let Some(qs) = allquiz.get(slug) {
            for q in qs {
                let qid = q.get("id").and_then(|x| x.as_str()).unwrap_or("");
                if used_quiz.contains_key(qid) || have.iter().any(|h| h == qid) {
                    continue;
                }
                lessons.push(q.clone());
                n_new_lesson += 1;
                changed = true;
            }
        }
        if changed {
            plan.push((
                slug.clone(),
                title.clone(),
                sku.clone(),
                serde_json::to_string(&lessons).unwrap(),
                *active,
            ));
        }
    }
    println!(
        "DRY-RUN: {} course | quiz video +{} | quiz mandiri +{}",
        plan.len(),
        n_video,
        n_new_lesson
    );
    if !apply {
        for (s, _, _, _, _) in plan.iter().take(8) {
            println!("  {s}");
        }
        return;
    }
    let backup: Vec<_> = all
        .iter()
        .map(|(s, t, sk, lj, a)| (s.clone(), t.clone(), sk.clone(), lj.clone(), *a))
        .collect();
    fs::write(
        "/tmp/quiz_per_video_backup.json",
        serde_json::to_string(&backup).unwrap(),
    )
    .unwrap();
    for (s, t, sk, lj, a) in &plan {
        db.course_override_put(s, t, sk, lj, *a).await.expect("put");
    }
    println!(
        "APPLIED: {} course. Backup /tmp/quiz_per_video_backup.json",
        plan.len()
    );

    // verify
    let mut vq = 0usize;
    let mut lq = 0usize;
    let mut questions = 0usize;
    for (_s, _t, _sk, lj, _a) in db.course_override_all().await {
        let ls: Vec<serde_json::Value> = serde_json::from_str(&lj).unwrap_or_default();
        for l in ls {
            if let Some(vs) = l.get("videos").and_then(|v| v.as_array()) {
                for v in vs {
                    if let Some(q) = v.get("quiz") {
                        vq += 1;
                        questions += q
                            .get("questions")
                            .and_then(|x| x.as_array())
                            .map_or(0, |a| a.len());
                    }
                }
            }
            if l.get("kind").and_then(|x| x.as_str()) == Some("Quiz") {
                lq += 1;
                questions += l
                    .get("quiz")
                    .and_then(|q| q.get("questions"))
                    .and_then(|x| x.as_array())
                    .map_or(0, |a| a.len());
            }
        }
    }
    println!(
        "VERIFY: {} kuis/video, {} kuis mandiri, {} soal total",
        vq, lq, questions
    );
}
