//! Halaman UI area peserta & admin: login, course, lesson, progres, sertifikat.
//! Seluruh tampilan memakai design system terpusat di `crate::design`.
use crate::course::{Certificate, Course, Lesson, Progress};
use crate::design::{breadcrumb, progress_bar, shell};
use crate::render::esc;

/// Kerangka halaman standar. `active` = home|courses|progress|admin.
pub fn render_shell(title: &str, body: &str, email: Option<&str>, is_admin: bool) -> String {
    shell(title, body, email, is_admin, "home")
}

pub fn render_shell_active(
    title: &str,
    body: &str,
    email: Option<&str>,
    is_admin: bool,
    active: &str,
) -> String {
    shell(title, body, email, is_admin, active)
}

pub fn login_page(next: Option<&str>, error: Option<&str>) -> String {
    let next = next.unwrap_or("/courses");
    let err = error
        .map(|e| format!("<div class='alert warn'>{}</div>", esc(e)))
        .unwrap_or_default();
    let body = format!(
        "<div class='pagehead'><div><span class=tag>Akses peserta</span><h1>Masuk ke akun Anda</h1><p>Gunakan email dan password yang diberikan admin.</p></div></div>\
{err}<div class='card formcard'>\
<form method=post action=/login>\
<input type=hidden name=next value='{next}'>\
<div class=field><label for=email>Email</label><input id=email type=email name=email required autocomplete=email placeholder='nama@email.com'></div>\
<div class=field><label for=password>Kata sandi</label><input id=password type=password name=password required autocomplete=current-password placeholder='••••••••'></div>\
<button class='btn block' type=submit>Masuk →</button>\
</form><p class=small muted style='margin-top:14px'>Lupa kata sandi? Hubungi admin melalui tombol Bantuan.</p></div>",
        err = err, next = esc(next)
    );
    render_shell("Masuk", &body, None, false)
}

pub fn login_done(email: &str) -> String {
    render_shell(
        "Login Berhasil",
        &format!(
            "<div class='card formcard'><h1>Anda sudah masuk ✓</h1><p>Sesi aktif sebagai <strong>{}</strong>.</p>\
<p><a class='btn' href='/courses'>Lihat kursus saya →</a></p></div>",
            esc(email)
        ),
        Some(email), false,
    )
}

pub fn course_list(
    courses: &[Course],
    warning: Option<&str>,
    progress: Option<&crate::course::Progress>,
    email: &str,
    is_admin: bool,
) -> String {
    let note = warning
        .map(|w| format!("<div class='alert warn'>{}</div>", esc(w)))
        .unwrap_or_default();

    if courses.is_empty() {
        let body = format!(
            "<div class='pagehead'><div><span class=tag>Pembelajaran</span><h1>Kursus saya</h1><p>Belum ada kursus yang diberikan kepada akun ini.</p></div></div>{note}\
<div class='empty'><span class=ic>▤</span><b>Belum ada kursus</b><p>Hubungi admin untuk mendapatkan akses kursus.</p>\
<a class='btn ghost' href='/'>Kembali ke beranda</a></div>",
            note = note
        );
        return render_shell_active("Kursus Saya", &body, Some(email), is_admin, "courses");
    }

    let cards: String = courses.iter().map(|c| {
        let pct = progress.map(|p| p.percent(c)).unwrap_or(0);
        let done = c.lessons.iter().filter(|l| progress.map(|p| p.completed.iter().any(|x| x == &l.id)).unwrap_or(false)).count();
        let total = c.total();
        let nv = c.lessons.iter().map(|l| l.videos.len()).sum::<usize>();
        let status = if pct >= 100 {
            "<span class='badge ok'>Selesai</span>"
        } else if done > 0 {
            "<span class='badge info'>Sedang berjalan</span>"
        } else {
            "<span class='badge'>Belum dimulai</span>"
        };
        let cta = if pct >= 100 { "Lihat sertifikat" } else if done > 0 { "Lanjutkan belajar" } else { "Mulai belajar" };
        format!(
            "<article class='card'><div class='sec-title'><span class=tag>Kursus</span>{status}</div>\
<h3><a href='/courses/{slug}'>{title}</a></h3>\
<p class=small muted>{total} materi · {nv} video</p>\
{progress}<p><a class='btn sm' href='/courses/{slug}'>{cta} →</a></p></article>",
            slug = esc(&c.slug), title = esc(&c.title), status = status,
            total = total, nv = nv, progress = progress_bar(pct), cta = cta
        )
    }).collect();

    let body = format!(
        "<div class='pagehead'><div><span class=tag>Pembelajaran</span><h1>Kursus saya</h1>\
<p>Pilih kursus untuk melihat materi dan melanjutkan belajar.</p></div>\
<a class='btn ghost' href='/progress'>Lihat progres →</a></div>{note}<div class=grid>{cards}</div>",
        note = note,
        cards = cards
    );
    render_shell_active("Kursus Saya", &body, Some(email), is_admin, "courses")
}

