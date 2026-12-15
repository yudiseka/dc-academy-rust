//! Layout dasar + guard. Bukan desain final — fondasi agar halaman cepat (tanpa JS pihak ketiga).
use crate::model::{Insight, Product};

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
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
    let li = |items: &[String]| {
        items
            .iter()
            .map(|x| format!("<li>{}</li>", esc(x)))
            .collect::<Vec<_>>()
            .join("")
    };
    let qa = |items: &[(String, String)]| {
        items
            .iter()
            .map(|(q, a)| {
                format!(
                    "<details><summary>{}</summary><p>{}</p></details>",
                    esc(q),
                    esc(a)
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let desc = ins.map(|i| i.description.as_str()).unwrap_or("");
    let paragraphs = desc
        .split('\n')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(|x| format!("<p>{}</p>", esc(x)))
        .collect::<Vec<_>>()
        .join("");
    let cta = if p.checkout_url.contains("dconsulting.id") && !p.checkout_url.contains("myr.id") {
        format!(
            "<a class=\"btn\" href=\"{}\">Lihat Harga & Daftar →</a>",
            esc(&p.checkout_url)
        )
    } else {
        "<p class=\"price\">Harga & pendaftaran di halaman resmi</p>".into()
    };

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
        head = head(&p.name, tagline),
        cat = esc(&p.category),
        name = esc(&p.name),
        tag = esc(tagline),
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
