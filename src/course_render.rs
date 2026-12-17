//! Halaman UI: login, course, lesson, sertifikat. HTML minimal,无 JS pihak ketiga.
//! CSRF = nilai cookie dc_sid (session di Neon). Tidak ada rahasia di HTML selain sid sesi sendiri.
use crate::course::{Certificate, Course, Lesson, Progress};
use crate::render::esc;

pub fn render_shell(title: &str, body: &str, email: Option<&str>, is_admin: bool) -> String {
    let logged_in = email.map(|e| !e.is_empty() && e != "guest").unwrap_or(false);
    let css = r#"
*{box-sizing:border-box}body{margin:0;font:15px/1.5 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;background:#f7f8fa;color:#2d3436}
a{color:#2d3436;text-decoration:none}a:hover{color:#b8860b}
.app{display:grid;grid-template-columns:236px 1fr 264px;min-height:100vh;gap:20px;max-width:1500px;margin:0 auto;padding:18px}
.side{background:#fff;border-radius:16px;padding:18px 14px;box-shadow:0 6px 20px rgba(20,30,50,.05);display:flex;flex-direction:column}
.logo{font-weight:800;font-size:19px;letter-spacing:.4px;display:flex;align-items:center;gap:8px;margin:4px 6px 22px}
.logo i{font-style:normal;font-size:22px}
.menu{display:flex;flex-direction:column;gap:4px}
.menu a{padding:11px 14px;border-radius:11px;color:#6c757d;font-weight:600;display:flex;gap:10px;align-items:center}
.menu a.active{background:#ffd86b;color:#1a1a2e}
.menu a .ic{width:20px;text-align:center}
.badge{margin-left:auto;background:#e74c3c;color:#fff;border-radius:20px;padding:1px 7px;font-size:11px}
.help{margin-top:auto;background:#1a1a2e;color:#fff;border-radius:14px;padding:16px;font-size:13px}
.help h4{margin:0 0 6px;font-size:15px}.help p{color:#c7cad1;margin:0 0 12px}
.help a{display:inline-block;background:#ffd86b;color:#1a1a2e;padding:8px 12px;border-radius:9px;font-weight:700;font-size:12px}
.main{min-width:0}
.top{display:flex;align-items:center;gap:12px;margin-bottom:20px}
.top h1{font-size:26px;margin:0}.top p{margin:2px 0 0;color:#6c757d;font-size:14px}
.search{margin-left:auto;background:#fff;border-radius:11px;padding:10px 14px;box-shadow:0 6px 20px rgba(20,30,50,.05);min-width:210px}
.search input{border:0;outline:0;width:100%;font-size:14px}
.bell{background:#fff;border-radius:50%;width:42px;height:42px;display:grid;place-items:center;box-shadow:0 6px 20px rgba(20,30,50,.05)}
.sec{background:#fff;border-radius:16px;padding:18px;box-shadow:0 6px 20px rgba(20,30,50,.05);margin-bottom:18px}
.sec-h{display:flex;align-items:center;gap:8px;margin-bottom:14px}.sec-h h2{font-size:18px;margin:0}.sec-h .see{margin-left:auto;color:#b8860b;font-size:13px;font-weight:700}
.tabs{display:flex;gap:8px;margin-bottom:14px}.tabs span{padding:6px 13px;border-radius:20px;font-size:12px;font-weight:700;color:#6c757d;background:#f1f2f4}.tabs span.on{background:#ffd86b;color:#1a1a2e}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:12px}
.card{border:1px solid #eef0f2;border-radius:14px;padding:15px;background:#fff}
.card .ic{font-size:24px}.card h3{font-size:15px;margin:8px 0 3px}.card .sub{font-size:12px;color:#6c757d}
.stats{display:flex;gap:12px;font-size:12px;color:#6c757d;margin:10px 0}
.pbar{height:7px;background:#eef0f2;border-radius:9px;overflow:hidden}.pbar span{display:block;height:100%;background:#2ecc71;border-radius:9px}
.pct{font-size:11px;color:#6c757d;margin-top:5px;display:block}
.right{display:flex;flex-direction:column;gap:18px}
.prof{text-align:center}.prof img{width:58px;height:58px;border-radius:50%;object-fit:cover;background:#ffd86b}.prof h3{font-size:15px;margin:8px 0 2px}.prof p{font-size:12px;color:#6c757d;margin:0}
.cal{font-size:12px}.cal h4{margin:0 0 8px}.cal table{width:100%;border-collapse:collapse;text-align:center}.cal td{padding:5px}.cal td.today{background:#ffd86b;border-radius:50%;font-weight:800}
.sched{font-size:12px}.sched div{padding:7px 0;border-bottom:1px solid #f1f2f4}.sched b{color:#b8860b}
.navi{display:flex;justify-content:space-between;margin:16px 0;font-size:14px}
.crumb{color:#6c757d;font-size:13px;margin-bottom:8px}
.lesson-body{background:#fff;border:1px solid #eef0f2;border-radius:14px;padding:16px;line-height:1.75}
.vid{margin:16px 0}.vid h3{font-size:15px;margin:0 0 6px}.frame{position:relative;padding-bottom:56.25%;height:0;overflow:hidden;border-radius:10px}.frame iframe,.frame .ytbox{position:absolute;inset:0;width:100%;height:100%}
button,.btn{background:#ffd86b;color:#1a1a2e;border:0;border-radius:10px;padding:9px 15px;font-size:14px;font-weight:700;cursor:pointer;display:inline-block}
input{padding:9px;border:1px solid #dfe3e6;border-radius:9px;font-size:14px}
.done{color:#2ecc71;font-weight:800}.muted{color:#6c757d}
.navy{background:#1a1a2e;color:#fff;border-radius:14px;padding:15px}.yellow{background:#ffd86b;color:#1a1a2e;border-radius:14px;padding:15px}
.mobbar{display:none}
.overlay{display:none}
/* ===== Responsive ===== */
@media(max-width:1050px){
  .app{grid-template-columns:1fr;gap:14px;padding:12px}
  .mobbar{display:flex;align-items:center;gap:10px;background:#fff;border-radius:12px;padding:10px 12px;box-shadow:0 6px 20px rgba(20,30,50,.05);margin-bottom:12px;position:sticky;top:0;z-index:30}
  .mobtn{border:0;background:#1a1a2e;color:#fff;width:40px;height:40px;border-radius:10px;font-size:19px;cursor:pointer;display:grid;place-items:center;flex:none}
  .mobbar .logo{margin:0;font-size:17px}
  .side{position:fixed;top:0;left:-290px;bottom:0;width:270px;max-width:85vw;z-index:60;border-radius:0 16px 16px 0;transition:left .25s ease;overflow-y:auto}
  .side.open{left:0}
  .overlay.show{display:block;position:fixed;inset:0;background:rgba(0,0,0,.45);z-index:50}
  .right{flex-direction:row;flex-wrap:wrap;gap:12px}
  .right>*{flex:1 1 220px}
  .search{display:none}
  .top h1{font-size:22px}
}
@media(max-width:640px){
  .app{padding:8px;gap:10px}
  .top{flex-wrap:wrap;gap:8px}
  .top h1{font-size:20px}
  .cards{grid-template-columns:1fr}
  .right{flex-direction:column}
  .card{padding:13px}
  .lesson-body{padding:12px;font-size:14px}
  .tabs{flex-wrap:wrap}
  .sec{padding:14px;overflow-x:auto}
  .navi,.crumb,.lesson-body{overflow-wrap:anywhere}
  .mobbar .logo{font-size:15px}
  button,.btn{min-height:40px}
  input{font-size:16px}
}
"#;
    let admin_link = if is_admin {
        "<a href=\"/admin\"><span class=ic>⚙</span> Admin</a>\n".to_string()
    } else { String::new() };
    let auth_link = if logged_in {
        "<a href=\"/logout\"><span class=ic>↪</span> Logout</a>".to_string()
    } else {
        "<a href=\"/login\"><span class=ic>↪</span> Login</a>".to_string()
    };
    let setting_link = if logged_in {
        "<a href=\"/settings\"><span class=ic>🔒</span> Pengaturan</a>\n".to_string()
    } else { String::new() };
    let user_label = if logged_in { email.map(esc).unwrap_or_default() } else { "Guest".to_string() };
    let menu = format!(r#"<div class=side>
<div class=logo><i>✏️</i> DC ACADEMY</div>
<nav class=menu>
<a class=active href="/"><span class=ic>▦</span> Dashboard</a>
<a href="/courses"><span class=ic>▤</span> My Courses</a>
<a href="/progress"><span class=ic>✓</span> Progres <span class=badge>2</span></a>
{admin_link}{setting_link}{auth_link}
</nav>
<div class=help><h4>Pusat Bantuan</h4><p>Ada masalah? Hubungi tim DConsulting.</p><a href="https://wa.me/6282229993586">Hubungi kami</a></div>
</div>"#, admin_link=admin_link, setting_link=setting_link, auth_link=auth_link);
    let greet = "Halo Peserta 👋";
    let right = r#"<div class=right>
<div class="sec prof"><img src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='58' height='58'%3E%3Crect width='58' height='58' fill='%23ffd86b'/%3E%3Ctext x='29' y='40' font-size='30' text-anchor='middle' fill='%231a1a2e'%3ED%3C/text%3E%3C/svg%3E" alt="Profil"><h3>{user_label}</h3><p>akun terdaftar</p></div>
<div class="sec cal"><h4>Kalender</h4><table><tr><td>Min</td><td>Sen</td><td>Sel</td><td>Rab</td><td>Kam</td><td>Jum</td><td>Sab</td></tr><tr><td></td><td></td><td></td><td></td><td></td><td></td><td>1</td></tr><tr><td>2</td><td>3</td><td>4</td><td>5</td><td>6</td><td>7</td><td>8</td></tr><tr><td>9</td><td>10</td><td>11</td><td>12</td><td>13</td><td>14</td><td>15</td></tr><tr><td>16</td><td>17</td><td>18</td><td>19</td><td class=today>20</td><td>21</td><td>22</td></tr></table></div>
<div class="sec sched"><h4>Jadwal</h4><div><b>Hari ini</b><br>Materi perpajakan</div><div><b>Besok</b><br>Lanjutkan course</div></div>
</div>"#;
    format!(
        "<!doctype html><html lang=id><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>{}</title><style>{}</style></head>\
<body>\
<div class=mobbar><button class=mobtn onclick='dcMenu()' aria-label='Buka menu'>☰</button><span class=logo><i>✏️</i> DC ACADEMY</span></div>\
<div class=app>{}{}<div class=main><div class=top><div><h1>{}</h1><p>Mari belajar sesuatu yang baru hari ini!</p></div>\
<div class=search>🔍 <input placeholder='Cari course, materi...'></div><div class=bell>🔔</div></div>{}</div>{}</div>\
<div class=overlay onclick='dcMenu()'></div>\
<script>
function dcMenu(){{var s=document.querySelector('.side'),o=document.querySelector('.overlay');s.classList.toggle('open');o.classList.toggle('show');}}
document.querySelectorAll('.side a').forEach(function(a){{a.addEventListener('click',function(){{
  var s=document.querySelector('.side'),o=document.querySelector('.overlay');s.classList.remove('open');o.classList.remove('show');}});}});
</script></body></html>",
        esc(title), css, menu, "", greet, body, right.replace("{user_label}", &user_label)
    )
}

pub fn login_page(next: Option<&str>, error: Option<&str>) -> String {
    let next = next.unwrap_or("/courses");
    let err = error
        .map(|e| format!("<p style='color:#b91c1c'>{}</p>", esc(e)))
        .unwrap_or_default();
    render_shell(
        "Login Peserta",
        &format!(
            "<h1>Login Peserta</h1>{err}\
<p class=muted>Masukkan email dan password yang diberikan admin.</p>\
<div class=card><form method=post action=/login>\
<input type=hidden name=next value='{next}'>\
<p><label>Email<br><input type=email name=email required style='width:100%;box-sizing:border-box' autocomplete=email></label></p>\
<p><label>Password<br><input type=password name=password required style='width:100%;box-sizing:border-box' autocomplete=current-password></label></p>\
<p><button type=submit>Masuk</button></p></form></div>",
            err = err,
            next = esc(next),
        ),
        None, false,
    )
}

pub fn login_done(email: &str) -> String {
    render_shell(
        "Login Berhasil",
        &format!(
            "<h1>Login berhasil</h1><p>Sesi: <strong>{}</strong></p>\
<p><a class=btn href='/courses'>Lihat course</a></p>",
            esc(email)
        ),
        None, false,
    )
}

pub fn course_list(courses: &[Course], warning: Option<&str>, progress: Option<&crate::course::Progress>, email: &str, is_admin: bool) -> String {
    let note = warning.map(|w| format!("<p class=muted>Catatan: {}</p>", esc(w))).unwrap_or_default();
    let cards: String = courses.iter().map(|c| {
        let (pct,label) = match progress {
            Some(p) => (p.percent(c), format!("Completed: {}%", p.percent(c))),
            None => (0, "Klik untuk mulai".to_string()),
        };
        let logged = !email.eq_ignore_ascii_case("guest");
        format!("<div class=card><div class=ic>📘</div><h3><a href='/courses/{slug}'>{title}</a></h3>\
<div class=sub>{n} materi · {v} video</div><div class=stats><span>📹 {v}</span><span>✓ {done}</span><span>👤 {who}</span></div>\
<div class=pbar><span style='width:{pct}%'></span></div><span class=pct>{label}</span></div>",
            slug=esc(&c.slug), title=esc(&c.title), n=c.total(),
            v=c.lessons.iter().map(|l| l.videos.len()).sum::<usize>(),
            done=c.lessons.iter().filter(|l| progress.map(|p|p.completed.iter().any(|x|x==&l.id)).unwrap_or(false)).count(),
            who=esc(email), pct=pct, label=label)
    }).collect();
    render_shell("My Courses", &format!("<div class=sec><div class=sec-h><h2>My Courses</h2><span class=see>See all →</span></div>\
<div class=tabs><span class=on>All</span><span>Active</span><span>Completed</span></div><div class=cards>{cards}</div>{note}</div>\
<div class=sec><div class=sec-h><h2>Home Tasks</h2><span class=see>Lanjutkan belajar →</span></div>\
<div class=cards><div class=navy><b>Lanjutkan course</b><p style='font-size:12px;opacity:.8'>Selesaikan materi yang sudah dibuka.</p><span style='font-size:11px'>Prioritas: Tinggi</span></div>\
<div class=yellow><b>Sertifikat</b><p style='font-size:12px'>Otomatis terbit setelah 100%.</p><span style='font-size:11px'>Prioritas: Rendah</span></div></div></div>", cards=cards, note=note), Some(email), is_admin)
}

/// csrf = sid sesi (dari cookie). Boleh kosong untuk guest (form complete akan 403).
pub fn course_page(course: &Course, progress: &Progress, email: &str, csrf: &str, is_admin: bool) -> String {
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
            let videos: String = if l.videos.is_empty() {
                "<li class=muted style='font-size:12px'>Tidak ada video</li>".to_string()
            } else {
                l.videos
                    .iter()
                    .enumerate()
                    .map(|(vi, v)| {
                        format!(
                            "<li style='font-size:12px'><a href='/courses/{slug}/lessons/{id}/videos/{vi}'>▶ {title}</a> <small class=muted>video {n} dari {tot}</small></li>",
                            slug = esc(&course.slug),
                            id = esc(&l.id),
                            vi = vi,
                            title = esc(&v.title),
                            n = vi + 1,
                            tot = l.videos.len(),
                        )
                    })
                    .collect()
            };
            format!(
                "<li style='margin-bottom:10px'>{mark} <a href='/courses/{slug}/lessons/{id}'><b>{title}</b></a> <small class=muted>[{kind} · {nv} video]</small> {action}\
<ul style='margin:4px 0 0 20px;padding-left:14px;border-left:2px solid #e3e9ef'>{videos}</ul></li>",
                slug = esc(&course.slug),
                id = esc(&l.id),
                title = esc(&l.title),
                kind = match l.kind {
                    crate::course::LessonKind::Text => "teks",
                    crate::course::LessonKind::Video => "video",
                    crate::course::LessonKind::Quiz => "kuis",
                },
                nv = l.videos.len(),
                videos = videos,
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
    render_shell(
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
        Some(email), is_admin,
    )
}


/// Form kuis reusable. video_idx=Some(i) => kuis video; None => kuis lesson mandiri.
fn quiz_form(course: &Course, email: &str, csrf: &str, lesson_id: &str,
             q: &crate::course::Quiz, score_key: &str, video_idx: Option<usize>,
             progress: &Progress) -> String {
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
        let vfield = video_idx.map(|i| format!("<input type=hidden name=video_idx value='{}'>", i)).unwrap_or_default();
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
    format!("<div class=card><h2>Kuis{}</h2><p>Nilai lulus: {} · {} soal{}</p>{action}</div>",
        if video_idx.is_some() { " Video" } else { "" },
        q.pass_score, q.questions.len(),
        if prev_score > 0 { format!(" · Nilai kamu: {}%", prev_score) } else { String::new() },
        action=action)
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
        Some(q) => quiz_form(course, email, csrf, &lesson.id, q, &lesson.id, None, progress),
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
        let script = js.replace("__LIST__", &ids).replace("__TRACK__", flag)
            .replace("__CSRF__", &esc(csrf)).replace("__EMAIL__", &esc(email));
        let vnav = format!(
            "<div class=nav>{}<span>Video {} dari {}</span>{}</div>",
            if cur > 0 { format!("<a href='{base}/videos/{}'>← Video sebelumnya</a>", cur-1) } else { String::new() },
            cur+1, nv,
            if cur+1 < nv {
                format!("<a href='{base}/videos/{}'>Video berikutnya →</a>", cur+1)
            } else if let Some(nl) = next {
                format!("<a href='/courses/{}/lessons/{}'>Materi berikutnya →</a>", esc(&course.slug), esc(&nl.id))
            } else { String::new() },
        );
        let vquiz = v.quiz.as_ref().map(|q| quiz_form(course, email, csrf, &lesson.id, q,
            &format!("{}#{}", lesson.id, cur), Some(cur), progress)).unwrap_or_default();
        (
            format!("<h2>Video Materi</h2><h3>{}</h3><div class=vid><div class=frame><div id='ytp' class='ytbox'></div></div></div>{}{}", esc(&v.title), script, vquiz),
            vnav,
        )
    };
    render_shell(
        &lesson.title,
        &format!(
            "<div class=crumb><a href='/courses'>My Courses</a> / <a href='/courses/{slug}'>{course}</a></div>\
<h1>{title}</h1>\
<p class=muted>Progres {pct}% · {order}/{total} materi</p>\
<div class=bar><span style='width:{pct}%'></span></div>\
<div class=lesson-body>{content}</div>\
{video}{video_nav}{quiz}{nav}{action}",
            slug=esc(&course.slug), course=esc(&course.title), title=esc(&lesson.title),
            pct=pct, order=lesson.order, total=total,
            content=lesson.content_html,
            video=video, video_nav=video_nav, quiz=quiz, nav=nav, action=action
        ),
        Some(email), is_admin,
    )
}

pub fn certificate_page(cert: &Certificate, course_title: &str, email: Option<&str>, is_admin: bool) -> String {
    render_shell(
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
        email, is_admin,
    )
}

pub fn admin_page(email: &str, rows: &[(String, serde_json::Value)], courses: &[Course], watch: &[(String, String, String, i64)]) -> String {
    let total_lessons: usize = courses.iter().map(|c| c.total()).sum();
    let done_all: usize = rows.iter().map(|(_, v)| {
        serde_json::from_value::<crate::course::Progress>(v.clone())
            .map(|p| p.completed.len()).unwrap_or(0)
    }).sum();
    // index youtube_id -> (judul course, judul video)
    let mut vidx: std::collections::HashMap<&str, (&str, &str)> = std::collections::HashMap::new();
    for c in courses {
        for l in &c.lessons {
            for v in &l.videos {
                vidx.entry(&v.youtube_id).or_insert((&c.title, &v.title));
            }
        }
    }
    let watch_rows: String = watch.iter().map(|(e, w, vid, sec)| {
        let h = sec / 3600; let m = (sec % 3600) / 60;
        let (cname, vname) = vidx.get(vid.as_str()).copied().unwrap_or(("(course tidak ditemukan)", "(video tidak ditemukan)"));
        format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} mnt {} dtk</td></tr>",
            esc(e), esc(w), esc(cname), esc(vname), h*60+m, sec%60)
    }).collect();
    let watch_table = if watch.is_empty() {
        "<p class=muted>Belum ada durasi tonton tercatat.</p>".to_string()
    } else {
        format!("<table style='width:100%;border-collapse:collapse;font-size:13px'><thead><tr style='border-bottom:2px solid #eef0f2'><th>Email</th><th>Minggu</th><th>Course</th><th>Video</th><th>Durasi</th></tr></thead><tbody>{}</tbody></table>", watch_rows)
    };
    render_shell("Admin — Progres Peserta", &format!(
        "<div class=sec><div class=sec-h><h2>Admin — Progres Seluruh Peserta</h2><span class=see>{email}</span></div>\
<div style='margin-bottom:14px'><a class=btn href='/admin/progress'>Tabel Progres →</a> <a class=btn href='/admin/user-report'>Report User →</a> <a class=btn href='/admin/access'>Kelola Akses Course →</a> <a class=btn href='/admin/content'>Kelola Isi Course →</a> <a class=btn href='/admin/users'>Kelola User →</a> <a class=btn href='/admin/courses'>Kelola Course →</a></div>\
<div class=cards><div class=card><div class=sub>Peserta terdaftar</div><h3>{users}</h3></div>\
<div class=card><div class=sub>Total lesson diselesaikan</div><h3>{done}</h3></div>\
<div class=card><div class=sub>Total lesson tersedia</div><h3>{total}</h3></div></div></div>\
<div class=sec><p>Tabel progres seluruh peserta dipindah ke <a href='/admin/progress'>halaman Tabel Progres</a> (bisa difilter per email & course).</p></div>\
<div class=sec><div class=sec-h><h2>Durasi Tonton Video per Minggu</h2><span class=see>Week = Senin UTC</span></div>{watch_table}</div>",
        email=esc(email), users=rows.len(), done=done_all, total=total_lessons, watch_table=watch_table), Some(email), true)
}


/// Halaman progres pribadi user (HTML, bukan JSON).
pub fn progress_page(courses: &[Course], progress: &Progress, email: &str, is_admin: bool) -> String {
    let rows: String = courses.iter().map(|c| {
        let pct = progress.percent(c);
        let done = c.lessons.iter().filter(|l| progress.completed.iter().any(|x| x == &l.id)).count();
        let total = c.total();
        let cert = if pct >= 100 { "<span style='color:#1a7f37;font-weight:700'>✓ Sertifikat</span>" } else { "—" };
        format!("<tr><td><a href='/courses/{slug}'>{title}</a></td><td>{done}/{total} materi</td><td style='width:35%'><div class=bar><span style='width:{pct}%'></span></div></td><td>{pct}%</td><td>{cert}</td></tr>",
            slug=esc(&c.slug), title=esc(&c.title), done=done, total=total, pct=pct, cert=cert)
    }).collect();
    let body = format!(r##"<div class=sec><div class=sec-h><h2>Progres Belajar Saya</h2><span class=see>{email}</span></div>
<table style='width:100%;border-collapse:collapse;font-size:13px'>
<thead><tr style='border-bottom:2px solid #eef0f2'><th>Course</th><th>Materi</th><th>Progres</th><th>%</th><th>Status</th></tr></thead>
<tbody>{rows}</tbody></table></div>"##, email=esc(email), rows=rows);
    render_shell("Progres Saya", &body, Some(email), is_admin)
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
    emails.sort(); emails.dedup();
    let sel = |v: &str, list: &[String]| if list.iter().any(|x| x == v) { " selected" } else { "" };
    let email_opts = emails.iter().map(|e| format!("<option value='{}'{}>{}</option>",
        esc(e), sel(e, flt_emails), esc(e))).collect::<String>();
    let course_opts = courses.iter().map(|c| format!("<option value='{}'{}>{}</option>",
        esc(&c.slug), sel(&c.slug, flt_slugs), esc(&c.title))).collect::<String>();
    let empty_hint = if flt_emails.is_empty() && flt_slugs.is_empty() {
        "<span class=muted>(kosong = semua)</span>"
    } else { "" };

    let shown_courses: Vec<&Course> = courses.iter()
        .filter(|c| flt_slugs.is_empty() || flt_slugs.iter().any(|s| s == &c.slug)).collect();
    let heads = shown_courses.iter().map(|c| format!("<th>{}</th>", esc(&c.title))).collect::<String>();
    let body = rows.iter()
        .filter(|(e, _)| flt_emails.is_empty() || flt_emails.iter().any(|x| x == e))
        .map(|(e, v)| {
            let p: crate::course::Progress = serde_json::from_value(v.clone()).unwrap_or_default();
            let cells = shown_courses.iter().map(|c| {
                let n = p.percent(c);
                let color = if n >= 100 { "#2ecc71" } else if n > 0 { "#ffd86b" } else { "#eef0f2" };
                format!("<td style='text-align:center'><span style='display:inline-block;min-width:38px;padding:3px 6px;border-radius:7px;background:{color}'>{n}%</span></td>")
            }).collect::<String>();
            format!("<tr><td>{}</td>{}<td><b>{}</b></td></tr>", esc(e), cells, p.completed.len())
        }).collect::<String>();

    let html = format!(
        "<div class=sec><div class=sec-h><h2>Tabel Progres Peserta</h2><span class=see>{email}</span></div>\
<div style='margin-bottom:14px'><a class=btn href='/admin'>← Admin</a> <a class=btn href='/admin/user-report'>Report User →</a></div>\
<form method=get action='/admin/progress' style='display:flex;gap:10px;flex-wrap:wrap;align-items:end;margin-bottom:14px'>\
<label>Email (bisa pilih banyak)<br><select name='emails[]' multiple size=6 style='padding:6px;min-width:240px'>{eo}</select></label>\
<label>Course (bisa pilih banyak)<br><select name='courses[]' multiple size=6 style='padding:6px;min-width:240px'>{co}</select></label>\
<div>{empty_hint}<br><button class=btn type=submit>Terapkan</button> <a class=btn href='/admin/progress'>Reset</a></div></form>\
<p class=muted>Tahan Ctrl (Windows) / Cmd (Mac) untuk memilih lebih dari satu.</p>\
<div style='overflow-x:auto'><table style='width:100%;border-collapse:collapse;font-size:13px'>\
<thead><tr style='border-bottom:2px solid #eef0f2'><th>Email</th>{heads}<th>Selesai</th></tr></thead>\
<tbody>{body}</tbody></table></div></div>",
        email=esc(email), eo=email_opts, co=course_opts, empty_hint=empty_hint, heads=heads, body=body);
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
            format!("<option value='{}'{}>{}</option>", esc(e),
                if user_email == e { " selected" } else { "" }, esc(e))
        })).collect::<String>();

    // index youtube_id -> judul video (semua course)
    let mut vidx: std::collections::HashMap<&str, (&str, &str)> = std::collections::HashMap::new();
    for c in courses { for l in &c.lessons { for v in &l.videos {
        vidx.entry(&v.youtube_id).or_insert((&c.title, &v.title));
    }}}

    // tabel durasi (watch sudah difilter user di handler)
    let wr = watch.iter().map(|(_e, wk, vid, sec)| {
        let h = sec / 3600; let m = (sec % 3600) / 60;
        let (cname, vname) = vidx.get(vid.as_str()).copied()
            .unwrap_or(("(course tidak ditemukan)", "(video tidak ditemukan)"));
        format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{} mnt {} dtk</td></tr>",
            esc(wk), esc(cname), esc(vname), h*60+m, sec%60)
    }).collect::<String>();
    let watch_table = if watch.is_empty() { "<p class=muted>Belum ada durasi tonton untuk user ini.</p>".to_string() }
        else { format!("<div style='overflow-x:auto'><table style='width:100%;border-collapse:collapse;font-size:13px'><thead><tr style='border-bottom:2px solid #eef0f2'><th>Minggu</th><th>Course</th><th>Video</th><th>Durasi</th></tr></thead><tbody>{}</tbody></table></div>", wr) };

    // course yang dipilih user (intersection assigns & katalog)
    let my_courses: Vec<&Course> = courses.iter()
        .filter(|c| assigned_slugs.iter().any(|s| s == &c.slug))
        .filter(|c| flt_slug.is_empty() || c.slug == flt_slug).collect();
    let course_opts = std::iter::once("<option value=''>Semua course yg diakses</option>".to_string())
        .chain(courses.iter().filter(|c| assigned_slugs.iter().any(|s| s == &c.slug))
            .map(|c| format!("<option value='{}'{}>{}</option>", esc(&c.slug),
                if flt_slug == c.slug { " selected" } else { "" }, esc(&c.title))))
        .collect::<String>();

    // video yang ditonton user (youtube_id dari dc_watch)
    let watched: std::collections::HashSet<&str> = watch.iter().map(|w| w.2.as_str()).collect();
    let mut vrows = String::new();
    for c in &my_courses {
        for l in &c.lessons {
            for (i, v) in l.videos.iter().enumerate() {
                let status = if watched.contains(v.youtube_id.as_str()) { "✓ Ditonton" } else { "— Belum" };
                let skor = v.quiz.as_ref().and_then(|_| {
                    progress.quiz_scores.get(&format!("{}#{}", l.id, i)).map(|s| format!("{}%", s))
                }).unwrap_or_else(|| "-".to_string());
                vrows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(&c.title), esc(&l.title), esc(&v.title), status, skor));
            }
        }
    }
    let video_table = if vrows.is_empty() { "<p class=muted>Tidak ada video pada course yang dipilih.</p>".to_string() }
        else { format!("<div style='overflow-x:auto'><table style='width:100%;border-collapse:collapse;font-size:13px'><thead><tr style='border-bottom:2px solid #eef0f2'><th>Course</th><th>Materi</th><th>Video</th><th>Status Tonton</th><th>Skor Kuis</th></tr></thead><tbody>{}</tbody></table></div>", vrows) };

    // ---- Kotak ringkasan ----
    let total_secs: i64 = watch.iter().map(|w| w.3).sum();
    let dur = if total_secs >= 3600 { format!("{} jam {} mnt", total_secs/3600, (total_secs%3600)/60) }
              else { format!("{} mnt {} dtk", total_secs/60, total_secs%60) };
    let scores: Vec<u8> = progress.quiz_scores.values().copied().collect();
    let avg = if scores.is_empty() { "—".to_string() }
              else { format!("{}%", (scores.iter().map(|s| *s as u32).sum::<u32>() as f64 / scores.len() as f64).round() as u32) };
    let done_cnt: usize = my_courses.iter().map(|c|
        c.lessons.iter().filter(|l| progress.completed.iter().any(|x| x == &l.id)).count()).sum();
    let total_lesson: usize = my_courses.iter().map(|c| c.lessons.len()).sum();
    let prog = if total_lesson == 0 { "—".to_string() }
               else { format!("{}/{} ({}%)", done_cnt, total_lesson, done_cnt*100/total_lesson) };
    let summary = format!(
        "<div class=cards style='margin-bottom:14px'>\
<div class=card><div class=sub>Total Durasi Tonton</div><h3>{}</h3></div>\
<div class=card><div class=sub>Skor Rata-rata Keseluruhan</div><h3>{}</h3></div>\
<div class=card><div class=sub>Total Progres (materi selesai)</div><h3>{}</h3></div>\
<div class=card><div class=sub>Total Akses Course</div><h3>{}</h3></div></div>",
        dur, avg, prog, assigned_slugs.len());

    let info = if user_email.is_empty() { "Pilih user untuk melihat laporan.".to_string() }
        else { format!("Laporan: <b>{}</b> · Course diakses: {}", esc(user_email), assigned_slugs.len()) };
    let html = format!(
        "<div class=sec><div class=sec-h><h2>Report User</h2><span class=see>{email}</span></div>\
<div style='margin-bottom:14px'><a class=btn href='/admin'>← Admin</a> <a class=btn href='/admin/progress'>Tabel Progres →</a></div>\
<form method=get action='/admin/user-report' style='display:flex;gap:10px;flex-wrap:wrap;align-items:end;margin-bottom:14px'>\
<label>User<br><select name=user onchange='this.form.submit()' style='padding:8px;max-width:320px'>{uo}</select></label>\
<label>Course (sesuai akses user dipilih)<br><select name=course style='padding:8px;max-width:320px'>{co}</select></label>\
<button class=btn type=submit>Tampilkan</button></form>{summary}<p>{info}</p>\
<div class=sec><h3>Durasi Tonton Video per Minggu — {user_email}</h3>{watch_table}</div>\
<div class=sec><h3>Progress per Video</h3>{video_table}</div></div>",
        email=esc(email), uo=opts, co=course_opts, summary=summary, info=info, user_email=esc(user_email),
        watch_table=watch_table, video_table=video_table);
    render_shell("Admin — Report User", &html, Some(email), true)
}