/// csrf = sid sesi (dari cookie). Boleh kosong untuk guest (form complete akan 403).
pub fn course_page(
    course: &Course,
    progress: &Progress,
    email: &str,
    csrf: &str,
    is_admin: bool,
) -> String {
    let pct = progress.percent(course);
    let logged_in = !email.eq_ignore_ascii_case("guest");
    let crumb = breadcrumb(&[
        ("Beranda", "/".to_string()),
        ("Kursus saya", "/courses".to_string()),
        (course.title.as_str(), String::new()),
    ]);

    let items: String = course.lessons.iter().map(|l| {
        let done = progress.completed.iter().any(|c| c == &l.id);
        let mark = if done {
            "<span class='lesson-mark done'>✓</span>"
        } else {
            "<span class='lesson-mark'>○</span>"
        };
        let kind = match l.kind {
            crate::course::LessonKind::Text => "Materi teks",
            crate::course::LessonKind::Video => "Materi video",
            crate::course::LessonKind::Quiz => "Kuis",
        };
        let nv = l.videos.len();
        let badge = if done { "<span class='badge ok'>Selesai</span>".to_string() } else { String::new() };
        let action = if logged_in && !done {
            format!(
                "<form method=post action='/courses/{slug}/complete' style='flex:none'>\
<input type=hidden name=email value='{email}'>\
<input type=hidden name=lesson_id value='{id}'>\
<input type=hidden name=csrf value='{csrf}'>\
<button class='btn sm ghost' type=submit title='Tandai materi ini selesai'>✓ Selesai</button></form>",
                slug = esc(&course.slug), email = esc(email), id = esc(&l.id), csrf = esc(csrf)
            )
        } else { String::new() };
        let videos: String = if nv == 0 {
            "<li class=muted style='font-size:13px'>Tidak ada video pada materi ini.</li>".to_string()
        } else {
            l.videos.iter().enumerate().map(|(vi, v)| {
                format!(
                    "<li><a href='/courses/{slug}/lessons/{id}/videos/{vi}'>▶ {title}</a> <span class=muted>· video {n} dari {tot}</span></li>",
                    slug = esc(&course.slug), id = esc(&l.id), vi = vi,
                    title = esc(&v.title), n = vi + 1, tot = nv
                )
            }).collect()
        };
        format!(
            "<li class=lesson-item>{mark}<div class=lesson-main>\
<b><a href='/courses/{slug}/lessons/{id}'>{title}</a></b>\
<small>{kind} · {nv} video</small>\
<ul class=lesson-videos>{videos}</ul></div>{badge}{action}</li>",
            mark = mark, slug = esc(&course.slug), id = esc(&l.id),
            title = esc(&l.title), kind = kind, nv = nv, videos = videos,
            badge = badge, action = action
        )
    }).collect();

    let status = if progress.is_done(course) {
        "<span class='badge ok'>Selesai — memenuhi syarat sertifikat</span>"
    } else {
        "<span class='badge info'>Sedang berjalan</span>"
    };
    let cert_block = if progress.certificate.is_some() {
        format!(
            "<p><a class='btn sec' href='/courses/{}/certificate'>Lihat sertifikat →</a></p>",
            esc(&course.slug)
        )
    } else if logged_in && progress.is_done(course) {
        format!("<p><a class='btn' href='/courses/{}/certificate'>Terbitkan & lihat sertifikat →</a></p>", esc(&course.slug))
    } else {
        String::new()
    };
    let login_note = if logged_in {
        String::new()
    } else {
        "<div class='alert info'>Belum masuk? <a href='/login'>Masuk</a> untuk menyimpan progres belajar Anda.</div>".to_string()
    };

    let body = format!(
        "{crumb}<div class='pagehead'><div><span class=tag>Kursus</span><h1>{title}</h1>\
<p>Sesi aktif: <strong>{email}</strong></p></div>{status}</div>\
<div class=card><div class='sec-title'><h2>Progres belajar</h2><span class=badge>{done}/{total} materi</span></div>\
{progress}</div>\
<div class=card><div class='sec-title'><h2>Daftar materi</h2></div>\
<ul class=lesson-list>{items}</ul></div>{cert_block}{login_note}",
        crumb = crumb, title = esc(&course.title), email = esc(email), status = status,
        done = course.lessons.iter().filter(|l| progress.completed.iter().any(|c| c == &l.id)).count(),
        total = course.total(), progress = progress_bar(pct), items = items,
        cert_block = cert_block, login_note = login_note
    );
    render_shell_active(&course.title, &body, Some(email), is_admin, "courses")
}

