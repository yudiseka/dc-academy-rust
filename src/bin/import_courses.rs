//! Import isi course dari staging JSON ke dc_course_override + dc_courses.
//! BACA staging -> BACKUP override lama -> UPSERT (idempoten) -> VERIFY.
//! Tidak mengubah harga, tidak menyentuh wp, tidak mengirim notifikasi.
//!
//! Jalankan:
//!   cargo run --release --bin import_courses -- /tmp/staging_merged.json
//! Default: --apply tidak aktif (dry-run). Tambahkan --apply untuk menulis.
use dc_academy_rust::db::Db;
use std::collections::HashSet;
use std::env;
use std::fs;

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let verify = args.first().map(|s| s == "--verify").unwrap_or(false);
    let path = args.first().cloned().unwrap_or_default();
    let apply = args.iter().any(|a| a == "--apply");

    let url = env::var("DATABASE_URL").expect("DATABASE_URL");
    let db = Db::connect(&url).await.expect("connect DB");

    if verify {
        let rows = db.course_override_all().await;
        let (mut tv, mut tl, mut bad) = (0usize, 0usize, 0usize);
        for (slug, _t, _s, lj, _a) in &rows {
            match serde_json::from_str::<Vec<serde_json::Value>>(lj) {
                Ok(ls) => {
                    tl += ls.len();
                    tv += ls
                        .iter()
                        .map(|l| {
                            l.get("videos")
                                .and_then(|v| v.as_array())
                                .map_or(0, |a| a.len())
                        })
                        .sum::<usize>();
                }
                Err(_) => {
                    bad += 1;
                    eprintln!("JSON rusak: {slug}");
                }
            }
        }
        println!(
            "VERIFY DB: {} course, {} lesson, {} video, {} JSON rusak",
            rows.len(),
            tl,
            tv,
            bad
        );
        for (slug, title, _s, lj, _a) in &rows {
            if slug.contains("pajak") || slug.contains("sistemasi") {
                let n = serde_json::from_str::<Vec<serde_json::Value>>(lj)
                    .map(|ls| {
                        ls.iter()
                            .map(|l| {
                                l.get("videos")
                                    .and_then(|v| v.as_array())
                                    .map_or(0, |a| a.len())
                            })
                            .sum::<usize>()
                    })
                    .unwrap_or(0);
                println!("  {slug} | {title} | {n} video");
            }
        }
        return;
    }

    let raw = fs::read_to_string(&path).expect("baca staging");
    let v: serde_json::Value = serde_json::from_str(&raw).expect("parse staging JSON");
    let courses = v
        .get("courses")
        .and_then(|c| c.as_array())
        .expect("courses[]");

    let deleted: HashSet<String> = db.course_deleted().await;
    let existing: Vec<_> = db.course_override_all().await;
    println!(
        "DB sebelum: {} override, {} tombstone",
        existing.len(),
        deleted.len()
    );

    let mut ok = 0usize;
    let mut skip = 0usize;
    for c in courses {
        let slug = c.get("slug").and_then(|x| x.as_str()).unwrap_or("");
        if slug.is_empty() {
            continue;
        }
        if deleted.contains(slug) {
            println!("SKIP tombstone: {slug}");
            skip += 1;
            continue;
        }
        let title = c.get("title").and_then(|x| x.as_str()).unwrap_or(slug);
        let lessons = c.get("lessons").cloned().unwrap_or(serde_json::json!([]));
        // pastikan bisa di-parse sebagai Vec<Lesson> (kontrak dgn server.rs)
        let parsed: Result<Vec<dc_academy_rust::course::Lesson>, _> =
            serde_json::from_value(lessons.clone());
        if let Err(e) = parsed {
            println!("SKIP parse error {slug}: {e}");
            skip += 1;
            continue;
        }
        let lessons_json = serde_json::to_string(&lessons).expect("serialize lessons");
        if apply {
            db.course_meta_put(slug, title, true)
                .await
                .expect("course_meta_put");
            db.course_override_put(slug, title, "", &lessons_json, true)
                .await
                .expect("course_override_put");
        }
        ok += 1;
    }

    if apply {
        // Backup seluruh override lama ke file sebelum menulis.
        let snapshot: Vec<_> = existing
            .iter()
            .map(|(slug, title, sku, lessons_json, active)| {
                serde_json::json!({"slug":slug,"title":title,"sku":sku,"lessons_json":lessons_json,"active":active})
            })
            .collect();
        let bak = format!("{}.bak.json", path);
        fs::write(&bak, serde_json::to_string_pretty(&snapshot).unwrap()).expect("tulis backup");
        println!("Backup {} override lama -> {}", snapshot.len(), bak);

        let after = db.course_override_all().await;
        println!(
            "SELESAI apply: {} course upsert, {} skip. Override setelah: {}",
            ok,
            skip,
            after.len()
        );
    } else {
        println!("DRY-RUN: {} course siap diimport, {} skip. Tidak ada penulisan DB. Tambahkan --apply untuk eksekusi.", ok, skip);
    }
}
