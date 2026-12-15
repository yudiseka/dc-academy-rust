//! Loader CSV std-only, membaca file lokal yang sama dengan skill/bot lain.
//! Tidak menulis balik ke sumber. Tidak mengubah harga.
use crate::model::{Insight, Kind, Product};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub fn parse_csv(src: &str) -> Vec<Vec<String>> {
    let src = src.trim_start_matches('\u{feff}');
    let mut records = Vec::new();
    let mut rec = Vec::new();
    let mut field = String::new();
    let mut in_q = false;
    let mut it = src.chars().peekable();
    while let Some(ch) = it.next() {
        if in_q {
            if ch == '"' {
                if it.peek() == Some(&'"') {
                    field.push('"');
                    it.next();
                } else {
                    in_q = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' => in_q = true,
                ',' => rec.push(std::mem::take(&mut field)),
                '\n' => {
                    rec.push(std::mem::take(&mut field));
                    if rec.iter().any(|f| !f.trim().is_empty()) {
                        records.push(std::mem::take(&mut rec));
                    } else {
                        rec.clear();
                    }
                }
                '\r' => {}
                _ => field.push(ch),
            }
        }
    }
    if !field.is_empty() || !rec.is_empty() {
        rec.push(field);
        if rec.iter().any(|f| !f.trim().is_empty()) {
            records.push(rec);
        }
    }
    records
}

pub fn table(path: &Path) -> Result<Vec<HashMap<String, String>>, String> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut rows = parse_csv(&s).into_iter();
    let headers = rows.next().ok_or("csv kosong")?;
    Ok(rows
        .map(|r| {
            headers
                .iter()
                .cloned()
                .zip(r.into_iter())
                .collect::<HashMap<_, _>>()
        })
        .collect())
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in s.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn load_products(root: &str) -> Result<Vec<Product>, String> {
    let rows = table(&Path::new(root).join("data/produk.csv"))?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let get = |k: &str| r.get(k).cloned().unwrap_or_default();
            let sku = get("SKU");
            if sku.is_empty() {
                return None;
            }
            let kind = match get("Type").as_str() {
                "course" => Kind::Course,
                "event" => Kind::Event,
                "service" => Kind::Service,
                _ => Kind::Course,
            };
            let name = get("Nama Singkat");
            Some(Product {
                slug: slugify(&name),
                sku,
                kind,
                name,
                full_name: get("Nama Resmi"),
                category: get("Kategori"),
                price_raw: get("Harga"),
                status: get("Status"),
                segment: get("Segmen"),
                checkout_url: get("URL Landing Page"),
            })
        })
        .collect())
}

fn split_items(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| l.trim().trim_end_matches(',').trim())
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_qa(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (mut q, mut a) = (String::new(), String::new());
    for ln in split_items(s) {
        if let Some(v) = ln.strip_prefix("q:") {
            q = v.trim().into();
        } else if let Some(v) = ln.strip_prefix("a:") {
            a = v.trim().into();
        }
        if !q.is_empty() && !a.is_empty() {
            if !q.contains("[ISI") && !a.contains("[ISI") {
                out.push((q.clone(), a.clone()));
            }
            q.clear();
            a.clear();
        }
    }
    out
}

fn split_obj(s: &str) -> Vec<(String, String)> {
    split_items(s)
        .into_iter()
        .filter_map(|ln| {
            ln.find(", response:").map(|i| {
                let q = ln[..i].trim().to_string();
                let a = ln[i + 11..].trim().to_string();
                (q, a)
            })
        })
        .filter(|(q, a)| !q.contains("[ISI") && !a.contains("[ISI"))
        .collect()
}

pub fn load_insights(root: &str) -> Result<HashMap<String, Insight>, String> {
    let rows = table(&Path::new(root).join("data/wawasan.csv"))?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let sku = r.get("SKU")?.clone();
            if sku.is_empty() {
                return None;
            }
            let get = |k: &str| r.get(k).cloned().unwrap_or_default();
            Some((
                sku,
                Insight {
                    tagline: get("Tagline"),
                    description: get("Deskripsi"),
                    pain: split_items(&get("Pain Point")),
                    benefit: split_items(&get("Benefit")),
                    usp: split_items(&get("USP")),
                    faq: split_qa(&get("FAQ")),
                    objections: split_obj(&get("Keberatan Umum")),
                },
            ))
        })
        .collect())
}