/// Form kuis reusable. video_idx=Some(i) => kuis video; None => kuis lesson mandiri.
fn quiz_form(
    course: &Course,
    email: &str,
    csrf: &str,
    lesson_id: &str,
    q: &crate::course::Quiz,
    score_key: &str,
    video_idx: Option<usize>,
    progress: &Progress,
) -> String {
    let prev_score = progress.quiz_scores.get(score_key).copied().unwrap_or(0);
    let qs = q.questions.iter().enumerate().map(|(i, x)| {
        let opts = x.options.iter().enumerate().map(|(j, o)| format!(
            "<label style='display:block;margin:4px 0'><input type=radio name=q{} value='{}'> {}</label>",
            i, j, esc(o))).collect::<String>();
        format!("<li style='margin-bottom:12px'><b>{}</b>{}</li>", esc(&x.prompt), opts)
    }).collect::<String>();
    let guest = email.eq_ignore_ascii_case("guest");
    let action = if guest {
        "<p class=muted>Login untuk mengerjakan kuis.</p>".to_string()
    } else {
        let vfield = video_idx
            .map(|i| format!("<input type=hidden name=video_idx value='{}'>", i))
            .unwrap_or_default();
        format!(
            "<form method=post action='/courses/{slug}/quiz'>\
<input type=hidden name=email value='{email}'>\
<input type=hidden name=lesson_id value='{lid}'>\
{vfield}\
<input type=hidden name=csrf value='{csrf}'>\
<input type=hidden name=answers id='qa_{key}' value=''>\
<ol>{qs}</ol><button class=btn type=submit onclick=\"var a=[];for(var i=0;i<{n};i++){{var v=document.querySelector('input[name=q'+i+']:checked');a.push(v?v.value:'-1');}}document.getElementById('qa_{key}').value=a.join(',');return true;\">Kirim Jawaban</button></form>",
            slug=esc(&course.slug), email=esc(email), lid=esc(lesson_id), vfield=vfield,
            csrf=esc(csrf), key=score_key.replace('#',"_"), qs=qs, n=q.questions.len())
    };
    format!(
        "<div class=card><h2>Kuis{}</h2><p>Nilai lulus: {} · {} soal{}</p>{action}</div>",
        if video_idx.is_some() { " Video" } else { "" },
        q.pass_score,
        q.questions.len(),
        if prev_score > 0 {
            format!(" · Nilai kamu: {}%", prev_score)
        } else {
            String::new()
        },
        action = action
    )
}

