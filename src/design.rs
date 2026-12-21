//! Design system terpusat untuk seluruh halaman aplikasi (peserta + admin).
//! Satu sumber gaya visual: warna, tipografi, komponen, dan kerangka halaman.
//! Tidak bergantung pada JS pihak ketiga; satu script kecil untuk menu mobile.

use crate::render::esc;

/// CSS design system. Dipakai semua halaman melalui `shell()`.
pub const CSS: &str = r#"
:root{
  --navy:#0f2740; --navy-2:#173a5e; --ink:#1f2d3d; --muted:#6b7a8d;
  --line:#e5eaf0; --bg:#f5f7fa; --card:#fff;
  --accent:#ffc93c; --accent-dark:#e0a800; --ok:#16a34a; --ok-bg:#eaf8ee;
  --warn:#b45309; --warn-bg:#fff6e5; --info:#1d4ed8; --info-bg:#eef3ff;
  --danger:#dc2626; --radius:14px; --shadow:0 4px 18px rgba(15,39,64,.07);
}
*{box-sizing:border-box}
html{scroll-behavior:smooth}
body{margin:0;font:15px/1.6 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;color:var(--ink);background:var(--bg)}
a{color:var(--navy-2);text-decoration:none}a:hover{color:var(--accent-dark)}
h1,h2,h3,h4{line-height:1.25;margin:0 0 .5em}h1{font-size:clamp(24px,4vw,32px)}
h2{font-size:clamp(20px,3vw,25px)}h3{font-size:18px}
img{max-width:100%}
.wrap{max-width:1180px;margin:0 auto;padding:0 20px}
.muted{color:var(--muted)}
.small{font-size:13px}

