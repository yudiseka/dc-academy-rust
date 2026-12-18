//! Layout dasar + guard. Bukan desain final — fondasi agar halaman cepat (tanpa JS pihak ketiga).
use crate::model::{Insight, Kind, Product};

pub fn esc(s: &str) -> String {
    // Data course berasal dari WordPress dan mengandung entity literal
    // seperti "&#038;" / "&amp;". Decode dulu agar tidak tampil sebagai teks.
    let decoded = s
        .replace("&#038;", "&")
        .replace("&#038", "&")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    decoded
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const CSS: &str = r#"
:root{--ink:#0b1f33;--accent:#0a7d55;--bg:#f7f9fb}
*{box-sizing:border-box}body{margin:0;font:16px/1.65 system-ui,-apple-system,Segoe UI,sans-serif;color:var(--ink);background:var(--bg);overflow-x:hidden}
.wrap{max-width:880px;margin:0 auto;padding:0 20px}
section{padding:52px 0;border-bottom:1px solid #e3e9ef}
h1{font-size:clamp(28px,6vw,44px);line-height:1.18;margin:12px 0}h2{font-size:clamp(22px,4vw,30px)}
.hero{background:linear-gradient(135deg,#0b1f33,#123c58);color:#fff}.hero .tag{color:#7ee0b4}
.tag{font-size:12px;letter-spacing:.12em;text-transform:uppercase;font-weight:700;color:var(--accent)}
.btn{display:inline-block;background:var(--accent);color:#fff;text-decoration:none;padding:13px 24px;border-radius:8px;font-weight:700;margin-top:14px}
.btn:focus-visible{outline:3px solid #ffd166;outline-offset:3px}
.price{font-size:21px;font-weight:800;color:var(--accent)}ul{padding-left:22px}
nav a{color:inherit;margin-right:16px;text-decoration:none}nav{padding:14px 0;border-bottom:1px solid rgba(255,255,255,.18)}
details{padding:9px 0;border-bottom:1px solid #e3e9ef}summary{cursor:pointer;font-weight:600}
footer{padding:26px 0;color:#5a6c7d;font-size:14px}
@media(max-width:480px){section{padding:36px 0}}
"#;

fn head(title: &str, desc: &str) -> String {
    format!(
        r#"<!doctype html><html lang="id"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{t} — DConsulting</title><meta name="description" content="{d}">
<meta property="og:title" content="{t}">
<style>{css}</style></head><body>"#,
        t = esc(title),
        d = esc(desc),
        css = CSS
    )
}

pub fn product_page(p: &Product, ins: Option<&Insight>) -> String {
    let (tagline, pain, benefit, usp, faq, obj) = match ins {
        Some(i) => (
            i.tagline.as_str(),
            i.pain.as_slice(),
            i.benefit.as_slice(),
            i.usp.as_slice(),
            i.faq.as_slice(),
            i.objections.as_slice(),
        ),
        None => ("", &[][..], &[][..], &[][..], &[][..], &[][..]),
    };
    let tag = strip_isi(tagline);
    let li = |items: &[String]| {
        items
            .iter()
            .filter(|x| !x.contains("[ISI"))
            .map(|x| format!("<li>{}</li>", esc(&strip_isi(x))))
            .collect::<Vec<_>>()
            .join("")
    };
    let qa = |items: &[(String, String)]| {
        items
            .iter()
            .filter(|(q, a)| !q.contains("[ISI") && !a.contains("[ISI"))
            .map(|(q, a)| {
                format!(
                    "<details><summary>{}</summary><p>{}</p></details>",
                    esc(&strip_isi(q)),
                    esc(&strip_isi(a))
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let desc = ins.map(|i| i.description.as_str()).unwrap_or("");
    let paragraphs = desc
        .split('\n')
        .map(str::trim)
        .filter(|x| !x.is_empty() && !x.contains("academy.dconsulting.id") && !x.contains("myr.id"))
        .map(|x| format!("<p>{}</p>", esc(&strip_isi(x))))
        .collect::<Vec<_>>()
        .join("");
    let cta = format!(
        "<a class=\"btn\" href='/daftar/{}'>Lihat Harga & Daftar →</a>",
        esc(&p.slug)
    );

    format!(
        r#"{head}
<header class="hero"><div class="wrap"><nav><a href="/">Beranda</a><a href="/katalog">Katalog</a></nav>
<div class="tag">{cat} • DConsulting</div><h1>{name}</h1><p>{tag}</p>
<p class="price">{price}</p>{cta}</div></header>
<main class="wrap">
<section><h2>Masalah yang sering terjadi</h2><ul>{pain}</ul></section>
<section><h2>Apa yang Anda dapat</h2><ul>{benefit}</ul></section>
<section><h2>Kenapa ini berbeda</h2><ul>{usp}</ul></section>
<section><h2>Tentang program</h2>{desc}</section>
<section><h2>Pertanyaan umum</h2>{faq}</section>
<section><h2>Keberatan yang wajar</h2>{obj}</section>
</main><footer><div class="wrap">{full} • Harga mengikuti sumber data resmi.</div></footer>
</body></html>"#,
        head = head(&p.name, &tag),
        cat = esc(&p.category),
        name = esc(&p.name),
        tag = esc(&tag),
        price = esc(&p.price_label()),
        cta = cta,
        pain = li(pain),
        benefit = li(benefit),
        usp = li(usp),
        desc = paragraphs,
        faq = qa(faq),
        obj = qa(obj),
        full = esc(&p.full_name)
    )
}

pub fn catalog(products: &[Product]) -> String {
    let items = products
        .iter()
        .filter(|p| p.status == "active")
        .map(|p| {
            format!(
                "<li><a href=\"/{slug}\">{name}</a> — {price} <small>({sku})</small></li>",
                slug = esc(&p.slug),
                name = esc(&p.name),
                price = esc(&p.price_label()),
                sku = esc(&p.sku)
            )
        })
        .collect::<Vec<_>>()
        .join("");
    format!(
        r#"{head}<header class="hero"><div class="wrap"><div class="tag">Katalog • DConsulting</div>
<h1>Program & Event</h1><p>Semua harga dikutip dari sumber data resmi.</p></div></header>
<main class="wrap"><section><ul>{items}</ul></section></main>
<footer><div class="wrap">DConsulting</div></footer></body></html>"#,
        head = head("Katalog Program", "Daftar program DConsulting"),
        items = items
    )
}

pub fn not_found() -> String {
    format!(
        r#"{}<main class="wrap"><section><h1>404</h1><p>Halaman tidak ada.</p>
<p><a class="btn" href="/">Kembali</a></p></section></main></body></html>"#,
        head("404", "Halaman tidak ditemukan")
    )
}

/// Halaman pendaftaran internal — tidak mengarah ke domain lain.
pub fn enroll_page(p: &crate::model::Product, msg: Option<&str>) -> String {
    let note = msg
        .map(|m| format!("<p class=muted>{}</p>", esc(m)))
        .unwrap_or_default();
    let body = format!(
        r##"<header class="hero"><div class="wrap"><nav><a href="/">Beranda</a><a href="/katalog">Katalog</a><a href="/p/{slug}">← Detail produk</a></nav>
<div class="tag">{cat} • DConsulting</div><h1>{name}</h1>
<p class="price">{price}</p>{note}</div></header>
<main class="wrap">
<section><h2>Daftar / Amankan Tempat</h2>
<p>Isi data di bawah untuk mendaftar. Tim kami akan menghubungi Anda untuk proses pembayaran dan akses materi.</p>
<form method=post action='/daftar/{slug}/kirim' style='max-width:520px'>
<input type=hidden name=product_sku value='{sku}'>
<input type=hidden name=source value=website>
<p><label>Nama lengkap<br><input name=name required style='width:100%;box-sizing:border-box;padding:9px'></label></p>
<p><label>Email<br><input name=email type=email required style='width:100%;box-sizing:border-box;padding:9px'></label></p>
<p><label>No. WhatsApp<br><input name=phone style='width:100%;box-sizing:border-box;padding:9px'></label></p>
<p><button class=btn type=submit>Kirim Pendaftaran →</button></p>
</form></section>
<section><h2>Ringkasan</h2><p><b>{full}</b></p><p class=muted>SKU {sku} • {seg}</p></section>
</main>"##,
        slug = esc(&p.slug),
        cat = esc(&p.category),
        name = esc(&p.name),
        price = esc(&p.price_label()),
        note = note,
        full = esc(&p.full_name),
        sku = esc(&p.sku),
        seg = esc(&p.segment)
    );
    format!(
        r#"<!doctype html><html lang=id><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>{} — DConsulting</title><style>
body{{margin:0;font:16px/1.65 system-ui,-apple-system,Segoe UI,sans-serif;color:#0b1f33;background:#f7f9fb}}
.wrap{{max-width:880px;margin:0 auto;padding:0 20px}}.hero{{background:#0b1f33;color:#fff;padding:28px 0}}
.hero a{{color:#9fe3c8;margin-right:14px}}.hero h1{{margin:14px 0 6px}}.hero .price{{font-size:24px;color:#ffd35c;font-weight:700}}
.tag{{font-size:12px;letter-spacing:1px;text-transform:uppercase;color:#9fe3c8}}
main{{padding:10px 0 60px}}section{{padding:28px 0;border-bottom:1px solid #e3e9ef}}
.btn{{display:inline-block;background:#0a7d55;color:#fff;padding:10px 18px;border-radius:6px;text-decoration:none;border:0;cursor:pointer}}
label{{font-size:14px}}input{{margin-top:4px}}.muted{{color:#6c757d;font-size:13px}}
</style></head><body>{body}</body></html>"#,
        esc(&p.name),
        body = body
    )
}

/// Hilangkan placeholder "[ISI: ...]" dari teks yang tampil ke user.
pub fn strip_isi(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    loop {
        if let Some(i) = rest.find("[ISI") {
            out.push_str(&rest[..i]);
            rest = &rest[i..];
            if let Some(j) = rest.find(']') {
                rest = &rest[j + 1..];
            } else {
                let line_end = rest.find('\n').unwrap_or(rest.len());
                rest = &rest[line_end..];
            }
        } else {
            out.push_str(rest);
            break;
        }
    }
    out.trim().to_string()
}

/// Guard untuk build/serve: gagal jika ada domain lama atau placeholder.
pub fn sanity(html: &str) -> Result<(), String> {
    let mut bad = Vec::new();
    if html.contains("myr.id") {
        bad.push("domain lama");
    }
    if html.contains("[ISI") {
        bad.push("placeholder [ISI]");
    }
    if !html.contains("<h1") {
        bad.push("H1 kosong");
    }
    if !bad.is_empty() {
        Err(bad.join(", "))
    } else {
        Ok(())
    }
}

/// Halaman depan (landing) — tema navy + kuning, responsif.
/// Menu: Home, Dashboard, Login/Logout. Konten harga/program dari data resmi.
pub fn home_page(
    products: &[Product],
    email: Option<&str>,
    top: &[(String, String, String, i64)],
) -> String {
    let logged_in = email
        .map(|e| !e.is_empty() && e != "guest")
        .unwrap_or(false);
    let auth_menu = if logged_in {
        format!("<a href='/logout'>Logout</a>")
    } else {
        format!("<a href='/login'>Login</a>")
    };
    // 10 course paling banyak diikuti (proxy paling banyak ditonton).
    // Fallback: produk aktif bila agregat kosong (mis. DB belum terisi).
    let by_sku: std::collections::HashMap<&str, &Product> =
        products.iter().map(|p| (p.sku.as_str(), p)).collect();
    let active = products
        .iter()
        .filter(|p| p.status == "active")
        .collect::<Vec<_>>();
    let cards = if top.is_empty() {
        active
            .iter()
            .take(10)
            .map(|p| {
                let tag = match p.kind {
                    Kind::Course => "Program",
                    Kind::Event => "Event",
                    Kind::Service => "Layanan",
                };
                format!(
                "<article class='ccard'><div class='ctop'><span class='pill'>{tag}</span></div>\
<div class='cbody'><span class='cat'>{cat}</span><h3>{name}</h3>\
<div class='cmeta'><span>◆ {seg}</span></div>\
<div class='cprice'>{price}</div>\
<a class='btn cta' href='/p/{slug}'>Lihat Detail →</a></div></article>",
                tag=tag, cat=esc(&p.category), name=esc(&p.name), seg=esc(&p.segment),
                price=esc(&p.price_label()), slug=esc(&p.slug))
            })
            .collect::<String>()
    } else {
        top.iter().map(|(slug, title, sku, n)| {
            let prod = by_sku.get(sku.as_str()).copied();
            let (cat, price, label) = match prod {
                Some(p) => (esc(&p.category), esc(&p.price_label()), "Lihat Detail →".to_string()),
                None => (String::new(), String::new(), "Buka Kursus →".to_string()),
            };
            let price_html = if price.is_empty() { String::new() } else {
                format!("<div class='cprice'>{price}</div>", price=price)
            };
            format!(
                "<article class='ccard'><div class='ctop'><span class='pill'>Terpopuler</span></div>\
<div class='cbody'><span class='cat'>{cat}</span><h3>{title}</h3>\
<div class='cmeta'><span>◉ {n} peserta</span></div>\
{price_html}<a class='btn cta' href='/courses/{slug}'>{label}</a></div></article>",
                cat=cat, title=esc(title), n=n, price_html=price_html,
                slug=esc(slug), label=label)
        }).collect::<String>()
    };

    // Program/kategori unik dari data.
    let mut cats: Vec<&str> = active.iter().map(|p| p.category.as_str()).collect();
    cats.sort();
    cats.dedup();
    let programs = cats.iter().take(6).map(|c| {
        format!("<div class='prog'><div class='pico'>◆</div><h4>{}</h4><p>Program dan event pada kategori ini tersedia dengan harga dari sumber resmi.</p></div>", esc(c))
    }).collect::<String>();

    let n_prog = active.len();
    let html = format!(
        r##"<!doctype html><html lang=id><head><meta charset=utf-8>
<meta name=viewport content="width=device-width,initial-scale=1">
<title>DC Academy — Home</title>
<style>
*{{box-sizing:border-box}}body{{margin:0;font:15px/1.6 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;color:#243044;background:#f7f8fa}}
a{{color:inherit;text-decoration:none}}h1,h2,h3,h4{{line-height:1.2}}
.wrap{{max-width:1120px;margin:0 auto;padding:0 20px}}
.nav{{position:sticky;top:0;z-index:50;background:#0b1f33;color:#fff;box-shadow:0 2px 12px rgba(0,0,0,.2)}}
.nav .wrap{{display:flex;align-items:center;gap:22px;height:64px}}
.brand{{font-weight:800;font-size:20px;letter-spacing:.4px;color:#ffd35c;white-space:nowrap}}
.brand span{{color:#fff}}
.nav .links{{display:flex;gap:20px;margin-left:auto;align-items:center;font-size:14px;font-weight:600}}
.nav .links a{{opacity:.9}} .nav .links a:hover{{color:#ffd35c;opacity:1}}
.nav .links .btn{{background:#ffd35c;color:#0b1f33;padding:8px 16px;border-radius:9px}}
.menubtn{{display:none;background:none;border:0;color:#fff;font-size:24px;cursor:pointer;margin-left:auto}}
.hero{{background:radial-gradient(circle at 78% 35%,rgba(255,211,92,.18),transparent 42%),#0b1f33;color:#fff;padding:70px 0 64px;overflow:hidden}}
.hero .wrap{{display:grid;grid-template-columns:1.1fr .9fr;gap:36px;align-items:center}}
.tag{{display:inline-block;font-size:12px;letter-spacing:1.5px;text-transform:uppercase;color:#ffd35c;font-weight:700}}
.hero h1{{font-size:46px;margin:14px 0 16px;font-weight:800}}
.hero h1 em{{font-style:normal;color:#ffd35c}}
.hero p.lead{{font-size:17px;color:#c7d3e0;max-width:520px}}
.hero .btns{{display:flex;gap:12px;margin-top:26px;flex-wrap:wrap}}
.btn{{display:inline-block;background:linear-gradient(135deg,#ffd35c,#f5a623);color:#0b1f33;border:0;border-radius:10px;padding:12px 22px;font-weight:800;cursor:pointer;font-size:15px}}
.btn.ghost{{background:transparent;color:#fff;border:2px solid rgba(255,255,255,.45)}}
.hero-visual{{position:relative;min-height:300px;display:grid;place-items:center}}
.orb{{width:280px;height:280px;border-radius:50%;background:radial-gradient(circle,#ffd35c,#f5a623 55%,rgba(245,166,35,.15));box-shadow:0 0 70px rgba(255,211,92,.35);display:grid;place-items:center;text-align:center}}
.orb b{{font-size:64px;color:#0b1f33}}
.float{{position:absolute;background:rgba(11,31,51,.9);border:1px solid rgba(255,211,92,.35);color:#fff;border-radius:12px;padding:9px 13px;font-size:12px;box-shadow:0 8px 22px rgba(0,0,0,.3)}}
.float b{{color:#ffd35c;font-size:15px;display:block}}
.f1{{top:6%;left:-4%}}.f2{{bottom:10%;right:-2%}}.f3{{top:14%;right:2%}}
.strip{{background:#fff;border-bottom:1px solid #eef0f2;padding:20px 0}}
.strip .wrap{{display:flex;gap:26px;flex-wrap:wrap;justify-content:center;align-items:center;color:#8a96a6;font-weight:700;font-size:15px}}
.strip .wrap span{{opacity:.75}}
.sec{{padding:58px 0}} .sec.alt{{background:#fff}}
.h2{{text-align:center;font-size:32px;margin:0 0 10px;color:#0b1f33}}
.sub{{text-align:center;color:#6c7787;margin:0 0 34px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:18px}}
.feat{{background:#fff;border:1px solid #eef0f2;border-radius:16px;padding:24px;box-shadow:0 6px 20px rgba(20,30,50,.05)}}
.feat .ic{{width:46px;height:46px;border-radius:50%;background:#fff3d0;color:#c98a00;display:grid;place-items:center;font-size:22px;margin-bottom:12px}}
.feat h4{{margin:0 0 6px;color:#0b1f33}} .feat p{{margin:0;color:#6c7787;font-size:14px}}
.ccard{{background:#fff;border:1px solid #eef0f2;border-radius:16px;overflow:hidden;box-shadow:0 6px 20px rgba(20,30,50,.05);display:flex;flex-direction:column}}
.ctop{{height:96px;background:linear-gradient(135deg,#0b1f33,#163a5f);position:relative;padding:12px}}
.pill{{display:inline-block;background:#ffd35c;color:#0b1f33;font-size:11px;font-weight:800;padding:4px 10px;border-radius:20px}}
.cbody{{padding:16px;display:flex;flex-direction:column;flex:1}}
.cat{{font-size:11px;color:#c98a00;font-weight:800;text-transform:uppercase;letter-spacing:.6px}}
.cbody h3{{margin:6px 0 10px;font-size:17px;color:#0b1f33;flex:1}}
.cmeta{{display:flex;gap:12px;font-size:12px;color:#8a96a6;margin-bottom:12px}}
.cprice{{font-size:19px;font-weight:800;color:#0b1f33;margin-bottom:14px}}
.cta{{text-align:center;width:100%}}
.more{{text-align:center;margin:26px 0 0}}
.more .btn{{background:transparent;color:#ffd35c;border:2px solid #ffd35c}}
.statsbar{{background:#0b1f33;color:#fff;padding:34px 0}}
.statsbar .wrap{{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:20px;text-align:center}}
.statsbar b{{font-size:34px;color:#ffd35c;display:block}} .statsbar span{{font-size:13px;color:#c7d3e0}}
.prog{{background:#fff;border:1px solid #eef0f2;border-radius:14px;padding:20px}}
.pico{{width:42px;height:42px;border-radius:10px;background:#0b1f33;color:#ffd35c;display:grid;place-items:center;margin-bottom:10px}}
.prog h4{{margin:0 0 6px;color:#0b1f33}} .prog p{{margin:0;font-size:13px;color:#6c7787}}
.foot{{background:#0b1f33;color:#c7d3e0;padding:40px 0 24px;font-size:14px}}
.foot .wrap{{display:flex;gap:30px;flex-wrap:wrap;justify-content:space-between}}
.foot b{{color:#ffd35c}} .foot a:hover{{color:#ffd35c}}
@media(max-width:820px){{
 .nav .links{{display:none;position:absolute;top:64px;left:0;right:0;background:#0b1f33;flex-direction:column;padding:14px 20px;gap:12px}}
 .nav .links.open{{display:flex}} .menubtn{{display:block}}
 .hero .wrap{{grid-template-columns:1fr}} .hero h1{{font-size:34px}} .hero-visual{{display:none}}
}}
</style></head><body>
<nav class=nav><div class=wrap>
<div class=brand>DC <span>Academy</span></div>
<button class=menubtn onclick="document.getElementById('navlinks').classList.toggle('open')">☰</button>
<div class=links id=navlinks>
<a href='/'>Home</a><a href='/courses'>Dashboard</a><a href='/katalog'>Katalog</a>
{auth_menu}
</div></div></nav>

<header class=hero><div class=wrap>
<div>
<span class=tag>Belajar Mandiri • DConsulting</span>
<h1>Empowering Skills.<br><em>Building Future Leaders.</em></h1>
<p class=lead>Platform pembelajaran DConsulting: akses materi, video, dan kuis kapan saja. Pilih program sesuai kebutuhan Anda dan belajar dengan nyaman di perangkat apa pun.</p>
<div class=btns>
<a class=btn href='/katalog'>Jelajahi Program →</a>
<a class="btn ghost" href='{dash}'>{dash_label}</a>
</div>
</div>
<div class=hero-visual>
<div class=orb><b>DC</b></div>
<div class="float f1"><b>{n_prog}+</b>Program tersedia</div>
<div class="float f2"><b>21 Hari</b>Mahir Pajak UMKM</div>
<div class="float f3"><b>24/7</b>Akses Materi</div>
</div>
</div></header>

<div class=strip><div class=wrap>
<span>◆ Mahir Pajak UMKM</span><span>◆ DBC e-Learning</span><span>◆ Accurate Online</span><span>◆ Soft Skill</span><span>◆ Top Management</span>
</div></div>

<section class=sec alt><div class=wrap>
<h2 class=h2>Mengapa Belajar di DC Academy?</h2>
<p class=sub>Materi terstruktur, akses fleksibel, dan progres yang bisa dipantau.</p>
<div class=grid>
<div class=feat><div class=ic>▶</div><h4>Video & Kuis per Materi</h4><p>Setiap video punya kuis sendiri supaya pemahaman bisa langsung diuji.</p></div>
<div class=feat><div class=ic>◷</div><h4>Akses Kapan Saja</h4><p>Belajar sesuai jadwal Anda, dari desktop maupun ponsel.</p></div>
<div class=feat><div class=ic>✓</div><h4>Progres Terpantau</h4><p>Lihat materi selesai dan skor kuis Anda di halaman progres.</p></div>
<div class=feat><div class=ic>◈</div><h4>Sertifikat</h4><p>Selesaikan course dan unduh sertifikat penyelesaian.</p></div>
</div></div></section>

<section class=sec><div class=wrap>
<h2 class=h2>Paling Banyak Ditonton</h2>
<p class=sub>10 kursus dengan peserta terbanyak. Pilih program, daftar, lalu akses materi Anda.</p>
<div class=grid>{cards}</div>
<p class=more><a class="btn ghost" href='/katalog'>Lihat semua program di Katalog →</a></p>
</div></section>

<section class=statsbar><div class=wrap>
<div><b>{n_prog}</b><span>Program Aktif</span></div>
<div><b>{n_cat}</b><span>Kategori</span></div>
<div><b>24/7</b><span>Akses Materi</span></div>
<div><b>100%</b><span>Online</span></div>
</div></section>

<section class=sec alt><div class=wrap>
<h2 class=h2>Jalur Program</h2>
<p class=sub>Pilih topik yang sesuai dengan kebutuhan Anda.</p>
<div class=grid>{programs}</div>
</div></section>

<section class=sec><div class=wrap>
<h2 class=h2>Siap Mulai Belajar?</h2>
<p class=sub>Pilih program, daftar, lalu akses materi Anda.</p>
<div style="text-align:center"><a class=btn href='/katalog'>Lihat Semua Program →</a></div>
</div></section>

<footer class=foot><div class=wrap>
<div><div class=brand>DC <span>Academy</span></div><p>Platform pembelajaran DConsulting.</p></div>
<div><b>Menu</b><br><a href='/'>Home</a> · <a href='/courses'>Dashboard</a> · <a href='/katalog'>Katalog</a></div>
<div><b>Akun</b><br>{auth_menu}</div>
</div><div class=wrap style="margin-top:20px;border-top:1px solid rgba(255,255,255,.15);padding-top:16px;font-size:12px">© DConsulting</div></footer>
</body></html>"##,
        auth_menu = auth_menu,
        n_prog = n_prog,
        n_cat = cats.len(),
        cards = cards,
        programs = programs,
        dash = if logged_in { "/courses" } else { "/login" },
        dash_label = if logged_in { "Buka Dashboard" } else { "Login" },
    );
    html
}