pub fn lesson_page(
    course: &Course,
    lesson: &Lesson,
    progress: &Progress,
    email: &str,
    csrf: &str,
    is_admin: bool,
    video_idx: Option<usize>,
) -> String {
    let done = progress.completed.iter().any(|c| c == &lesson.id);
    let total = course.lessons.len();
    let pct = progress.percent(course);
    let idx = lesson.order.saturating_sub(1);
    let prev = if idx > 0 {
        course.lessons.get(idx - 1)
    } else {
        None
    };
    let next = course.lessons.get(idx + 1);
    let nav = format!(
        "<div class=videonav>{}<span>Halaman {} dari {}</span>{}</div>",
        prev.map(|l| format!(
            "<a href='/courses/{s}/lessons/{id}'>← Sebelumnya</a>",
            s = esc(&course.slug),
            id = esc(&l.id)
        ))
        .unwrap_or_default(),
        lesson.order,
        total,
        next.map(|l| format!(
            "<a href='/courses/{s}/lessons/{id}'>Berikutnya →</a>",
            s = esc(&course.slug),
            id = esc(&l.id)
        ))
        .unwrap_or_default(),
    );
    let action = if done {
        "<div class='alert ok'>✓ Materi ini sudah ditandai selesai.</div>".to_string()
    } else if email.eq_ignore_ascii_case("guest") {
        "<div class='alert info'>Masuk untuk menyimpan progres belajar. <a class='btn sm' href='/login?next=%2Fcourses'>Masuk →</a></div>".to_string()
    } else {
        format!(
            "<form method=post action='/courses/{slug}/complete'>\
<input type=hidden name=email value='{email}'>\
<input type=hidden name=lesson_id value='{id}'>\
<input type=hidden name=csrf value='{csrf}'>\
<p><button class=btn type=submit>Selesaikan materi ini →</button></p></form>",
            slug = esc(&course.slug),
            email = esc(email),
            id = esc(&lesson.id),
            csrf = esc(csrf)
        )
    };
    let quiz = match &lesson.quiz {
        Some(q) => quiz_form(
            course, email, csrf, &lesson.id, q, &lesson.id, None, progress,
        ),
        None => String::new(),
    };
    let nv = lesson.videos.len();
    let cur = video_idx.unwrap_or(0).min(nv.saturating_sub(1));
    let base = format!("/courses/{}/lessons/{}", esc(&course.slug), esc(&lesson.id));
    let (video, video_nav) = if nv == 0 {
        (String::new(), String::new())
    } else {
        let v = &lesson.videos[cur];
        let ids = format!("'{}'", esc(&v.youtube_id));
        let tracked = !email.eq_ignore_ascii_case("guest") && !csrf.is_empty();
        let flag = if tracked { "true" } else { "false" };
        let js = r#"<script>
var DCV={list:[__LIST__],p:null,last:0,track:__TRACK__,csrf:'__CSRF__',email:'__EMAIL__'};
function onYouTubeIframeAPIReady(){
  DCV.p=new YT.Player('ytp',{videoId:DCV.list[0],playerVars:{modestbranding:1,rel:0}});
  setInterval(function(){
    if(!DCV.track||!DCV.p||!DCV.p.getCurrentTime)return;
    var c=Math.floor(DCV.p.getCurrentTime());
    if(c>DCV.last&&c-DCV.last<=10){var d=c-DCV.last;DCV.last=c;
      fetch('/watch',{method:'POST',credentials:'same-origin',headers:{'Content-Type':'application/x-www-form-urlencoded'},
        body:new URLSearchParams({email:DCV.email,video_id:DCV.list[0],csrf:DCV.csrf,seconds:d})});}
    else DCV.last=c;
  },5000);
}
</script>
<script src='https://www.youtube.com/iframe_api' async></script>"#;
        let script = js
            .replace("__LIST__", &ids)
            .replace("__TRACK__", flag)
            .replace("__CSRF__", &esc(csrf))
            .replace("__EMAIL__", &esc(email));
        let vnav = format!(
            "<div class=videonav>{}<span>Video {} dari {}</span>{}</div>",
            if cur > 0 {
                format!("<a href='{base}/videos/{}'>← Video sebelumnya</a>", cur - 1)
            } else {
                String::new()
            },
            cur + 1,
            nv,
            if cur + 1 < nv {
                format!("<a href='{base}/videos/{}'>Video berikutnya →</a>", cur + 1)
            } else if let Some(nl) = next {
                format!(
                    "<a href='/courses/{}/lessons/{}'>Materi berikutnya →</a>",
                    esc(&course.slug),
                    esc(&nl.id)
                )
            } else {
                String::new()
            },
        );
        let vquiz = v
            .quiz
            .as_ref()
            .map(|q| {
                quiz_form(
                    course,
                    email,
                    csrf,
                    &lesson.id,
                    q,
                    &format!("{}#{}", lesson.id, cur),
                    Some(cur),
                    progress,
                )
            })
            .unwrap_or_default();
        (
            format!("<h2>Video materi</h2><h3>{}</h3><div class='card'><div class=frame><div id='ytp' class='ytbox'></div></div></div>{}{}", esc(&v.title), script, vquiz),
            vnav,
        )
    };
    let crumb = breadcrumb(&[
        ("Kursus saya", "/courses".to_string()),
        (course.title.as_str(), format!("/courses/{}", course.slug)),
        (lesson.title.as_str(), String::new()),
    ]);
    let body = format!(
        "{crumb}<div class='pagehead'><div><span class=tag>Materi {order} dari {total}</span><h1>{title}</h1></div>\
<span class=badge>{status}</span></div>\
<div class='card'>{progress}<div class=lesson-body style='margin-top:18px'>{content}</div></div>\
{video}{video_nav}{quiz}{nav}{action}",
        crumb=crumb, order=lesson.order, total=total, title=esc(&lesson.title),
        status=if done { "Selesai" } else { "Belum selesai" },
        progress=progress_bar(pct), content=lesson.content_html,
        video=video, video_nav=video_nav, quiz=quiz, nav=nav, action=action
    );
    render_shell_active(&lesson.title, &body, Some(email), is_admin, "courses")
}

