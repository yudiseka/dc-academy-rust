//! Halaman UI: login, course, lesson, sertifikat. HTML minimal,无 JS pihak ketiga.
//! CSRF = nilai cookie dc_sid (session di Neon). Tidak ada rahasia di HTML selain sid sesi sendiri.
use crate::course::{Certificate, Course, Lesson, Progress};
use crate::render::esc;

fn shell(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=id><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'>\
<title>{}</title><style>body{{font:16px system-ui;margin:0;background:#fafafa;color:#111}}\
main{{max-width:760px;margin:0 auto;padding:24px}}a{{color:#0645ad}}nav a{{margin-right:12px}}\
.bar{{background:#e6e6e6;border-radius:8px;height:10px;overflow:hidden}}.bar i{{display:block;height:100%;background:#16a34a}}\
li{{margin:6px 0}}.done{{color:#16a34a}}.muted{{color:#666}}\
form{{display:inline}}button,.btn{{background:#0645ad;color:#fff;border:0;border-radius:6px;padding:8px 14px;font-size:15px;cursor:pointer;text-decoration:none;display:inline-block}}\
input{{padding:8px;border:1px solid #ccc;border-radius:6px;font-size:15px}}\
.card{{background:#fff;border:1px solid #e5e5e5;border-radius:8px;padding:16px;margin:12px 0}}</style></head><body>\
<main><nav><a href='/katalog'>Katalog</a><a href='/courses'>Course</a><a href='/login'>Login</a></nav>{}</main></body></html>",
        esc(title), body
    )
}

pub fn login_page(next: Option<&str>, error: Option<&str>) -> String {
    let next = next.unwrap_or("/courses");
    let err = error
        .map(|e| format!("<p style='color:#b91c1c'>{}</p>", esc(e)))
        .unwrap_or_default();
    shell(
        "Login Peserta",
        &format!(
            "<h1>Login Peserta</h1>{err}\
<p class=muted>Masukkan email yang terdaftar. Token akses dikirim lewat tautan campaign.</p>\
<div class=card><form method=post action=/login>\
<input type=hidden name=next value='{next}'>\
<p><label>Email<br><input type=email name=email required style='width:100%;box-sizing:border-box' autocomplete=email></label></p>\
<p><button type=submit>Masuk</button></p></form></div>",
            err = err,
            next = esc(next),
        ),
    )
}

