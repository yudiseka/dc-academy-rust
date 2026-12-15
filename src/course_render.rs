//! Render halaman course & progres. HTML minimal, tanpa JS pihak ketiga.
use crate::course::{Course, Progress};
use crate::render::esc;

fn shell(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=id><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'>\
<title>{}</title><style>body{{font:16px system-ui;margin:0;background:#fafafa;color:#111}}\
main{{max-width:760px;margin:0 auto;padding:24px}}a{{color:#0645ad}}nav a{{margin-right:12px}}\
.bar{{background:#e6e6e6;border-radius:8px;height:10px;overflow:hidden}}.bar i{{display:block;height:100%;background:#16a34a}}\
li{{margin:6px 0}}.done{{color:#16a34a}}.muted{{color:#666}}</style></head><body>\
<main><nav><a href='/katalog'>Katalog</a><a href='/courses'>Course</a></nav>{}</main></body></html>",
        esc(title),
        body
    )
}

pub fn course_list(courses: &[Course], warning: Option<&str>) -> String {
    let note = warning
        .map(|w| format!("<p class=muted>Catatan: {}</p>", esc(w)))
        .unwrap_or_default();
    let items: String = courses
        .iter()
        .map(|c| {
            format!(
                "<li><a href='/courses/{0}'>{1}</a> — {2} lesson</li>",
                esc(&c.slug),
                esc(&c.title),
                c.total()
            )
        })
        .collect();
    shell(
        "Daftar Course",
        &format!("<h1>Daftar Course</h1>{note}<ul>{items}</ul>"),
    )
}

pub fn course_page(course: &Course, progress: &Progress, email: &str) -> String {
    let pct = progress.percent(course);
    let items: String = course
        .lessons
        .iter()
        .map(|l| {
            let mark = if progress.completed.iter().any(|c| c == &l.id) {
                "<span class=done>✓</span>"
            } else {
                "<span class=muted>○</span>"
            };
            format!(
                "<li>{mark} <a href='/courses/{slug}/lessons/{id}'>{title}</a> <small class=muted>[{kind}]</small></li>",
                slug = esc(&course.slug),
                id = esc(&l.id),
                title = esc(&l.title),
                kind = match l.kind {
                    crate::course::LessonKind::Text => "teks",
                    crate::course::LessonKind::Video => "video",
                    crate::course::LessonKind::Quiz => "kuis",
                }
            )
        })
        .collect();
    let status = if progress.is_done(course) {
        "Selesai — memenuhi syarat sertifikat (belum diterbitkan)."
    } else {
        "Belum selesai."
    };
    shell(
        &course.title,
        &format!(
            "<h1>{}</h1><p class=muted>Sesi: {}</p><p>Progres: <strong>{}%</strong> — {}</p>\
<div class=bar><i style='width:{}%'></i></div><ol>{}</ol>",
            esc(&course.title),
            esc(email),
            pct,
            status,
            pct,
            items
        ),
    )
}