pub fn certificate_page(
    cert: &Certificate,
    course_title: &str,
    email: Option<&str>,
    is_admin: bool,
) -> String {
    let crumb = breadcrumb(&[
        ("Kursus saya", "/courses".to_string()),
        ("Sertifikat", String::new()),
    ]);
    let body = format!(
        "{crumb}<div class='pagehead'><div><span class=tag>Dokumen</span><h1>Sertifikat Penyelesaian</h1>\
<p>Diberikan sebagai bukti bahwa peserta telah menyelesaikan seluruh materi kursus.</p></div></div>\
<div class='card' style='border-top:5px solid var(--accent)'><h2>{title}</h2>\
<p>Diberikan kepada <strong>{who}</strong></p>\
<p>Untuk kursus <strong>{course}</strong></p>\
<div class='alert ok'>✓ Status valid · Kode verifikasi: <strong>{code}</strong></div>\
<p class=muted class=small>Diterbitkan {issued} (UTC)</p></div>\
<p><a class='btn sec' href='/courses'>Kembali ke kursus →</a></p>",
        crumb=crumb, title=esc(course_title), who=esc(&cert.user_email),
        course=esc(course_title), code=esc(&cert.code), issued=cert.issued_at
    );
    render_shell_active("Sertifikat", &body, email, is_admin, "courses")
}

pub fn admin_page(
    email: &str,
    rows: &[(String, serde_json::Value)],
    courses: &[Course],
    watch: &[(String, String, String, i64)],
) -> String {
    let total_lessons: usize = courses.iter().map(|c| c.total()).sum();
    let done_all: usize = rows
        .iter()
        .map(|(_, v)| {
            serde_json::from_value::<crate::course::Progress>(v.clone())
                .map(|p| p.completed.len())
                .unwrap_or(0)
        })
        .sum();
    // index youtube_id -> (judul course, judul video)
    let mut vidx: std::collections::HashMap<&str, (&str, &str)> = std::collections::HashMap::new();
    for c in courses {
        for l in &c.lessons {
            for v in &l.videos {
                vidx.entry(&v.youtube_id).or_insert((&c.title, &v.title));
            }
        }
    }
    let watch_rows: String = watch
        .iter()
        .map(|(e, w, vid, sec)| {
            let h = sec / 3600;
            let m = (sec % 3600) / 60;
            let (cname, vname) = vidx
                .get(vid.as_str())
                .copied()
                .unwrap_or(("(course tidak ditemukan)", "(video tidak ditemukan)"));
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} mnt {} dtk</td></tr>",
                esc(e),
                esc(w),
                esc(cname),
                esc(vname),
                h * 60 + m,
                sec % 60
            )
        })
        .collect();
    let subnav = crate::design::admin_subnav("users");
    let watch_table = if watch.is_empty() {
        "<div class='empty'><span class=ic>▤</span><b>Belum ada durasi tonton tercatat.</b></div>"
            .to_string()
    } else {
        format!("<div class=table-wrap><table class=tbl><thead><tr><th>Email</th><th>Minggu</th><th>Course</th><th>Video</th><th>Durasi</th></tr></thead><tbody>{}</tbody></table></div>", watch_rows)
    };
    render_shell("Admin — Progres Peserta", &format!(
        "{subnav}\
<div class=sec><div class=sec-h><h2>Progres Seluruh Peserta</h2><span class=see>{email}</span></div>\
<div class=cards><div class=card><div class=sub>Peserta terdaftar</div><h3>{users}</h3></div>\
<div class=card><div class=sub>Total lesson diselesaikan</div><h3>{done}</h3></div>\
<div class=card><div class=sub>Total lesson tersedia</div><h3>{total}</h3></div></div></div>\
<div class=sec><div class=sec-h><h2>Durasi Tonton Video per Minggu</h2><span class=see>Week = Senin UTC</span></div>{watch_table}</div>",
        subnav=subnav, email=esc(email), users=rows.len(), done=done_all, total=total_lessons, watch_table=watch_table), Some(email), true)
}