pub fn login_done(email: &str) -> String {
    shell(
        "Login Berhasil",
        &format!(
            "<h1>Login berhasil</h1><p>Sesi: <strong>{}</strong></p>\
<p><a class=btn href='/courses'>Lihat course</a></p>",
            esc(email)
        ),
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

/// csrf = sid sesi (dari cookie). Boleh kosong untuk guest (form complete akan 403).
pub fn course_page(course: &Course, progress: &Progress, email: &str, csrf: &str) -> String {
    let pct = progress.percent(course);
    let logged_in = !email.eq_ignore_ascii_case("guest");
    let items: String = course
        .lessons
        .iter()
        .map(|l| {
            let done = progress.completed.iter().any(|c| c == &l.id);
            let mark = if done {
                "<span class=done>✓</span>"
            } else {
                "<span class=muted>○</span>"
            };
            let action = if logged_in && !done {
                format!(
                    "<form method=post action='/courses/{slug}/complete'>\
<input type=hidden name=email value='{email}'>\
<input type=hidden name=lesson_id value='{id}'>\
<input type=hidden name=csrf value='{csrf}'>\
<button type=submit>Selesai</button></form>",
                    slug = esc(&course.slug),
                    email = esc(email),
                    id = esc(&l.id),
                    csrf = esc(csrf)
                )
            } else {
                String::new()
            };
            format!(
                "<li>{mark} <a href='/courses/{slug}/lessons/{id}'>{title}</a> <small class=muted>[{kind}]</small> {action}</li>",
                slug = esc(&course.slug),
                id = esc(&l.id),
                title = esc(&l.title),
                kind = match l.kind {
                    crate::course::LessonKind::Text => "teks",
                    crate::course::LessonKind::Video => "video",
                    crate::course::LessonKind::Quiz => "kuis",
                },
                action = action
            )
        })
        .collect();
    let status = if progress.is_done(course) {
        "Selesai — memenuhi syarat sertifikat."
    } else {
        "Belum selesai."
    };
    let cert_block = if progress.certificate.is_some() {
        format!(
            "<p><a class=btn href='/courses/{}/certificate'>Lihat sertifikat</a></p>",
            esc(&course.slug)
        )
    } else if logged_in && progress.is_done(course) {
        format!(
            "<p><a class=btn href='/courses/{}/certificate'>Terbitkan & lihat sertifikat</a></p>",
            esc(&course.slug)
        )
    } else {
        String::new()
    };
    let login_note = if logged_in {
        String::new()
    } else {
        "<p class=muted>Belum login? <a href='/login'>Masuk</a> untuk menyimpan progres.</p>".to_string()
    };
    shell(
        &course.title,
        &format!(
            "<h1>{}</h1><p class=muted>Sesi: {}</p>\
<p>Progres: <strong>{}%</strong> — {}</p><div class=bar><i style='width:{}%'></i></div>\
<ul>{}</ul>{}{}{}",
            esc(&course.title),
            esc(email),
            pct,
            status,
            pct,
            items,
            cert_block,
            login_note,
            ""
        ),
    )
}

pub fn lesson_page(
    course: &Course,
    lesson: &Lesson,
    progress: &Progress,
    email: &str,
    csrf: &str,
) -> String {
    let done = progress.completed.iter().any(|c| c == &lesson.id);
    let total = course.lessons.len();
    let pct = if total == 0 { 0 } else { progress.completed.len() * 100 / total };
    let idx = lesson.order.saturating_sub(1);
    let prev = if idx > 0 { course.lessons.get(idx - 1) } else { None };
    let next = course.lessons.get(idx + 1);
    let nav = format!(
        "<div class=nav>{}<span>Halaman {} dari {}</span>{}</div>",
        prev.map(|l| format!("<a href='/courses/{s}/lessons/{id}'>← Sebelumnya</a>",
            s=esc(&course.slug), id=esc(&l.id))).unwrap_or_default(),
        lesson.order, total,
        next.map(|l| format!("<a href='/courses/{s}/lessons/{id}'>Berikutnya →</a>",
            s=esc(&course.slug), id=esc(&l.id))).unwrap_or_default(),
    );
    let action = if done {
        "<p><span class=done>✓ Sudah ditandai selesai</span></p>".to_string()
    } else if email.eq_ignore_ascii_case("guest") {
        "<p><a class=btn href='/login?next='>Login untuk menyimpan progres</a></p>".to_string()
    } else {
        format!(
            "<form method=post action='/courses/{slug}/complete'>\
<input type=hidden name=email value='{email}'>\
<input type=hidden name=lesson_id value='{id}'>\
<input type=hidden name=csrf value='{csrf}'>\
<p><button class=btn type=submit>Tandai selesai & lanjut</button></p></form>",
            slug=esc(&course.slug), email=esc(email), id=esc(&lesson.id), csrf=esc(csrf)
        )
    };
    let quiz = match &lesson.quiz {
        Some(q) => format!(
            "<div class=card><h2>Kuis</h2><p>Nilai lulus: {}</p><ol>{}</ol></div>",
            q.pass_score,
            q.questions.iter().map(|x| format!("<li>{}</li>", esc(&x.prompt))).collect::<String>()
        ),
        None => String::new(),
    };
    let video = if lesson.videos.is_empty() {
        String::new()
    } else {
        let items = lesson.videos.iter().map(|v| format!(
            "<div class=vid><h3>{}</h3><div class=frame><iframe src='https://www.youtube-nocookie.com/embed/{}' title='{}' frameborder=0 allow='accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture' allowfullscreen loading=lazy></iframe></div></div>",
            esc(&v.title), esc(&v.youtube_id), esc(&v.title)
        )).collect::<String>();
        format!("<h2>Video Materi ({})</h2>{}", lesson.videos.len(), items)
    };
    shell(
        &lesson.title,
        &format!(
            "<div class=crumb><a href='/courses'>My Courses</a> / <a href='/courses/{slug}'>{course}</a></div>\
<h1>{title}</h1>\
<p class=muted>Progres {pct}% · {order}/{total} materi</p>\
<div class=bar><span style='width:{pct}%'></span></div>\
<div class=lesson-body>{content}</div>\
{video}{quiz}{nav}{action}",
            slug=esc(&course.slug), course=esc(&course.title), title=esc(&lesson.title),
            pct=pct, order=lesson.order, total=total,
            content=lesson.content_html,
            video=video, quiz=quiz, nav=nav, action=action
        ),
    )
}

pub fn certificate_page(cert: &Certificate, course_title: &str) -> String {
    shell(
        "Sertifikat",
        &format!(
            "<div class=card><h1>Sertifikat Penyelesaian</h1>\
<p>Diberikan kepada <strong>{}</strong></p>\
<p>Untuk course <strong>{}</strong></p>\
<p>Kode verifikasi: <strong>{}</strong></p>\
<p class=muted>Diterbitkan {} (UTC)</p></div>\
<p><a href='/courses'>Kembali ke course</a></p>",
            esc(&cert.user_email),
            esc(course_title),
            esc(&cert.code),
            cert.issued_at
        ),
    )
}