/* Top navigation */
.topbar{position:sticky;top:0;z-index:50;background:var(--navy);color:#fff;box-shadow:0 2px 14px rgba(0,0,0,.18)}
.topbar .wrap{display:flex;align-items:center;gap:20px;height:62px}
.brand{font-weight:800;font-size:19px;letter-spacing:.3px;color:var(--accent);white-space:nowrap;display:flex;align-items:center;gap:8px}
.brand b{color:#fff;font-weight:800}
.mainnav{display:flex;align-items:center;gap:4px;margin-left:auto}
.mainnav a{color:#cbd7e4;padding:9px 14px;border-radius:9px;font-size:14px;font-weight:600}
.mainnav a:hover{background:rgba(255,255,255,.08);color:#fff}
.mainnav a.on{background:var(--accent);color:var(--navy)}
.menubtn{display:none;background:none;border:0;color:#fff;font-size:24px;cursor:pointer;margin-left:auto}
.userbox{display:flex;align-items:center;gap:10px;font-size:13px;color:#cbd7e4;border-left:1px solid rgba(255,255,255,.18);padding-left:16px;margin-left:6px}
.userbox .avatar{width:32px;height:32px;border-radius:50%;background:var(--accent);color:var(--navy);display:grid;place-items:center;font-weight:800}
.userbox a{color:var(--accent);font-weight:700}

/* Page */
main{padding:28px 0 60px;min-height:70vh}
.pagehead{display:flex;align-items:flex-end;gap:16px;flex-wrap:wrap;margin-bottom:22px}
.pagehead div{flex:1;min-width:220px}
.pagehead p{margin:4px 0 0;color:var(--muted)}
.breadcrumb{font-size:13px;color:var(--muted);margin-bottom:14px}
.breadcrumb a{color:var(--muted)}

/* Cards & grid */
.card{background:var(--card);border:1px solid var(--line);border-radius:var(--radius);padding:20px;box-shadow:var(--shadow)}
.card+.card{margin-top:16px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:16px}
.grid>.card{margin:0}
/* Segmentasi CRM: tiap kanvas penuh lebar, isi 1 kolom, teks tidak dipotong */
.seg-grid{display:grid;grid-template-columns:1fr;gap:16px;align-items:start}
.seg-grid>.card{margin:0;min-width:0}
.seg-items{display:grid;grid-template-columns:1fr;gap:2px 12px;margin:12px 0}
.seg-items .lesson-item{display:flex;gap:8px;padding:5px 0;border-bottom:1px solid var(--line);font-size:14px}
.seg-items .lesson-item b{overflow:visible;white-space:normal;word-break:break-word}
.seg-items .lesson-item form{flex:none;margin-left:auto}
.tagpick{border:1px solid var(--line);border-radius:12px;padding:12px;background:#fff}
.tagpick-top{display:flex;gap:10px;align-items:center;margin-bottom:8px}
.tagsearch{flex:1;padding:9px 12px;border:1px solid var(--line);border-radius:8px;font-size:14px}
.tagcount{font-size:12px;font-weight:800;color:var(--muted);white-space:nowrap}
.tagchips{display:flex;flex-wrap:wrap;gap:6px;min-height:0;margin-bottom:8px}
.tagchip{background:#e8f1ff;color:#1d5fd6;border-radius:20px;padding:4px 10px;font-size:12px;font-weight:700}
.tagchip b{cursor:pointer;margin-left:6px;font-size:14px}
.taglist{display:grid;grid-template-columns:1fr 1fr;gap:2px 12px;max-height:220px;overflow:auto;padding-right:4px}
.taglist .chk{padding:6px 4px;font-size:14px;border-bottom:1px solid var(--line);cursor:pointer}
@media(max-width:720px){.taglist{grid-template-columns:1fr;max-height:260px}}
.kpi{font-size:28px;font-weight:800;color:var(--navy);margin-top:6px;line-height:1.1}
.sec-title{display:flex;align-items:center;gap:10px;margin-bottom:14px}
.sec-title h2{margin:0}.sec-title .link{margin-left:auto;font-size:14px;font-weight:700}

/* Buttons */
.btn,button.btn{display:inline-flex;align-items:center;justify-content:center;gap:8px;background:var(--accent);color:var(--navy);border:0;border-radius:10px;padding:11px 18px;font-size:14px;font-weight:800;cursor:pointer;font-family:inherit;line-height:1.2}
.btn:hover,button.btn:hover{background:var(--accent-dark);color:var(--navy)}
.btn.sec{background:var(--navy);color:#fff}.btn.sec:hover{background:var(--navy-2);color:#fff}
.btn.ghost{background:transparent;border:2px solid var(--line);color:var(--ink)}
.btn.ghost:hover{border-color:var(--accent-dark);color:var(--ink)}
.btn.sm{padding:7px 12px;font-size:13px}
.btn.block{width:100%}
button{font-family:inherit}
a.linkbtn{font-weight:700;font-size:14px}

/* Badge & status */
.badge{display:inline-block;padding:3px 10px;border-radius:20px;font-size:12px;font-weight:800;background:#eef1f5;color:var(--muted);white-space:nowrap}
.badge.ok{background:var(--ok-bg);color:var(--ok)}
.badge.warn{background:var(--warn-bg);color:var(--warn)}
.badge.info{background:var(--info-bg);color:var(--info)}
.tag{font-size:11px;text-transform:uppercase;letter-spacing:.7px;font-weight:800;color:var(--accent-dark)}

/* Progress */
.progress{height:9px;background:#e9edf2;border-radius:20px;overflow:hidden}
.progress>i{display:block;height:100%;background:linear-gradient(90deg,var(--ok),#4ade80);border-radius:20px}
.progress-label{display:flex;justify-content:space-between;font-size:13px;color:var(--muted);margin-top:7px}

/* Lesson list */
.lesson-list{list-style:none;margin:0;padding:0}
.lesson-item{display:flex;align-items:center;gap:12px;padding:14px 0;border-bottom:1px solid var(--line)}
.lesson-item:last-child{border-bottom:0}
.lesson-mark{width:30px;height:30px;border-radius:50%;display:grid;place-items:center;flex:none;font-weight:800;background:#eef1f5;color:var(--muted)}
.lesson-mark.done{background:var(--ok-bg);color:var(--ok)}
.lesson-main{flex:1;min-width:0}
.lesson-main b{display:block}
.lesson-main small{color:var(--muted)}
.lesson-videos{list-style:none;margin:8px 0 0;padding:0 0 0 42px}
.lesson-videos li{padding:3px 0;font-size:13px}

/* Video */
.frame{position:relative;padding-bottom:56.25%;height:0;overflow:hidden;border-radius:12px;background:#000}
.frame iframe,.frame .ytbox{position:absolute;inset:0;width:100%;height:100%}
.videonav{display:flex;justify-content:space-between;gap:12px;margin:16px 0;font-size:14px;flex-wrap:wrap}

/* Alerts & info */
.alert{border-radius:12px;padding:14px 16px;margin:16px 0;font-size:14px}
.alert.info{background:var(--info-bg);color:#1e3a8a}
.alert.warn{background:var(--warn-bg);color:var(--warn)}
.alert.ok{background:var(--ok-bg);color:#166534}

/* Tables */
.table-wrap{overflow-x:auto}
table.tbl{width:100%;border-collapse:collapse;font-size:14px}
table.tbl th,table.tbl td{padding:11px 12px;text-align:left;border-bottom:1px solid var(--line)}
table.tbl th{font-size:12px;text-transform:uppercase;letter-spacing:.5px;color:var(--muted);background:#fafbfc}
table.tbl tr:hover td{background:#fcfdfe}

/* Empty state */
.empty{text-align:center;padding:40px 20px;color:var(--muted)}
.empty .ic{font-size:38px;display:block;margin-bottom:10px}

/* Forms */
label{display:block;font-size:13px;font-weight:700;margin-bottom:6px}
input,select,textarea{width:100%;padding:10px 12px;border:1px solid #d5dce4;border-radius:9px;font-size:14px;font-family:inherit;background:#fff}
input:focus,select:focus,textarea:focus{outline:2px solid var(--accent);outline-offset:1px;border-color:var(--accent-dark)}
.field{margin-bottom:14px}
.formcard{max-width:520px}

/* Footer */
.foot{border-top:1px solid var(--line);padding:26px 0;color:var(--muted);font-size:13px;background:#fff}

@media(max-width:820px){
  .mainnav{display:none;position:absolute;top:62px;left:0;right:0;background:var(--navy);flex-direction:column;align-items:stretch;padding:10px 20px 16px;gap:4px}
  .mainnav.open{display:flex}
  .mainnav a{padding:11px 12px}
  .menubtn{display:block}
  .userbox{display:none}
}
/* Kompatibilitas halaman admin & kuis (class lama) */
.sec{margin:0 0 22px}
.sec-h{display:flex;align-items:center;gap:10px;margin-bottom:14px}
.sec-h h2{margin:0}
.see{margin-left:auto;font-size:13px;color:var(--muted);font-weight:700}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:14px}
.cards>.card{margin:0}
.ic{font-size:30px;display:block;margin-bottom:8px}
.sub{font-size:13px;color:var(--muted)}
.stats{display:flex;gap:12px;flex-wrap:wrap;font-size:12px;color:var(--muted);margin:8px 0}
.pbar{height:9px;background:#e9edf2;border-radius:20px;overflow:hidden;margin:8px 0}
.pbar>span{display:block;height:100%;background:linear-gradient(90deg,var(--ok),#4ade80)}
.pct{font-size:13px;font-weight:700;color:var(--muted)}
.tabs{display:flex;gap:8px;margin-bottom:14px;flex-wrap:wrap}
.tabs span{padding:6px 12px;border-radius:20px;background:#eef1f5;color:var(--muted);font-size:13px}
.tabs span.on{background:var(--navy);color:#fff}
.navy{background:var(--navy);color:#fff;border-radius:12px;padding:16px}
.yellow{background:var(--accent);color:var(--navy);border-radius:12px;padding:16px}
.done{color:var(--ok);font-weight:800}
.vid,.lesson-body{margin:14px 0}
/* Admin: aksi, status, form, subnav */
.btn-outline-danger{display:inline-flex;align-items:center;justify-content:center;background:#fff;color:#c0392b;border:1px solid #e2b8b3;border-radius:8px;padding:7px 12px;font-size:13px;font-weight:700;text-decoration:none;cursor:pointer}
.btn-outline-danger:hover{background:#fff3f2;border-color:#c0392b}
.btn-sm{display:inline-flex;align-items:center;background:#eef1f5;color:var(--navy);border:1px solid var(--line);border-radius:8px;padding:7px 11px;font-size:13px;font-weight:700;text-decoration:none;white-space:nowrap}
.btn-sm:hover{background:#e2e7ee}
.btn-sm.danger{background:#fff3f2;color:#c0392b;border-color:#e2b8b3}
.actions{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:16px}
/* Automation flow (FluentCRM-style) */
.flow{position:relative;margin:6px 0 18px;padding-left:2px}
.flow-node{position:relative;display:flex;gap:14px;align-items:flex-start;background:var(--card);border:1px solid var(--line);border-radius:var(--radius);padding:16px 18px;box-shadow:var(--shadow);margin:0 0 0 26px}
.flow-node:before{content:'';position:absolute;left:-26px;top:28px;width:10px;height:10px;border-radius:50%;background:var(--accent);border:3px solid #fff;box-shadow:0 0 0 2px var(--accent-dark)}
.flow-node:after{content:'';position:absolute;left:-21px;top:44px;bottom:-20px;width:2px;background:var(--line)}
.flow-node:last-child:after{display:none}
.flow-ico{flex:0 0 44px;height:44px;border-radius:12px;display:flex;align-items:center;justify-content:center;font-size:22px;font-weight:800;color:#fff}
.flow-ico.wait{background:#64748b}.flow-ico.email{background:var(--info)}.flow-ico.goal{background:var(--ok)}.flow-ico.condition{background:var(--warn)}
.flow-body{flex:1;min-width:0}
.flow-title{font-weight:800;font-size:16px;margin:0}
.flow-title small.flow-step{display:block;font-weight:600;color:var(--muted);font-size:12px;margin-top:2px}
.flow-detail{color:var(--muted);font-size:13px;margin:4px 0 0}
.flow-fields{margin-top:12px;padding-top:12px;border-top:1px dashed var(--line)}
.flow-branch{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px}
.flow-branch span{font-size:12px;font-weight:800;padding:4px 12px;border-radius:20px}
.flow-branch .yes{background:var(--ok-bg);color:var(--ok)}.flow-branch .no{background:#f2f4f7;color:var(--muted)}
.flow-trigger{display:flex;gap:12px;align-items:center;background:linear-gradient(90deg,#fff8e3,#fff);border:1px dashed var(--accent-dark);border-radius:var(--radius);padding:12px 18px;margin-bottom:16px}
.flow-trigger .flow-ico{background:var(--accent-dark);color:#fff}
.flow-trigger b{font-size:15px}
.flow-add{display:flex;justify-content:center;margin-top:4px}
@media(max-width:520px){.flow-node{margin-left:18px}.flow-node:before{left:-18px}.flow-node:after{left:-13px}.flow-ico{flex-basis:36px;height:36px;font-size:18px}}
.actions a,.actions form{margin:0}
.inline-form{display:inline}
.sel-sm{border:1px solid var(--line);border-radius:8px;padding:7px 9px;font-size:13px;background:#fff;color:var(--ink)}
.status-dot{display:inline-flex;align-items:center;gap:6px;font-size:13px;font-weight:700;white-space:nowrap}
.status-dot.on{color:var(--ok)}
.status-dot.off{color:var(--muted)}
.formrow{margin:0 0 14px}
.formrow label{display:block;font-size:13px;font-weight:700;color:#374151;margin-bottom:6px}
.formrow input,.formrow select,.formrow textarea{width:100%;box-sizing:border-box;border:1px solid #d7dce3;border-radius:8px;padding:9px 11px;font:inherit;background:#fff}
.formrow textarea.code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;line-height:1.5;tab-size:2;white-space:pre}
.formrow .hint{font-size:12px;color:var(--muted);font-weight:400;margin-top:5px}
.subnav{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 18px}
.subnav a{display:inline-flex;align-items:center;background:#eef1f5;color:var(--navy);border-radius:8px;padding:7px 12px;font-size:13px;font-weight:700;text-decoration:none}
.subnav a:hover{background:#e2e7ee}
.subnav a.on{background:var(--navy);color:#fff}
.subnav-groups{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:12px;margin:0 0 18px}
.subnav-box{border:1px solid var(--line);border-radius:12px;background:#fff;padding:12px}
.subnav-box .subnav-h{font-size:12px;font-weight:800;color:var(--muted);text-transform:uppercase;letter-spacing:.5px;margin:0 0 8px}
.subnav-links{display:flex;flex-wrap:wrap;gap:6px}
.subnav-links a{background:#eef1f5;color:var(--navy);border-radius:8px;padding:7px 10px;font-size:13px;font-weight:700;text-decoration:none;display:inline-flex;align-items:center;gap:6px}
.subnav-links a:hover{background:#e2e7ee}
.subnav-links a.on{background:var(--navy);color:#fff}
.checklist{max-height:360px;overflow:auto;background:#fff;border:1px solid var(--line);border-radius:12px;padding:10px 14px}
.checklist label{display:flex;gap:8px;padding:6px 0;font-size:13px}
.num{text-align:right}
.pctcell{display:inline-block;min-width:38px;padding:3px 6px;border-radius:7px;font-weight:700;font-size:12px}
.pctcell.full{background:#d6f5e3;color:#137333}
.pctcell.part{background:#fff0c2;color:#8a6100}
.pctcell.none{background:#eef0f2;color:#6b7280}
.filterform{display:flex;gap:10px;flex-wrap:wrap;align-items:end;margin-bottom:14px}
.filterform select{padding:6px;min-width:240px}
.scroll-x{overflow-x:auto}
.pager{display:flex;flex-wrap:wrap;gap:8px;align-items:center;justify-content:flex-end;margin:14px 0 0}
.pager .info{font-size:13px;color:var(--muted);margin-right:auto}
.pager select{padding:7px 10px;border:1px solid var(--line);border-radius:8px;background:#fff;font-size:13px}
@media(max-width:520px){.pager{justify-content:flex-start}.pager .info{width:100%;margin:0 0 4px}}

@media(max-width:520px){
  .wrap{padding:0 14px}main{padding:20px 0 44px}
  .grid,.cards{grid-template-columns:1fr}
  .lesson-videos{padding-left:0}
  .btn,button.btn{min-height:44px}
  input,select,textarea{font-size:16px}
  .sec-h{flex-wrap:wrap;gap:6px}
  .sec-h h2{font-size:19px}
  .subnav{gap:6px;margin-bottom:14px}
  .subnav a{padding:8px 10px;font-size:12px}
  .filterform select{min-width:0;width:100%;max-width:100%}
  .filterform label{width:100%}
  .table-wrap,.scroll-x{-webkit-overflow-scrolling:touch}
  .pctcell{min-width:34px;font-size:11px}
  .badge,.tag{white-space:nowrap}
}
"#;

/// Item breadcrumb: (label, url). Kosongkan url untuk item terakhir.
pub fn breadcrumb(items: &[(&str, String)]) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|(label, url)| {
            if url.is_empty() {
                format!("<span>{}</span>", esc(label))
            } else {
                format!("<a href='{}'>{}</a>", esc(url), esc(label))
            }
        })
        .collect();
    format!("<div class=breadcrumb>{}</div>", parts.join(" / "))
}

/// Sub-navigasi admin — tautan cepat antar halaman kelola.
pub fn admin_subnav(active: &str) -> String {
    let groups = [
        ("Pengguna & Akses", vec![
            ("users", "/admin", "User", "👥"),
            ("access", "/admin/access", "Akses", "🔑"),
        ]),
        ("Email & Otomatisasi", vec![
            ("crm", "/admin/crm", "CRM Email", "📇"),
            ("campaign", "/admin/campaign", "Campaign", "📣"),
            ("smtp", "/admin/smtp", "SMTP", "✉️"),
            ("automation", "/admin/automation", "Automation", "⚡"),
        ]),
        ("Kursus & Konten", vec![
            ("courses", "/admin/courses", "Course", "▤"),
            ("content", "/admin/content", "Isi Course", "📝"),
            ("durasi", "/admin/durasi", "Durasi", "⏱"),
            ("quiz", "/admin/quiz-scores", "Skor Quiz", "✓"),
        ]),
        ("Laporan", vec![
            ("report", "/admin/user-report", "Report", "📊"),
            ("progress", "/admin/progress", "Progres", "📈"),
        ]),
    ];
    let boxes: String = groups.iter().map(|(title, items)| {
        let links: String = items.iter().map(|(key, href, label, ico)| {
            let on = if *key == active { " on" } else { "" };
            format!("<a class='{}' href='{}'><span aria-hidden='true'>{}</span> {}</a>", on.trim(), href, ico, label)
        }).collect();
        format!("<div class=subnav-box><div class=subnav-h>{}</div><div class=subnav-links>{}</div></div>", title, links)
    }).collect();
    format!("<div class=subnav-groups>{}</div>", boxes)
}

/// Status aktif/nonaktif yang konsisten.
pub fn status_label(active: bool) -> &'static str {
    if active {
        "<span class='status-dot on'>● Aktif</span>"
    } else {
        "<span class='status-dot off'>○ Nonaktif</span>"
    }
}

pub fn progress_bar(pct: u8) -> String {
    format!(
        "<div class=progress><i style='width:{}%'></i></div><div class=progress-label><span>{}% selesai</span><span>{}</span></div>",
        pct.min(100),
        pct.min(100),
        if pct >= 100 { "Selesai" } else { "Sedang berjalan" }
    )
}

/// Menu yang aktif: home | courses | progress | admin
pub fn shell(title: &str, body: &str, email: Option<&str>, is_admin: bool, active: &str) -> String {
    let logged = email
        .map(|e| !e.is_empty() && !e.eq_ignore_ascii_case("guest"))
        .unwrap_or(false);
    let label = if logged {
        esc(email.unwrap_or(""))
    } else {
        "Tamu".to_string()
    };

    let item = |key: &str, href: &str, icon: &str, text: &str| -> String {
        let on = if key == active { " class=on" } else { "" };
        format!(
            "<a{} href='{}'><span aria-hidden='true'>{}</span> {}</a>",
            on, href, icon, text
        )
    };

    let mut nav = String::new();
    nav.push_str(&item("home", "/", "⌂", "Beranda"));
    nav.push_str(&item("courses", "/courses", "▤", "Kursus Saya"));
    nav.push_str(&item("progress", "/progress", "✓", "Progres"));
    if is_admin {
        nav.push_str(&item("admin", "/admin", "⚙", "Admin"));
    }
    let auth = if logged {
        "<a href='/logout'>Keluar</a>"
    } else {
        "<a href='/login'>Masuk</a>"
    };

    let avatar = if logged {
        label
            .chars()
            .next()
            .unwrap_or('D')
            .to_ascii_uppercase()
            .to_string()
    } else {
        "?".into()
    };

    format!(
        "<!doctype html><html lang=id><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>{} — DC Academy</title><style>{}</style></head><body>\
<header class=topbar><div class=wrap>\
<div class=brand><b>DC</b> Academy</div>\
<button class=menubtn onclick=\"var n=document.getElementById('nav');n.classList.toggle('open')\" aria-label='Buka menu'>☰</button>\
<nav class=mainnav id=nav>{}<a href='/login'>{}</a></nav>\
<div class=userbox><span class=avatar>{}</span><span>{}</span></div>\
</div></header>\
<main><div class=wrap>{}</div></main>\
<footer class=foot><div class=wrap>DC Academy — Platform pembelajaran DConsulting · <a href='https://wa.me/6282229993586'>Bantuan</a></div></footer>\
</body></html>",
        esc(title), CSS, nav, auth, avatar, label, body
    )
}