/// Halaman progres pribadi user (HTML, bukan JSON).
pub fn progress_page(
    courses: &[Course],
    progress: &Progress,
    email: &str,
    is_admin: bool,
) -> String {
    let rows: String = courses.iter().map(|c| {
        let pct = progress.percent(c);
        let done = c.lessons.iter().filter(|l| progress.completed.iter().any(|x| x == &l.id)).count();
        let total = c.total();
        let cert = if pct >= 100 { "<span class='badge ok'>✓ Sertifikat</span>" } else { "<span class=badge>Belum</span>" };
        format!(
            "<tr><td><b><a href='/courses/{slug}'>{title}</a></b></td><td>{done}/{total} materi</td>\
<td style='width:30%'>{progress}</td><td><b>{pct}%</b></td><td>{cert}</td></tr>",
            slug=esc(&c.slug), title=esc(&c.title), done=done, total=total,
            progress=progress_bar(pct), pct=pct, cert=cert
        )
    }).collect();
    let avg = if courses.is_empty() {
        0
    } else {
        courses
            .iter()
            .map(|c| progress.percent(c) as u32)
            .sum::<u32>()
            / courses.len() as u32
    };
    let body = format!(
        "<div class='pagehead'><div><span class=tag>Pembelajaran</span><h1>Progres belajar saya</h1>\
<p>Ringkasan penyelesaian kursus untuk akun <strong>{email}</strong>.</p></div></div>\
<div class='grid' style='grid-template-columns:repeat(auto-fit,minmax(180px,1fr));margin-bottom:20px'>\
<div class=card><span class=tag>Rata-rata</span><h2 style='margin:6px 0 0'>{avg}%</h2><p class=small muted>Dari {n} kursus</p></div>\
<div class=card><span class=tag>Selesai</span><h2 style='margin:6px 0 0'>{fin}</h2><p class=small muted>Kursus tuntas</p></div>\
<div class=card><span class=tag>Sedang berjalan</span><h2 style='margin:6px 0 0'>{run}</h2><p class=small muted>Masih diproses</p></div></div>\
<div class=card><div class=sec-title><h2>Detail per kursus</h2></div>\
<div class=table-wrap><table class=tbl><thead><tr><th>Kursus</th><th>Materi</th><th>Progres</th><th>Persentase</th><th>Status</th></tr></thead>\
<tbody>{rows}</tbody></table></div></div>",
        email=esc(email), avg=avg, n=courses.len(),
        fin=courses.iter().filter(|c| progress.percent(c) >= 100).count(),
        run=courses.iter().filter(|c| { let p=progress.percent(c); p>0 && p<100 }).count(),
        rows=rows
    );
    render_shell_active("Progres Saya", &body, Some(email), is_admin, "progress")
}

/// Halaman tabel progres seluruh peserta, dengan filter email + course.
pub fn admin_progress_page(
    email: &str,
    rows: &[(String, serde_json::Value)],
    courses: &[Course],
    flt_emails: &[String],
    flt_slugs: &[String],
) -> String {
    let mut emails: Vec<&str> = rows.iter().map(|(e, _)| e.as_str()).collect();
    emails.sort();
    emails.dedup();
    let sel = |v: &str, list: &[String]| {
        if list.iter().any(|x| x == v) {
            " selected"
        } else {
            ""
        }
    };
    let email_opts = emails
        .iter()
        .map(|e| {
            format!(
                "<option value='{}'{}>{}</option>",
                esc(e),
                sel(e, flt_emails),
                esc(e)
            )
        })
        .collect::<String>();
    let course_opts = courses
        .iter()
        .map(|c| {
            format!(
                "<option value='{}'{}>{}</option>",
                esc(&c.slug),
                sel(&c.slug, flt_slugs),
                esc(&c.title)
            )
        })
        .collect::<String>();
    let empty_hint = if flt_emails.is_empty() && flt_slugs.is_empty() {
        "<span class=muted>(kosong = semua)</span>"
    } else {
        ""
    };

    let shown_courses: Vec<&Course> = courses
        .iter()
        .filter(|c| flt_slugs.is_empty() || flt_slugs.iter().any(|s| s == &c.slug))
        .collect();
    let heads = shown_courses
        .iter()
        .map(|c| format!("<th>{}</th>", esc(&c.title)))
        .collect::<String>();
    let body = rows
        .iter()
        .filter(|(e, _)| flt_emails.is_empty() || flt_emails.iter().any(|x| x == e))
        .map(|(e, v)| {
            let p: crate::course::Progress = serde_json::from_value(v.clone()).unwrap_or_default();
            let cells = shown_courses
                .iter()
                .map(|c| {
                    let n = p.percent(c);
                    let cls = if n >= 100 {
                        "full"
                    } else if n > 0 {
                        "part"
                    } else {
                        "none"
                    };
                    format!("<td class=num><span class='pctcell {cls}'>{n}%</span></td>")
                })
                .collect::<String>();
            format!(
                "<tr><td>{}</td>{}<td><b>{}</b></td></tr>",
                esc(e),
                cells,
                p.completed.len()
            )
        })
        .collect::<String>();

    let html = format!(
        "{subnav}<div class=sec><div class=sec-h><h2>Tabel Progres Peserta</h2><span class=see>{email}</span></div>\
<form method=get action='/admin/progress' class=filterform>\
<label>Email (bisa pilih banyak)<br><select name='emails[]' multiple size=6>{eo}</select></label>\
<label>Course (bisa pilih banyak)<br><select name='courses[]' multiple size=6>{co}</select></label>\
<div>{empty_hint}<br><div class=actions><button class=btn type=submit>Terapkan</button> <a class=ghost href='/admin/progress'>Reset</a></div></div></form>\
<p class=muted>Tahan Ctrl (Windows) / Cmd (Mac) untuk memilih lebih dari satu.</p>\
<div class=scroll-x><table class=tbl id=progTable><thead><tr><th>Email</th>{heads}<th class=num>Selesai</th></tr></thead>\
<tbody id=progBody>{body}</tbody></table></div>\
<div class=pager><span class=info id=progInfo></span>\
<button class=btn-sm type=button onclick='pgPrev()'>← Sebelumnya</button>\
<select id=progPage onchange='pgGo()'></select>\
<button class=btn-sm type=button onclick='pgNext()'>Berikutnya →</button></div></div>\
<script>
(function(){{
  var t=document.getElementById('progBody'), sel=document.getElementById('progPage'),
      info=document.getElementById('progInfo'), rows=[].slice.call(t.rows), per=50, page=0;
  var pages=Math.max(1,Math.ceil(rows.length/per));
  for(var i=0;i<pages;i++){{var o=document.createElement('option');o.value=i;o.textContent='Halaman '+(i+1)+' / '+pages;sel.appendChild(o);}}
  function show(){{var a=page*per,b=Math.min(a+per,rows.length);
    for(var i=0;i<rows.length;i++)rows[i].style.display=(i>=a&&i<b)?'':'none';
    info.textContent='Menampilkan '+(rows.length?(a+1):0)+'–'+b+' dari '+rows.length+' peserta';sel.value=page;}}
  window.pgGo=function(){{page=parseInt(sel.value,10)||0;show();}};
  window.pgPrev=function(){{if(page>0){{page--;show();}}}};
  window.pgNext=function(){{if(page<pages-1){{page++;show();}}}};
  show();
}})();
</script>",
        subnav=crate::design::admin_subnav("progress"), email=esc(email), eo=email_opts, co=course_opts, empty_hint=empty_hint, heads=heads, body=body);
    render_shell("Admin — Tabel Progres", &html, Some(email), true)
}

/// Laporan 1 user: durasi tonton + progress per video pada course yang diaksesnya.
pub fn admin_user_report_page(
    email: &str,
    user_email: &str,
    user_list: &[serde_json::Value],
    courses: &[Course],
    assigned_slugs: &[String],
    flt_slug: &str,
    progress: &crate::course::Progress,
    watch: &[(String, String, String, i64)],
) -> String {
    // daftar user (hanya yang punya progress atau user account)
    let opts = std::iter::once("<option value=''>-- pilih user --</option>".to_string())
        .chain(user_list.iter().map(|u| {
            let e = u.get("email").and_then(|x| x.as_str()).unwrap_or("");
            format!(
                "<option value='{}'{}>{}</option>",
                esc(e),
                if user_email == e { " selected" } else { "" },
                esc(e)
            )
        }))
        .collect::<String>();

    // index youtube_id -> judul video (semua course)
    let mut vidx: std::collections::HashMap<&str, (&str, &str)> = std::collections::HashMap::new();
    for c in courses {
        for l in &c.lessons {
            for v in &l.videos {
                vidx.entry(&v.youtube_id).or_insert((&c.title, &v.title));
            }
        }
    }

    // tabel durasi (watch sudah difilter user di handler)
    let wr = watch
        .iter()
        .map(|(_e, wk, vid, sec)| {
            let h = sec / 3600;
            let m = (sec % 3600) / 60;
            let (cname, vname) = vidx
                .get(vid.as_str())
                .copied()
                .unwrap_or(("(course tidak ditemukan)", "(video tidak ditemukan)"));
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} mnt {} dtk</td></tr>",
                esc(wk),
                esc(cname),
                esc(vname),
                h * 60 + m,
                sec % 60
            )
        })
        .collect::<String>();
    let watch_table = if watch.is_empty() {
        "<div class='empty'><span class=ic>▤</span><b>Belum ada durasi tonton untuk user ini.</b></div>".to_string()
    } else {
        format!("<div class=scroll-x><table class=tbl><thead><tr><th>Minggu</th><th>Course</th><th>Video</th><th>Durasi</th></tr></thead><tbody>{}</tbody></table></div>", wr)
    };

    // course yang dipilih user (intersection assigns & katalog)
    let my_courses: Vec<&Course> = courses
        .iter()
        .filter(|c| assigned_slugs.iter().any(|s| s == &c.slug))
        .filter(|c| flt_slug.is_empty() || c.slug == flt_slug)
        .collect();
    let course_opts =
        std::iter::once("<option value=''>Semua course yg diakses</option>".to_string())
            .chain(
                courses
                    .iter()
                    .filter(|c| assigned_slugs.iter().any(|s| s == &c.slug))
                    .map(|c| {
                        format!(
                            "<option value='{}'{}>{}</option>",
                            esc(&c.slug),
                            if flt_slug == c.slug { " selected" } else { "" },
                            esc(&c.title)
                        )
                    }),
            )
            .collect::<String>();

    // video yang ditonton user (youtube_id dari dc_watch)
    let watched: std::collections::HashSet<&str> = watch.iter().map(|w| w.2.as_str()).collect();
    let mut vrows = String::new();
    for c in &my_courses {
        for l in &c.lessons {
            for (i, v) in l.videos.iter().enumerate() {
                let status = if watched.contains(v.youtube_id.as_str()) {
                    "<span class='status-dot on'>✓ Ditonton</span>"
                } else {
                    "<span class='status-dot off'>— Belum</span>"
                };
                let skor = v
                    .quiz
                    .as_ref()
                    .and_then(|_| {
                        progress
                            .quiz_scores
                            .get(&format!("{}#{}", l.id, i))
                            .map(|s| format!("{}%", s))
                    })
                    .unwrap_or_else(|| "-".to_string());
                vrows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&c.title),
                    esc(&l.title),
                    esc(&v.title),
                    status,
                    skor
                ));
            }
        }
    }
    let video_table = if vrows.is_empty() {
        "<div class='empty'><span class=ic>▤</span><b>Tidak ada video pada course yang dipilih.</b></div>".to_string()
    } else {
        format!("<div class=scroll-x><table class=tbl><thead><tr><th>Course</th><th>Materi</th><th>Video</th><th>Status Tonton</th><th>Skor Kuis</th></tr></thead><tbody>{}</tbody></table></div>", vrows)
    };

    // ---- Kotak ringkasan ----
    let total_secs: i64 = watch.iter().map(|w| w.3).sum();
    let dur = if total_secs >= 3600 {
        format!("{} jam {} mnt", total_secs / 3600, (total_secs % 3600) / 60)
    } else {
        format!("{} mnt {} dtk", total_secs / 60, total_secs % 60)
    };
    let scores: Vec<u8> = progress.quiz_scores.values().copied().collect();
    let avg = if scores.is_empty() {
        "—".to_string()
    } else {
        format!(
            "{}%",
            (scores.iter().map(|s| *s as u32).sum::<u32>() as f64 / scores.len() as f64).round()
                as u32
        )
    };
    let done_cnt: usize = my_courses
        .iter()
        .map(|c| {
            c.lessons
                .iter()
                .filter(|l| progress.completed.iter().any(|x| x == &l.id))
                .count()
        })
        .sum();
    let total_lesson: usize = my_courses.iter().map(|c| c.lessons.len()).sum();
    let prog = if total_lesson == 0 {
        "—".to_string()
    } else {
        format!(
            "{}/{} ({}%)",
            done_cnt,
            total_lesson,
            done_cnt * 100 / total_lesson
        )
    };
    let summary = format!(
        "<div class=cards>\
<div class=card><div class=sub>Total Durasi Tonton</div><h3>{}</h3></div>\
<div class=card><div class=sub>Skor Rata-rata Keseluruhan</div><h3>{}</h3></div>\
<div class=card><div class=sub>Total Progres (materi selesai)</div><h3>{}</h3></div>\
<div class=card><div class=sub>Total Akses Course</div><h3>{}</h3></div></div>",
        dur,
        avg,
        prog,
        assigned_slugs.len()
    );

    let info = if user_email.is_empty() {
        "Pilih user untuk melihat laporan.".to_string()
    } else {
        format!(
            "Laporan: <b>{}</b> · Course diakses: {}",
            esc(user_email),
            assigned_slugs.len()
        )
    };
    let html = format!(
        "{subnav}<div class=sec><div class=sec-h><h2>Report User</h2><span class=see>{email}</span></div>\
<form method=get action='/admin/user-report' class=filterform>\
<label>User<br><select name=user onchange='this.form.submit()'>{uo}</select></label>\
<label>Course (sesuai akses user dipilih)<br><select name=course>{co}</select></label>\
<div class=actions><button class=btn type=submit>Tampilkan</button></div></form>{summary}<p class=muted>{info}</p>\
<div class=sec><div class=sec-h><h3>Durasi Tonton — {user_email}</h3></div>{watch_table}</div>\
<div class=sec><div class=sec-h><h3>Progress per Video</h3></div>{video_table}</div></div>",
        subnav=crate::design::admin_subnav("report"), email=esc(email), uo=opts, co=course_opts, summary=summary, info=info, user_email=esc(user_email),
        watch_table=watch_table, video_table=video_table);
    render_shell("Admin — Report User", &html, Some(email), true)
}
