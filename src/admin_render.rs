//! Halaman admin: kelola user, akses, course, isi, durasi, skor quiz.
//! Semua styling memakai design system terpusat (src/design.rs) — tanpa inline style.
use crate::render::esc;

fn esc_textarea(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
use crate::course::Course;

/// Notifikasi singkat (pesan sukses/gagal dari query string).
fn note(msg: Option<&str>) -> String {
    msg.map(|m| format!("<div class='alert info'>{}</div>", esc(m)))
        .unwrap_or_default()
}

fn form(title: &str, inner: &str, back: &str) -> String {
    format!(
        "<div class=pagehead><div><span class=tag>Admin</span><h1>{title}</h1></div></div>\
<div class=formcard><form method=post>{inner}\
<div class=actions><button class='btn' type=submit>Simpan</button> <a class='ghost' href='{back}'>Batal</a></div></form></div>",
        title = esc(title),
        inner = inner,
        back = esc(back)
    )
}

pub fn shell_admin(title: &str, body: &str, email: &str) -> String {
    crate::course_render::render_shell(title, body, Some(email), true)
}

pub fn users_page(users: &[serde_json::Value], msg: Option<&str>, email: &str) -> String {
    let rows: String = users.iter().map(|u| {
        let em = u["email"].as_str().unwrap_or("");
        let role = u["role"].as_str().unwrap_or("user");
        let active = u["active"].as_bool().unwrap_or(false);
        let courses = u["courses"].as_i64().unwrap_or(0);
        format!("<tr><td>{em}</td><td>{role}</td><td>{st}</td><td class=num>{courses}</td>\
<td><a href='/admin/access?email={em}'>kelola akses</a></td>\
<td><div class=actions><a class='btn-sm' href='/admin/user/edit?email={em}'>edit</a>\
<form class=inline-form method=post action='/admin/user/delete'><input type=hidden name=email value='{em}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus user ini?')\">hapus</button></form></div></td></tr>",
            em = esc(em), role = esc(role), st = crate::design::status_label(active), courses = courses)
    }).collect();
    let body = format!(
        "{subnav}{note}\
<div class=sec><div class=sec-h><h2>Kelola User</h2><span class=see><a class=btn href='/admin/user/new'>+ User baru</a></span></div>\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Email</th><th>Role</th><th>Status</th><th class=num>Course</th><th>Akses</th><th>Aksi</th></tr></thead>\
<tbody>{rows}</tbody></table></div></div>",
        subnav = crate::design::admin_subnav("users"), note = note(msg), rows = rows
    );
    shell_admin("Admin — User", &body, email)
}

pub fn user_edit(email: &str, role: &str, active: bool, is_new: bool) -> String {
    let sel_admin = if role == "admin" { " selected" } else { "" };
    let sel_internal = if role == "internal" { " selected" } else { "" };
    let sel_user = if role != "admin" && role != "internal" {
        " selected"
    } else {
        ""
    };
    let chk = if active { " checked" } else { "" };
    let email_field = if is_new {
        "<div class=formrow><label>Email<input type=email name=email required></label></div>"
            .to_string()
    } else {
        format!(
            "<input type=hidden name=email value='{}'><div class=formrow><label>Email</label><p class=muted><b>{}</b></p></div>",
            esc(email), esc(email)
        )
    };
    let pass_label = if is_new {
        "Password"
    } else {
        "Password baru (kosongkan jika tidak diubah)"
    };
    let inner = format!(
        "{email_field}\
<div class=formrow><label>{pass_label}<input type=password name=password></label></div>\
<div class=formrow><label>Role<select name=role><option value=admin{sel_admin}>admin</option><option value=internal{sel_internal}>internal</option><option value=user{sel_user}>user</option></select></label></div>\
<div class=formrow><label><input type=checkbox name=active value=1{chk}> Aktif</label></div>",
        email_field = email_field, pass_label = pass_label, sel_admin = sel_admin, sel_internal = sel_internal, sel_user = sel_user, chk = chk
    );
    form(
        if is_new { "User Baru" } else { "Edit User" },
        &inner,
        "/admin",
    )
}

pub fn courses_page(
    courses: &[(String, String, String, bool, String)],
    assigns: &[(String, String)],
    msg: Option<&str>,
    email: &str,
) -> String {
    let rows: String = courses.iter().map(|(slug, title, _sku, active, audience)| {
        let aud = if audience.eq_ignore_ascii_case("internal") { "Internal" } else { "Academy" };
        let n = assigns.iter().filter(|(_, s)| s == slug).count();
        format!("<tr><td>{slug}</td><td>{title}</td><td>{aud}</td><td>{st}</td><td class=num>{n}</td>\
<td><div class=actions><a class='btn-sm' href='/admin/course/edit?slug={slug}'>edit</a>\
<a class='btn-sm' href='/admin/assign?slug={slug}'>assignment</a>\
<form class=inline-form method=post action='/admin/course/delete'><input type=hidden name=slug value='{slug}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus course ini?')\">hapus</button></form></div></td></tr>",
            slug = esc(slug), title = esc(title), aud = aud, st = crate::design::status_label(*active), n = n)
    }).collect();
    let body = format!(
        "{subnav}{note}\
<div class=sec><div class=sec-h><h2>Kelola Course</h2></div>\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Slug</th><th>Judul</th><th>Audience</th><th>Status</th><th class=num>Di-assign</th><th>Aksi</th></tr></thead>\
<tbody>{rows}</tbody></table></div></div>",
        subnav = crate::design::admin_subnav("courses"), note = note(msg), rows = rows
    );
    shell_admin("Admin — Course", &body, email)
}

pub fn course_edit(slug: &str, title: &str, active: bool, audience: &str, email: &str) -> String {
    let chk = if active { " checked" } else { "" };
    let is_internal = audience.eq_ignore_ascii_case("internal");
    let sel_internal = if is_internal { " selected" } else { "" };
    let sel_academy = if !is_internal { " selected" } else { "" };
    let inner = format!(
        "<div class=formrow><label>Slug<input name=slug value='{slug}' required></label></div>\
<div class=formrow><label>Judul<input name=title value='{title}' required></label></div>\
<div class=formrow><label>Audience<select name=audience><option value=Academy{sel_academy}>Academy — semua user</option><option value=Internal{sel_internal}>Internal — admin &amp; internal</option></select></label></div>\
<div class=formrow><label><input type=checkbox name=active value=1{chk}> Aktif</label></div>",
        slug = esc(slug),
        title = esc(title),
        sel_academy = sel_academy,
        sel_internal = sel_internal,
        chk = chk
    );
    let body = format!(
        "<div class=pagehead><div><span class=tag>Admin</span><h1>Edit Course</h1></div></div>\
<div class=formcard><form method=post action='/admin/course/save'>{inner}\
<div class=actions><button class='btn' type=submit>Simpan</button> <a class='ghost' href='/admin/courses'>Batal</a></div></form></div>",
        inner = inner
    );
    shell_admin("Admin — Edit Course", &body, email)
}

pub fn assign_page(slug: &str, users: &[serde_json::Value], assigned: &[String]) -> String {
    let boxes: String = users
        .iter()
        .map(|u| {
            let em = u["email"].as_str().unwrap_or("");
            let ck = if assigned.iter().any(|e| e == em) {
                " checked"
            } else {
                ""
            };
            format!(
                "<label><input type=checkbox name=email value='{em}'{ck}> {em}</label>",
                em = esc(em),
                ck = ck
            )
        })
        .collect();
    let inner = format!(
        "<input type=hidden name=slug value='{}'>\
<p class=muted>Centang user yang boleh mengakses course ini.</p>\
<div class=checklist>{}</div>",
        esc(slug),
        boxes
    );
    // CATATAN: assign_page dipanggil tanpa email admin — pakai form() polos
    // (perilaku lama), tapi dengan class design system. Tidak menyentuh backend.
    form(&format!("Assignment — {}", slug), &inner, "/admin/courses")
}

/// Kelola akses course untuk SATU user (tambah/hapus akses).
pub fn access_page(
    email: &str,
    courses: &[Course],
    assigned: &[(String, String, Option<i16>, Option<String>, bool)],
    admin_email: &str,
) -> String {
    let dur_opts = |sel: &Option<i16>| -> String {
        [("1","1 bulan"),("3","3 bulan"),("6","6 bulan"),("12","12 bulan"),("0","Lifetime")]
            .iter().map(|(v,l)| {
                let sv = v.parse::<i16>().unwrap();
                let chosen = match sel { Some(m) if *m > 0 => *m == sv, Some(_) => sv == 0, None => sv == 0 };
                let a = if chosen { " selected" } else { "" };
                format!("<option value='{v}'{a}>{l}</option>")
            }).collect()
    };
    let rows: String = courses.iter().map(|c| {
        let row = assigned.iter().find(|x| x.1 == c.slug);
        let (act, cls, label) = if row.is_some() {
            ("upd", "btn", "Simpan akses")
        } else {
            ("add", "btn", "Tambah akses")
        };
        let (st, berlaku, sel) = match row {
            Some((_,_,m,exp,active)) => {
                let sel = *m;
                let exp = exp.clone().unwrap_or_default();
                if exp.is_empty() {
                    ("<span class='status-dot on'>● Lifetime</span>", "Seumur hidup".to_string(), sel)
                } else if *active {
                    ("<span class='status-dot on'>● Aktif</span>", exp, sel)
                } else {
                    ("<span class='status-dot off'>● Kedaluwarsa</span>", exp, sel)
                }
            },
            None => ("<span class='status-dot off'>○ Tidak ada akses</span>", "-".to_string(), None),
        };
        let hapus = if row.is_some() {
            format!("<form class=inline-form method=post action='/admin/access'>\
<input type=hidden name=email value='{email}'><input type=hidden name=slug value='{slug}'><input type=hidden name=act value='del'>\
<button class='btn-outline-danger' type=submit>Hapus</button></form>", email = esc(email), slug = esc(&c.slug))
        } else { String::new() };
        format!("<tr><td>{title}</td><td class=sub>{slug}</td><td>{st}</td><td class=sub>{berlaku}</td>\
<td><form class=inline-form method=post action='/admin/access'>\
<input type=hidden name=email value='{email}'><input type=hidden name=slug value='{slug}'><input type=hidden name=act value='{act}'>\
<select name=duration class=sel-sm>{opts}</select>\
<button class='{cls}' type=submit>{label}</button></form> {hapus}</td></tr>",
            title = esc(&c.title), slug = esc(&c.slug), st = st, berlaku = esc(&berlaku),
            email = esc(email), act = act, cls = cls, label = label, opts = dur_opts(&sel), hapus = hapus)
    }).collect();
    let user_opts: String = courses
        .iter()
        .map(|c| {
            format!(
                "<option value='{}'>{}</option>",
                esc(&c.slug),
                esc(&c.title)
            )
        })
        .collect();
    let body = format!(
        "{sub}\
<div class=sec><div class=sec-h><h2>Akses Course — {email}</h2><span class=see><a href='/admin/users'>← User</a></span></div>\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Course</th><th>Slug</th><th>Status</th><th>Berlaku s/d</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div></div>\
<div class=sec><div class=sec-h><h2>Tambah akses cepat</h2></div>\
<div class=formcard><form method=post action='/admin/access'>\
<input type=hidden name=email value='{email}'><input type=hidden name=act value='add'>\
<div class=formrow><label>Course<select name=slug>{opts}</select></label>\
<label>Durasi<select name=duration><option value=1>1 bulan</option><option value=3>3 bulan</option><option value=6>6 bulan</option><option value=12>12 bulan</option><option value=0 selected>Lifetime</option></select></label></div>\
<div class=actions><button class='btn' type=submit>Tambah akses</button></div></form></div></div>",
        sub = crate::design::admin_subnav("access"), email = esc(email), rows = rows, opts = user_opts
    );
    shell_admin("Admin — Akses Course", &body, admin_email)
}

/// Daftar course untuk dikelola isinya (termasuk course buatan admin).
pub fn content_list_page(
    courses: &[Course],
    overridden: &[String],
    admin_email: &str,
    msg: Option<&str>,
) -> String {
    let rows: String = courses.iter().map(|c| {
        let src = if overridden.iter().any(|x| x == &c.slug) { "DB (admin)" } else { "courses.json" };
        let v: usize = c.lessons.iter().map(|l| l.videos.len()).sum();
        format!("<tr><td>{title}</td><td class=sub>{slug}</td><td class=num>{v}</td><td>{src}</td>\
<td><div class=actions><a class='btn-sm' href='/admin/content/edit?slug={slug}'>Edit isi</a>\
<form class=inline-form method=post action='/admin/content/delete'><input type=hidden name=slug value='{slug}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus course ini?')\">Hapus</button></form></div></td></tr>",
            title = esc(&c.title), slug = esc(&c.slug), v = v, src = src)
    }).collect();
    let body = format!(
        "{sub}{note}\
<div class=sec><div class=sec-h><h2>Kelola Isi Course</h2><span class=see><a class=btn href='/admin/content/edit'>+ Course baru</a></span></div>\
<p class=muted>Edit judul, materi, dan link video YouTube (ID video) per lesson. Perubahan disimpan di database dan langsung dipakai website.</p>\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Course</th><th>Slug</th><th class=num>Video</th><th>Sumber</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div></div>",
        sub = crate::design::admin_subnav("content"), note = note(msg), rows = rows
    );
    shell_admin("Admin — Isi Course", &body, admin_email)
}

/// Form edit isi course. lessons_json = array Lesson (JSON) di textarea.
pub fn content_edit_page(
    slug: &str,
    title: &str,
    sku: &str,
    lessons_json: &str,
    is_new: bool,
    admin_email: &str,
) -> String {
    let pretty = |raw: &str| -> String {
        match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(mut v) => {
                if let Some(arr) = v.as_array_mut() {
                    for item in arr.iter_mut() {
                        let fixed = item.get("kind").and_then(|x| x.as_str()).map(|k| {
                            match k.to_ascii_lowercase().as_str() {
                                "text" => "Text",
                                "video" => "Video",
                                "quiz" => "Quiz",
                                _ => k,
                            }
                            .to_string()
                        });
                        if let (Some(fixed), Some(obj)) = (fixed, item.as_object_mut()) {
                            obj.insert("kind".into(), serde_json::Value::String(fixed));
                        }
                    }
                }
                serde_json::to_string_pretty(&v).unwrap_or_else(|_| raw.to_string())
            }
            Err(_) => raw.to_string(),
        }
    };
    let example = r##"[{
  "id": "l1",
  "title": "VIDEO 1",
  "order": 1,
  "kind": "Video",
  "content_html": "<p>Isi materi teks di sini (boleh kosong)</p>",
  "source_url": "",
  "wp_id": 0,
  "topics": 0,
  "videos": [
    { "title": "VIDEO 1", "youtube_id": "dQw4w9WgXcQ" },
    { "title": "VIDEO 2", "youtube_id": "9bZkp7q19f0" }
  ],
  "quiz": null
}]"##;
    let val = pretty(if lessons_json.trim().is_empty() {
        example
    } else {
        lessons_json
    });
    let h = if is_new {
        "Course Baru"
    } else {
        "Edit Isi Course"
    };
    let body = format!(
        "{sub}\
<div class=pagehead><div><span class=tag>Admin</span><h1>{h}</h1></div></div>\
<div class=formcard><form method=post action='/admin/content/save'>\
<div class=formrow><label>Slug (url)<input name=slug value='{slug}' required></label></div>\
<div class=formrow><label>Judul course<input name=title value='{title}' required></label></div>\
<div class=formrow><label>SKU (opsional)<input name=sku value='{sku}'></label></div>\
<div class=formrow><label>Isi materi (JSON array)<textarea class=code name=lessons_json rows=22 spellcheck=false>{lessons}</textarea>\
<span class=hint>Setiap lesson bisa punya banyak video; website menampilkan 1 video per halaman. Ganti <b>youtube_id</b> dengan ID video YouTube.</span></label></div>\
<div class=formrow><label><input type=checkbox name=active value=1 checked> Aktif</label></div>\
<div class=actions><button class='btn' type=submit>Simpan Course</button></div></form></div>",
        sub = crate::design::admin_subnav("content"), h = esc(h), slug = esc(slug), title = esc(title), sku = esc(sku), lessons = esc_textarea(&val)
    );
    shell_admin("Admin — Edit Isi", &body, admin_email)
}

/// Skor quiz semua user.
pub fn quiz_scores_page(
    rows: &[(String, String, String, u8, String, String)],
    email: &str,
) -> String {
    let body_rows: String = rows
        .iter()
        .map(|(em, slug, lid, score, qtitle, ctitle)| {
            format!(
                "<tr><td>{em}</td><td>{ctitle}</td><td>{qtitle}</td><td class=num>{score}%</td>\
<td><a href='/courses/{slug}/lessons/{lid}'>lihat</a></td></tr>",
                em = esc(em),
                ctitle = esc(ctitle),
                qtitle = esc(qtitle),
                score = score,
                slug = esc(slug),
                lid = esc(lid)
            )
        })
        .collect();
    let empty = if rows.is_empty() {
        "<div class='empty'><span class=ic>▤</span><b>Belum ada skor quiz.</b></div>"
    } else {
        ""
    };
    let body = format!(
        "{sub}\
<div class=sec><div class=sec-h><h2>Skor Quiz Semua User</h2></div>\
<p class=muted>Total {n} entri skor. Diurutkan berdasarkan email.</p>{empty}\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Email</th><th>Course</th><th>Quiz</th><th class=num>Skor</th><th>Aksi</th></tr></thead><tbody>{body_rows}</tbody></table></div></div>",
        sub = crate::design::admin_subnav("quiz"), n = rows.len(), empty = empty, body_rows = body_rows
    );
    shell_admin("Admin — Skor Quiz", &body, email)
}

/// Halaman CRM Email lokal: kontak + segmentasi (list & tag).
/// Tidak mengirim email — hanya mengelola data kontak dan pengelompokannya.
#[allow(clippy::too_many_arguments)]
pub fn crm_page(
    contacts: &[serde_json::Value],
    labels: &std::collections::HashMap<String, (Vec<String>, Vec<String>)>,
    lists: &[(i64, String, i64)],
    tags: &[(i64, String, i64)],
    filter: Option<&str>,
    msg: Option<&str>,
    email: &str,
    total: i64,
    page: i64,
    per_page: i64,
) -> String {
    fn urlenc(s: &str) -> String {
        s.replace('%', "%25")
            .replace('#', "%23")
            .replace('&', "%26")
            .replace(' ', "%20")
    }
    fn opts(groups: &[(i64, String, i64)], selected: Option<&str>, prefix: &str) -> String {
        let mut s = String::new();
        for (id, name, n) in groups {
            let val = format!("{prefix}{id}");
            let on = if selected == Some(val.as_str()) {
                " selected"
            } else {
                ""
            };
            s.push_str(&format!(
                "<option value='{val}'{on}>{prefix_label}{name} ({n})</option>",
                val = val,
                on = on,
                prefix_label = if prefix == "t:" { "Tag: " } else { "List: " },
                name = esc(name),
                n = n
            ));
        }
        s
    }
    let filter = filter.unwrap_or("");

    let rows: String = contacts.iter().map(|c| {
        let em = c["email"].as_str().unwrap_or("");
        let nm = c["name"].as_str().unwrap_or("");
        let ph = c["phone"].as_str().unwrap_or("");
        let src = c["source"].as_str().unwrap_or("");
        let (ls, ts) = labels.get(em).cloned().unwrap_or_default();
        let lb: String = ls.iter().map(|x| format!("<span class='badge info'>{}</span>", esc(x))).collect();
        let tb: String = ts.iter().map(|x| format!("<span class='badge ok'>{}</span>", esc(x))).collect();
        format!("<tr><td><b>{em}</b><div class=small>{nm}</div></td><td>{ph}<div class=small>{src}</div></td>\
<td>{lb}{tb}</td><td><div class=actions><a class='btn-sm' href='/admin/crm/contact?email={em}'>edit</a>\
<form class=inline-form method=post action='/admin/crm/contact/delete'><input type=hidden name=email value='{em}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus kontak ini?')\">hapus</button></form></div></td></tr>",
            em = esc(em), nm = esc(nm), ph = esc(ph), src = esc(src), lb = lb, tb = tb)
    }).collect();

    let pages = ((total.max(1) + per_page - 1) / per_page).max(1);
    let qf = if filter.is_empty() {
        String::new()
    } else {
        format!("&filter={}", urlenc(filter))
    };
    let pager = format!(
        "<div class=actions style='margin:10px 0'><span class=muted>Halaman {page} / {pages} — {total} kontak</span>\
{prev}<a class='btn-sm' href='/admin/crm?page={next}{qf}'>Berikutnya →</a></div>",
        page = page, pages = pages, total = total, qf = qf,
        prev = if page > 1 { format!("<a class='btn-sm' href='/admin/crm?page={}{}'>← Sebelumnya</a>", page-1, qf) } else { String::new() },
        next = (page+1).min(pages));

    let empty = if contacts.is_empty() {
        "<div class='empty'><span class=ic>▤</span><b>Belum ada kontak.</b><div>Tambah kontak pertama lewat form di atas.</div></div>"
    } else {
        ""
    };

    let groups_html = |kind: &str, title: &str, groups: &[(i64, String, i64)]| {
        let items: String = groups.iter().map(|(id, name, n)| {
            format!("<div class=lesson-item><b>{name}</b> <span class=muted>({n})</span>\\
<form class=inline-form method=post action='/admin/crm/group/delete'><input type=hidden name=kind value='{kind}'>\
<input type=hidden name=id value='{id}'><button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus {name}?')\">hapus</button></form></div>",
                name = esc(name), n = n, kind = kind, id = id)
        }).collect();
        let placeholder = if kind == "tag" {
            "Nama tag baru"
        } else {
            "Nama list baru"
        };
        format!("<div class=card><h3>{title} <span class=muted>({cnt})</span></h3>\
<div class=seg-items>{items}</div>\
<form class=inline-form method=post action='/admin/crm/group/add'><input type=hidden name=kind value='{kind}'>\
<input name=name placeholder='{placeholder}' required><button class=btn-sm type=submit>+ Tambah</button></form></div>",
            title = title, items = items, cnt = groups.len(), kind = kind, placeholder = placeholder)
    };

    let body = format!(
        "{sub}{note}\
<div class=sec><div class=sec-h><h2>CRM Email — Kontak</h2><span class=see>{n} kontak tersimpan</span></div>\
<div class=cards><div class=card><div class=sub>Total kontak</div><h3>{n}</h3></div>\
<div class=card><div class=sub>List segmentasi</div><h3>{nl}</h3></div>\
<div class=card><div class=sub>Tag</div><h3>{nt}</h3></div></div>\
<div class=formcard><h3>Tambah / ubah kontak</h3>\
<form class=formrow method=post action='/admin/crm/contact'>\
<input name=email placeholder='email@contoh.com' type=email required>\
<input name=name placeholder='Nama'>\
<input name=phone placeholder='No. HP'>\
<input name=source placeholder='Sumber (mis. workshop)'>\
<button class=btn type=submit>Simpan kontak</button></form>\
<p class=muted>Kontak dengan email yang sama akan diperbarui.</p></div>\
<form class=filterform method=get action='/admin/crm'>\
<select name=filter onchange='this.form.submit()'>\
<option value=''>Semua kontak</option>{lo}{to}</select>\
</form>{empty}{pager}\
<div class=table-wrap><table class=tbl><thead>\
<tr><th>Kontak</th><th>Kontak detail</th><th>List &amp; Tag</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div></div>\
<div class=sec><div class=sec-h><h2>Segmentasi</h2></div>\
<div class=seg-grid>{listbox}{tagbox}</div></div>",
        sub = crate::design::admin_subnav("crm"), note = note(msg), n = total,
        nl = lists.len(), nt = tags.len(), lo = opts(lists, Some(filter), "l:"), to = opts(tags, Some(filter), "t:"),
        empty = empty, rows = rows, pager = pager,
        listbox = groups_html("list", "List", lists), tagbox = groups_html("tag", "Tag", tags)
    );
    shell_admin("Admin — CRM Email", &body, email)
}

/// Form edit satu kontak (dipakai saat klik "edit" dari tabel).
/// Segmentasi (list/tag) dikelola di sini agar tabel tetap ringkas.
pub fn crm_contact_edit(
    contact: &serde_json::Value,
    email: &str,
    lists: &[(i64, String, i64)],
    tags: &[(i64, String, i64)],
    cur_lists: &[String],
    cur_tags: &[String],
) -> String {
    let em = contact["email"].as_str().unwrap_or("");
    let nm = contact["name"].as_str().unwrap_or("");
    let ph = contact["phone"].as_str().unwrap_or("");
    let src = contact["source"].as_str().unwrap_or("");
    fn seg_ui(
        kind: &str,
        title: &str,
        groups: &[(i64, String, i64)],
        current: &[String],
        em: &str,
        add_label: &str,
        del_label: &str,
    ) -> String {
        let items: String = groups
            .iter()
            .map(|(id, name, _)| {
                let has = current.iter().any(|x| x == name);
                let (act, txt, cls) = if has {
                    ("del", del_label, "btn-outline-danger")
                } else {
                    ("add", add_label, "btn-sm")
                };
                format!(
                    "<form class=inline-form method=post action='/admin/crm/link'>\
<input type=hidden name=email value='{em}'><input type=hidden name=kind value='{kind}'>\
<input type=hidden name=id value='{id}'><input type=hidden name=act value='{act}'>\
<button class='{cls}' type=submit>{txt} {name}</button></form>",
                    em = esc(em),
                    kind = kind,
                    id = id,
                    act = act,
                    cls = cls,
                    txt = txt,
                    name = esc(name)
                )
            })
            .collect();
        format!("<div class=card><h3>{title} <span class=muted>({cnt})</span></h3><div class=seg-items>{items}</div></div>",
            title = title, items = items, cnt = groups.len())
    }
    let list_ui = seg_ui("list", "List", lists, cur_lists, em, "masuk", "keluar");
    let tag_ui = seg_ui("tag", "Tag", tags, cur_tags, em, "tag", "hapus");
    let body = format!(
        "{sub}<div class=pagehead><div><span class=tag>CRM Email</span><h1>Ubah Kontak</h1></div></div>\
<div class=formcard><form method=post action='/admin/crm/contact'>\
<input type=hidden name=orig value='{em}'>\
<div class=field><label>Email</label><input name=email value='{em}' type=email required></div>\
<div class=field><label>Nama</label><input name=name value='{nm}'></div>\
<div class=field><label>No. HP</label><input name=phone value='{ph}'></div>\
<div class=field><label>Sumber</label><input name=source value='{src}'></div>\
<div class=actions><button class=btn type=submit>Simpan</button> <a class='ghost' href='/admin/crm'>Batal</a></div></form></div>\
<div class=sec><div class=sec-h><h2>Segmentasi — {em}</h2></div>\
<div class=seg-grid>{list_ui}{tag_ui}</div></div>",
        sub = crate::design::admin_subnav("crm"), em = esc(em), nm = esc(nm), ph = esc(ph), src = esc(src),
        list_ui = list_ui, tag_ui = tag_ui
    );
    shell_admin("Admin — Ubah Kontak", &body, email)
}

/// Preview hasil baca CSV: (total baris, email valid, email kosong/duplikat dalam file, contoh 5 email).
pub type CrmImportPreview = (usize, usize, usize, Vec<String>);

/// Halaman impor kontak dari CSV lokal di server (data/audience_csv).
#[allow(clippy::too_many_arguments)]
pub fn crm_import_page(
    files: &[(String, String)], // (value, label)
    current: &str,
    lists: &[(i64, String, i64)],
    tags: &[(i64, String, i64)],
    preview: Option<&CrmImportPreview>,
    sel_list: i64,
    sel_tag: i64,
    msg: Option<&str>,
    email: &str,
) -> String {
    fn opts(groups: &[(i64, String, i64)], prefix: &str, selected: i64) -> String {
        let mut o = format!("<option value=''>— tidak ada —</option>");
        for (id, name, count) in groups {
            let sel = if *id == selected { " selected" } else { "" };
            o.push_str(&format!(
                "<option value='{}{}'{}>{} ({})</option>",
                prefix,
                id,
                sel,
                esc(name),
                count
            ));
        }
        o
    }
    let file_opts = files
        .iter()
        .map(|(v, l)| {
            let sel = if v == current { " selected" } else { "" };
            format!("<option value='{}'{}>{}</option>", esc(v), sel, esc(l))
        })
        .collect::<Vec<_>>()
        .join("");
    let (total, valid, skipped, sample) = match preview {
        Some((t, v, s, ex)) => (*t, *v, *s, ex.clone()),
        None => (0, 0, 0, Vec::new()),
    };
    let sample_html = if sample.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=card><h3>Contoh email valid</h3><div class=small>{}</div></div>",
            sample
                .iter()
                .map(|e| esc(e))
                .collect::<Vec<_>>()
                .join("<br>")
        )
    };
    let notice = msg
        .map(|m| {
            format!(
                "<div class='badge ok' style='display:block;margin-bottom:12px'>{}</div>",
                esc(m)
            )
        })
        .unwrap_or_default();
    let body = format!(
        r#"
<div class=admin-wrap>{sub}
<h1>Impor Kontak CRM</h1>{notice}
<div class=grid>
 <div class=card><div class=small>Baris dibaca</div><div class=kpi>{total}</div></div>
 <div class=card><div class=small>Email valid</div><div class=kpi>{valid}</div></div>
 <div class=card><div class=small>Lewati (tanpa email/duplikat)</div><div class=kpi>{skipped}</div></div>
</div>
<div class=card><h2>Sumber CSV &amp; segmentasi</h2>
<form method=get action='/admin/crm/import' class=form-grid>
<div class=field><label>File CSV</label><select name=src>{file_opts}</select></div>
<div class=field><label>List</label><select name=list_id>{list_opts}</select></div>
<div class=field><label>Tag</label><select name=tag_id>{tag_opts}</select></div>
<div class=actions><button class=btn-sm type=submit>Pratinjau</button> <a class=ghost href='/admin/crm'>Kembali ke CRM</a></div>
</form>
<div class=small>Baris tanpa email dilewati. Email yang sama diperbarui, bukan diduplikat. List/Tag opsional.</div>
</div>
{sample_html}
<div class=card><h2>Jalankan impor</h2>
<form method=post action='/admin/crm/import'>
<input type=hidden name=src value='{src_a}'>
<input type=hidden name=list_id value='{list_a}'>
<input type=hidden name=tag_id value='{tag_a}'>
<div class=actions>
 <button class=btn type=submit name=dry value=1>Pratinjau saja (dry run)</button>
 <button class=btn type=submit name=dry value=0>Impor {valid} kontak</button>
</div>
</form>
<div class=small>Hanya file dalam daftar di atas yang bisa diimpor. Tidak ada pengiriman email.</div>
</div></div>"#,
        sub = crate::design::admin_subnav("crm"),
        notice = notice,
        total = total,
        valid = valid,
        skipped = skipped,
        file_opts = file_opts,
        list_opts = opts(lists, "l:", sel_list),
        tag_opts = opts(tags, "t:", sel_tag),
        sample_html = sample_html,
        src_a = esc(current),
        list_a = sel_list.to_string(),
        tag_a = sel_tag.to_string(),
    );
    shell_admin("Admin — Impor Kontak CRM", &body, email)
}

// ---- Campaign & Automation: daftar + editor (konsep FluentCRM) ----
fn status_badge(st: &str) -> String {
    let cls = match st {
        "published" => "ok",
        "archived" => "info",
        _ => "warn",
    };
    format!(
        "<span class='badge {cls}'>{st}</span>",
        cls = cls,
        st = esc(st)
    )
}

pub fn campaign_page(
    rows: &[serde_json::Value],
    msg: Option<&str>,
    email: &str,
    csrf: &str,
) -> String {
    let body_rows: String = rows.iter().map(|r| {
        let id = r["id"].as_i64().unwrap_or(0);
        format!("<tr><td><b>{t}</b><div class=small>/{sl}</div></td><td>{sb}</td>\
<td>{su}<div class=small>{ph}</div></td><td class=small>{up}</td>\
<td><div class=actions><a class='btn-sm' href='/admin/campaign/edit?id={id}'>edit</a>\
<form class=inline-form method=post action='/admin/campaign/delete'><input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus campaign ini?')\">hapus</button></form></div></td></tr>",
            t = esc(r["title"].as_str().unwrap_or("")), sl = esc(r["slug"].as_str().unwrap_or("")),
            sb = status_badge(r["status"].as_str().unwrap_or("draft")),
            su = esc(r["subject"].as_str().unwrap_or("")), ph = esc(r["pre_header"].as_str().unwrap_or("")),
            up = esc(r["updated_at"].as_str().unwrap_or("")), id = id)
    }).collect();
    let empty = if rows.is_empty() {
        "<div class=empty>Belum ada campaign. Import dari FluentCRM atau buat baru.</div>"
    } else {
        ""
    };
    let body = format!("<div class=subnav-h>{sub}</div>{note}\
<div class=sec><div class=sec-h><h2>Campaign <span class=muted>({n})</span></h2>\
<a class='btn-sm' href='/admin/campaign/edit?id=0'>+ Campaign baru</a></div>\
{empty}<div class=table-wrap><table class=tbl><thead><tr><th>Judul</th><th>Status</th>\
<th>Subject email</th><th>Diperbarui</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div></div>",
        sub = crate::design::admin_subnav("campaign"), note = note(msg), n = rows.len(), empty = empty, rows = body_rows);
    shell_admin("Admin — Campaign", &body, email)
}

pub fn campaign_edit(
    r: Option<&serde_json::Value>,
    msg: Option<&str>,
    email: &str,
    csrf: &str,
    smtp_ready: bool,
    quota: i64,
    log: &[serde_json::Value],
) -> String {
    let g = |k: &str| r.and_then(|v| v[k].as_str()).unwrap_or("");
    let id = r.and_then(|v| v["id"].as_i64()).unwrap_or(0);
    let st = g("status");
    let opt = |v: &str, lb: &str| {
        format!(
            "<option value='{v}'{on}>{lb}</option>",
            v = v,
            on = if st == v { " selected" } else { "" }
        )
    };
    let sendpanel = if id == 0 {
        String::new()
    } else {
        let logrows = log
            .iter()
            .map(|l| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    l["sent_at"].as_str().unwrap_or(""),
                    l["email"].as_str().unwrap_or(""),
                    l["status"].as_str().unwrap_or(""),
                    l["error"].as_str().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("");
        let st = if smtp_ready {
            format!("<div class=note>SMTP aktif · kuota hari ini: {quota}/200</div>\
<div class=actions><form class=inline-form method=post action='/admin/campaign/send_test'><input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'><input name=email type=email placeholder='email uji' required><button class=btn type=submit>Kirim Uji</button></form>\
<form class=inline-form method=post action='/admin/campaign/send_segment'><input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'><input name=limit type=number min=1 max=200 value=25><button class=btn type=submit>Kirim ke Segmen</button></form></div>\
<div class=sec-h><h3>Log pengiriman</h3></div><table class=tbl><tr><th>Waktu</th><th>Email</th><th>Status</th><th>Error</th></tr>{logrows}</table>", csrf=esc(&csrf), id=id, quota=quota, logrows=logrows)
        } else {
            "<div class=note>SMTP belum terkonfigurasi. Isi SMTP_HOST/SMTP_PORT/SMTP_USER/SMTP_PASS/SMTP_FROM di env layanan.</div>".to_string()
        };
        format!("<div class=sec-h><h3>Kirim Email</h3></div>{}", st)
    };
    let body = format!("<div class=subnav-h>{sub}</div>{note}\
<div class=formcard><form method=post action='/admin/campaign/save'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'>\
<div class=form-grid><label>Judul<input name=title value='{title}' required></label>\
<label>Slug<input name=slug value='{slug}'></label>\
<label>Status<select name=status>{so}{po}{ao}</select></label>\
<label>Subject email<input name=subject value='{subject}'></label></div>\
<label>Pre-header<input name=pre_header value='{pre}'></label>\
<label>Isi email (HTML)<textarea name=body rows=16>{bodytxt}</textarea></label>\
<div class=actions><button class=btn type=submit>Simpan</button> <a class=ghost href='/admin/campaign'>Batal</a></div>\
</form></div>{sendpanel}",
        sub = crate::design::admin_subnav("campaign"), note = note(msg), id = id, csrf = esc(csrf),
        title = esc(g("title")), slug = esc(g("slug")), subject = esc(g("subject")), pre = esc(g("pre_header")),
        so = opt("draft", "Draft"), po = opt("published", "Published"), ao = opt("archived", "Archived"),
        bodytxt = esc_textarea(g("body")), sendpanel = sendpanel);
    shell_admin("Admin — Edit Campaign", &body, email)
}

pub fn automation_page(
    rows: &[serde_json::Value],
    msg: Option<&str>,
    email: &str,
    csrf: &str,
) -> String {
    let body_rows: String = rows.iter().map(|r| {
        let id = r["id"].as_i64().unwrap_or(0);
        let trig: serde_json::Value = serde_json::from_str(r["settings"].as_str().unwrap_or("{}")).unwrap_or_default();
        let tags = trig["tags"].as_array().map(|a| a.len()).unwrap_or(0);
        format!("<tr><td><b>{t}</b><div class=small>{id}</div></td><td>{sb}</td>\
<td>{trig}<div class=small>{tags} tag pemicu</div></td><td>{sub}</td><td class=small>{up}</td>\
<td><div class=actions><a class='btn-sm' href='/admin/automation/edit?id={id}'>edit</a>\
<form class=inline-form method=post action='/admin/automation/delete'><input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'>\
<button class='btn-outline-danger' type=submit onclick=\"return confirm('Hapus automation ini?')\">hapus</button></form></div></td></tr>",
            t = esc(r["title"].as_str().unwrap_or("")), id = id,
            sb = status_badge(r["status"].as_str().unwrap_or("draft")),
            trig = esc(r["trigger"].as_str().unwrap_or("")), tags = tags,
            sub = r["subscribers_count"].as_i64().unwrap_or(0),
            up = esc(r["updated_at"].as_str().unwrap_or("")))
    }).collect();
    let empty = if rows.is_empty() {
        "<div class=empty>Belum ada automation.</div>"
    } else {
        ""
    };
    let body = format!("<div class=subnav-h>{sub}</div>{note}\
<div class=sec><div class=sec-h><h2>Automation <span class=muted>({n})</span></h2>\
<a class='btn-sm' href='/admin/automation/edit?id=0'>+ Automation baru</a></div>\
{empty}<div class=table-wrap><table class=tbl><thead><tr><th>Judul</th><th>Status</th>\
<th>Trigger</th><th>Kontak</th><th>Diperbarui</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div></div>",
        sub = crate::design::admin_subnav("automation"), note = note(msg), n = rows.len(), empty = empty, rows = body_rows);
    shell_admin("Admin — Automation", &body, email)
}

pub fn automation_edit(
    r: Option<&serde_json::Value>,
    tags: &[(i64, String)],
    tag_map: &[(i64, i64)],
    steps: &[serde_json::Value],
    campaigns: &[(i64, String)],
    enrollments: &[serde_json::Value],
    runs: &[serde_json::Value],
    msg: Option<&str>,
    email: &str,
    csrf: &str,
) -> String {
    let g = |k: &str| r.and_then(|v| v[k].as_str()).unwrap_or("");
    let id = r.and_then(|v| v["id"].as_i64()).unwrap_or(0);
    let st = g("status");
    let settings: serde_json::Value = serde_json::from_str(g("settings")).unwrap_or_default();
    let conditions: serde_json::Value = serde_json::from_str(g("conditions")).unwrap_or_default();
    let src_ids: Vec<i64> = g("source_tag_ids")
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    let sel: Vec<String> = if src_ids.is_empty() {
        settings["tags"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|v| {
                        v.as_i64()
                            .unwrap_or(v.as_str().and_then(|s| s.parse().ok()).unwrap_or(0))
                    })
                    .map(|x| x.to_string())
                    .collect()
            })
            .unwrap_or_default()
    } else {
        src_ids
            .iter()
            .filter_map(|sid| {
                tag_map
                    .iter()
                    .find(|(s, _)| s == sid)
                    .map(|(_, l)| l.to_string())
            })
            .collect()
    };
    let tag_opts: String = tags.iter().map(|(tid, name)| {
        let on = if sel.contains(&tid.to_string()) { " checked" } else { "" };
        format!("<label class=chk data-name='{name_lc}'><input type=checkbox name=trigger_tags value='{tid}'{on}> <span>{name}</span></label>",
            tid = tid, on = on, name = esc(name), name_lc = esc(&name.to_lowercase()))
    }).collect();
    let run = settings["run_multiple"]
        .as_str()
        .unwrap_or_else(|| conditions["run_multiple"].as_str().unwrap_or("no"));
    let force = settings["__force_run_actions"].as_str().unwrap_or("no");
    let any = settings["select_type"].as_str().unwrap_or("any");
    let opt = |v: &str, lb: &str| {
        format!(
            "<option value='{v}'{on}>{lb}</option>",
            v = v,
            on = if st == v { " selected" } else { "" }
        )
    };
    let selopt = |v: &str, lb: &str, cur: &str| {
        format!(
            "<option value='{v}'{on}>{lb}</option>",
            v = v,
            on = if cur == v { " selected" } else { "" }
        )
    };
    let tagpick_js = r#"<script>
(function(){
var l=document.getElementById('taglist'),q=document.getElementById('tagsearch'),c=document.getElementById('tagcount'),ch=document.getElementById('tagchips');
function up(){
var boxes=[].slice.call(l.querySelectorAll('input[type=checkbox]')),on=[];
for(var i=0;i<boxes.length;i++){if(boxes[i].checked)on.push(boxes[i])}
c.textContent=on.length+' tag dipilih';
var h='';for(var j=0;j<on.length;j++){var b=on[j],n=b.parentNode.getAttribute('data-name');h+='<span class=tagchip>'+n+' <b data-tid='+b.value+'>&times;</b></span>'}
ch.innerHTML=h;
var bs=ch.querySelectorAll('b');for(var k=0;k<bs.length;k++){bs[k].onclick=(function(tid){return function(){var b=l.querySelector('input[value="'+tid+'"]');if(b){b.checked=false;up()}}})(bs[k].getAttribute('data-tid'))}
}
l.addEventListener('change',up);
q.addEventListener('input',function(){var v=q.value.toLowerCase().trim(),es=l.children;for(var i=0;i<es.length;i++){es[i].style.display=es[i].getAttribute('data-name').indexOf(v)>=0?'':'none'}});
up();
})();
</script>"#;
    let body = format!("<div class=subnav-h>{sub}</div>{note}\
<div class=formcard><form method=post action='/admin/automation/save'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=id value='{id}'>\
<div class=form-grid><label>Judul<input name=title value='{title}' required></label>\
<label>Status<select name=status>{so}{po}{ao}</select></label>\
<label>Trigger<select name=trigger>{tr}</select></label></div>\
<div class=sec-h><h3>Ketika kontak masuk ke tag</h3></div>\
<div class=tagpick>\
<div class=tagpick-top><input class=tagsearch id=tagsearch type=search placeholder='Cari tag…' autocomplete=off><span class=tagcount id=tagcount></span></div>\
<div class=tagchips id=tagchips></div>\
<div class=taglist id=taglist>{tag_opts}</div>\
</div>\
{tagpick_js}\

<div class=form-grid><label>Jalankan<select name=select_type>{any}{all}</select></label>\
<label>Jalankan berulang<select name=run_multiple>{rno}{ryes}</select></label>\
<label>Abaiarkan status kontak<select name=force>{fno}{fyes}</select></label></div>\
<label>Deskripsi<textarea name=description rows=3>{desc}</textarea></label>\
<div class=actions><button class=btn type=submit>Simpan</button> <a class=ghost href='/admin/automation'>Batal</a></div>\
</form></div>{steps_section}{run_section}",
        sub = crate::design::admin_subnav("automation"), note = note(msg), id = id, csrf = esc(csrf),
        title = esc(g("title")), so = opt("draft", "Draft"), po = opt("published", "Published"), ao = opt("archived", "Archived"),
        tr = "<option value='fluentcrm_contact_added_to_tags'>Tag Applied — kontak masuk ke tag</option>",
        tag_opts = tag_opts, tagpick_js = tagpick_js, any = selopt("any", "Salah satu tag (any)", any), all = selopt("all", "Semua tag (all)", any),
        rno = selopt("no", "Sekali", run), ryes = selopt("yes", "Setiap kali", run),
        fno = selopt("no", "Tidak", force), fyes = selopt("yes", "Ya", force),
        desc = esc_textarea(g("description")), steps_section = automation_steps_section(id, steps, tags, campaigns, csrf),
        run_section = automation_run_section(id, enrollments, runs, csrf));
    shell_admin("Admin — Edit Automation", &body, email)
}

/// Bagian langkah automation — mengikuti konsep FluentCRM (docs.fluentcrm.com).
/// Trigger → Primary/Email Actions → Goals/Benchmark → Conditional (Yes/No).
pub fn automation_steps_section(
    automation_id: i64,
    steps: &[serde_json::Value],
    tags: &[(i64, String)],
    campaigns: &[(i64, String)],
    csrf: &str,
) -> String {
    let esc = crate::render::esc;
    let GOALS: &[(&str, &str)] = &[
        ("contact_added_to_list", "Kontak masuk List"),
        ("list_removed", "Kontak keluar List"),
        ("tag_applied", "Tag diterapkan"),
        ("tag_removed", "Tag dicabut"),
        ("link_click", "Link diklik"),
        ("email_sequence_completed", "Sequence email selesai"),
        ("woocommerce_order", "Order WooCommerce diterima"),
        ("edd_order", "Order EDD sukses"),
        ("fluentcart_paid", "Order FluentCart dibayar"),
        ("surecart_order", "Order SureCart diterima"),
        ("edd_recurring", "Langganan EDD aktif"),
    ];
    let PARAMS: &[(&str, &str)] = &[
        ("first_name", "First Name"),
        ("last_name", "Last Name"),
        ("email", "Email"),
        ("city", "City"),
        ("state", "State"),
        ("country", "Country"),
        ("phone", "Phone"),
        ("tags", "Tags"),
        ("lists", "Lists"),
        ("wp_role", "WP User Role"),
        ("status", "Status"),
        ("last_email_sent", "Last Email Sent"),
        ("last_email_clicked", "Last Email Clicked"),
        ("last_email_open", "Last Email Open"),
    ];
    let OPS: &[(&str, &str)] = &[
        ("equals", "="),
        ("not_equals", "≠"),
        ("includes", "mengandung"),
        ("not_includes", "tidak mengandung"),
        ("empty", "kosong"),
        ("not_empty", "tidak kosong"),
        ("greater_than", ">"),
        ("less_than", "<"),
    ];
    let opt = |items: &[(&str, &str)], cur: &str| {
        items
            .iter()
            .map(|(v, l)| {
                format!(
                    "<option value='{v}'{on}>{l}</option>",
                    v = v,
                    on = if cur == *v { " selected" } else { "" },
                    l = esc(l)
                )
            })
            .collect::<String>()
    };

    let mut rows = String::new();
    for (i, st) in steps.iter().enumerate() {
        let sid = st["id"].as_i64().unwrap_or(0);
        let kind = st["kind"].as_str().unwrap_or("wait");
        let cfg: serde_json::Value = st["cfg"]
            .as_str()
            .and_then(|x| serde_json::from_str(x).ok())
            .unwrap_or_default();
        let g = |k: &str| cfg[k].as_str().unwrap_or("");
        let goal_name = GOALS
            .iter()
            .find(|(v, _)| *v == g("goal_type"))
            .map(|(_, l)| *l)
            .unwrap_or("Goal");
        let label = match kind {
            "wait" => format!("Tunggu {}", esc(g("amount"))),
            "email" => format!("Kirim email: {}", esc(g("subject"))),
            "goal" => format!("Goal: {goal}", goal = esc(goal_name)),
            "condition" => format!(
                "Syarat: {} kondisi",
                cfg["rules"].as_array().map(|a| a.len()).unwrap_or(0)
            ),
            _ => esc(kind),
        };
        let detail = match kind {
            "wait" => format!(
                "Tipe: {} · {}{}",
                esc(g("wait_type")),
                esc(g("amount")),
                esc(g("unit"))
            ),
            "email" => {
                let c = cfg["campaign_id"].as_str().unwrap_or("");
                if c.is_empty() {
                    format!("Subject: {}", esc(g("subject")))
                } else {
                    format!("Campaign #{}", esc(c))
                }
            }
            "goal" => format!(
                "Benchmark: {} · langsung masuk: {}",
                esc(g("benchmark")),
                esc(g("direct_entry"))
            ),
            "condition" => format!("Cocok: {} · cabang Ya/Tersedia", esc(g("match_mode"))),
            _ => String::new(),
        };
        let camp_opts = campaigns
            .iter()
            .map(|(id, t)| {
                format!(
                    "<option value='{id}'{on}>{t}</option>",
                    id = id,
                    on = if cfg["campaign_id"].as_str().unwrap_or("") == id.to_string() {
                        " selected"
                    } else {
                        ""
                    },
                    t = esc(t)
                )
            })
            .collect::<String>();
        let tag_opts: String = tags
            .iter()
            .map(|(tid, nm)| {
                let sel = if g("tag") == tid.to_string() {
                    " selected"
                } else {
                    ""
                };
                format!("<option value='{tid}'{sel}>{}</option>", esc(nm))
            })
            .collect();
        let fields = match kind {
            "wait" => {
                let wt = g("wait_type");
                let extra = match wt {
                    "date" => format!("<div class=formrow><label>Tanggal</label><input name=f_date type=date value='{}'></div>\
<div class=formrow><label>Jam</label><input name=f_time type=time value='{}'></div>", esc(g("date")), esc(g("time"))),
                    "weekday" => format!("<div class=formrow><label>Hari (0=Min, 1=Sen, …)</label><input name=f_weekday value='{}' placeholder='1,3,5'></div>\
<div class=formrow><label>Jam</label><input name=f_time type=time value='{}'></div>", esc(g("weekday")), esc(g("time"))),
                    "custom_field" => format!("<div class=formrow><label>Nama custom field</label><input name=f_custom_field value='{}'></div>", esc(g("custom_field"))),
                    _ => format!("<div class=formrow><label>Jumlah</label><input name=f_amount type=number min=1 value='{}'></div>\
<div class=formrow><label>Unit</label><select name=f_unit>{}</select></div>", esc(g("amount")),
                        opt(&[("menit","menit"),("jam","jam"),("hari","hari"),("bulan","bulan")], g("unit"))),
                };
                format!("<div class=formrow><label>Tipe tunggu</label><select name=f_wait_type>{}</select></div>{extra}",
                    opt(&[("period","Periode"),("date","Sampai tanggal"),("weekday","Hari tertentu"),("custom_field","Custom field")], wt))
            }
            "email" => format!("<div class=formrow><label>Gunakan campaign (opsional)</label><select name=f_campaign_id><option value=''>— tulis sendiri —</option>{camp}</select></div>\
<div class=formrow><label>Subject</label><input name=f_subject value='{sub}'></div>\
<div class=formrow><label>Pre-header</label><input name=f_preheader value='{pre}'></div>\
<div class=formrow><label>Isi email</label><textarea name=f_body rows=5>{body}</textarea></div>",
                camp = camp_opts, sub = esc(g("subject")), pre = esc(g("preheader")), body = esc(g("body"))),
            "goal" => {
                let gt = g("goal_type");
                let extra = match gt {
                    "tag_applied" | "tag_removed" => format!("<div class=formrow><label>Tag</label><select name=f_tag>{tag}</select></div>\
<div class=formrow><label>Jalankan ketika</label><select name=f_run_when>{}</select></div>",
                        opt(&[("any","tag mana saja"),("all","semua tag")], g("run_when")), tag = tag_opts),
                    "contact_added_to_list" | "list_removed" => format!("<div class=formrow><label>ID List (kosong = semua)</label><input name=f_list_ids value='{}' placeholder='1,2'></div>\
<div class=formrow><label>Jalankan ketika</label><select name=f_run_when>{}</select></div>",
                        esc(g("list_ids")), opt(&[("any","list mana saja"),("all","semua list")], g("run_when"))),
                    "link_click" => format!("<div class=formrow><label>Link (dibuat otomatis oleh sistem)</label><input name=f_link value='{}'></div>\
<div class=formrow><label>Redirect ke</label><input name=f_redirect value='{}'></div>", esc(g("link")), esc(g("redirect"))),
                    "email_sequence_completed" => format!("<div class=formrow><label>ID Sequence (kosong = semua)</label><input name=f_sequence_ids value='{}'></div>", esc(g("sequence_ids"))),
                    _ => format!("<div class=formrow><label>Produk/kategori target (kosong = semua)</label><input name=f_products value='{}' placeholder='123,456'></div>\
<div class=formrow><label>Tipe pembelian</label><select name=f_purchase>{}</select></div>",
                        esc(g("products")), opt(&[("any","pembelian apa saja"),("first","pembelian pertama"),("repeat","dari pembelian ke-2")], g("purchase"))),
                };
                format!("<div class=formrow><label>Jenis Goal</label><select name=f_goal_type>{}</select></div>\
<div class=formrow><label>Benchmark</label><select name=f_benchmark>{}</select></div>\
<div class=formrow><label><input type=checkbox name=f_direct_entry value='1'{de}> Kontak boleh langsung masuk di titik ini</label></div>{extra}",
                    opt(GOALS, gt), opt(&[("optional","Optional — lanjut tanpa menunggu"),("required","Required — tunggu goal ini")], g("benchmark")),
                    de = if g("direct_entry") == "1" { " checked" } else { "" })
            }
            "condition" => {
                let mut rules = cfg["rules"].as_array().cloned().unwrap_or_default();
                if rules.is_empty() { rules.push(serde_json::json!({"param": "tags", "op": "includes", "value": ""})); }
                let mut rule_html = String::new();
                for (j, rule) in rules.iter().enumerate() {
                    let p = rule["param"].as_str().unwrap_or("");
                    let o = rule["op"].as_str().unwrap_or("");
                    let v = rule["value"].as_str().unwrap_or("");
                    let idx = j.to_string();
                    rule_html.push_str(&format!("<div class=formrow><label>Kondisi {no} — parameter</label><select name=f_param_{idx}>{plist}</select>\
<input name=f_op_{idx} placeholder='operator' value='{op}' list=oplist><input name=f_value_{idx} placeholder='nilai' value='{val}'></div>",
                        no = j + 1, idx = idx, plist = opt(PARAMS, p), op = esc(o), val = esc(v)));
                }
                format!("<div class=formrow><label>Cocokkan</label><select name=f_match_mode>{}</select></div>\
<div class=formrow><label>Jumlah kondisi</label><input name=f_rule_count type=number min=1 max=10 value='{}'></div>\
{rules_html}<div class=hint>Setiap kondisi: parameter, operator (=, ≠, includes, empty, >, <), nilai. Cabang <b>Ya</b> / <b>Tidak</b> ditentukan saat eksekusi.</div>\
<datalist id=oplist>{ops}</datalist>",
                    opt(&[("all","semua kondisi (AND)"),("any","salah satu (OR)")], g("match_mode")),
                    rules.len().max(1), rules_html = rule_html, ops = OPS.iter().map(|(v, l)| format!("<option value='{v}'>{l}</option>", v = v, l = esc(l))).collect::<String>())
            }
            _ => String::new(),
        };
        let up = if i > 0 {
            "<button class=btn-sm type=submit name=act value=up>↑</button>".into()
        } else {
            String::new()
        };
        let down = if i + 1 < steps.len() {
            "<button class=btn-sm type=submit name=act value=down>↓</button>".into()
        } else {
            String::new()
        };
        let ico = match kind {
            "wait" => "⏱",
            "email" => "✉",
            "goal" => "✓",
            "condition" => "◇",
            _ => "•",
        };
        let branch = if kind == "condition" {
            let yes_lbl = if steps.iter().any(|x| x["parent_step_id"].as_i64().unwrap_or(0) == sid && x["branch"].as_str().unwrap_or("") == "yes") { "langkah" } else { "selesai" };
            let no_lbl = if steps.iter().any(|x| x["parent_step_id"].as_i64().unwrap_or(0) == sid && x["branch"].as_str().unwrap_or("") == "no") { "langkah" } else { "selesai" };
            format!("<div class=flow-branch><span class=yes>Ya → {yes_lbl}</span><span class=no>Tidak → {no_lbl}</span></div>\
<div class=flow-branch><form method=post action='/admin/automation/step/add'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=automation_id value='{aid}'>\
<input type=hidden name=parent_step_id value='{sid}'><input type=hidden name=branch value=yes>\
<select name=kind><option value=wait>Tunggu</option><option value=email>Kirim Email</option><option value=goal>Goal</option><option value=condition>Condition</option></select>\
<button class=btn-sm type=submit>+ Ya</button></form>\
<form method=post action='/admin/automation/step/add'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=automation_id value='{aid}'>\
<input type=hidden name=parent_step_id value='{sid}'><input type=hidden name=branch value=no>\
<select name=kind><option value=wait>Tunggu</option><option value=email>Kirim Email</option><option value=goal>Goal</option><option value=condition>Condition</option></select>\
<button class=btn-sm type=submit>+ Tidak</button></form></div>",
                csrf = esc(csrf), aid = automation_id, sid = sid)
        } else {
            String::new()
        };
        rows.push_str(&format!("<div class=flow-node><div class=flow-ico {kind}>{ico}</div><div class=flow-body>\
<form method=post action='/admin/automation/step/edit'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=sid value='{sid}'>\
<div class=flow-title>{no}. {label}<small class=flow-step>Langkah {no}</small></div>\
<div class=flow-detail>{detail}</div>{branch}\
<div class=flow-fields>{fields}<div class=actions><button class=btn type=submit name=act value=save>Simpan langkah</button> {up}{down}\
<button class=btn-outline-danger type=submit name=act value=del>Hapus</button></div></div></form></div></div>",
            no = i + 1, sid = sid, csrf = esc(csrf), kind = kind, ico = ico, label = label, detail = detail, branch = branch, fields = fields, up = up, down = down));
    }
    let kinds = [
        ("wait", "Tunggu"),
        ("email", "Kirim Email"),
        ("goal", "Goal / Benchmark"),
        ("condition", "Condition (Ya/Tidak)"),
    ];
    let kind_opts = kinds
        .iter()
        .map(|(v, l)| format!("<option value='{v}'>{l}</option>", v = v, l = l))
        .collect::<String>();
    let empty = if steps.is_empty() {
        "<div class=empty>Belum ada langkah. Tambah langkah di bawah.</div>"
    } else {
        ""
    };
    format!("<div class=sec-h><h3>Alur Automation</h3><span class=muted>Trigger → langkah berurutan → cabang Ya/Tidak</span></div>\
<div class=flow-trigger><div class=flow-ico>⚡</div><div><b>Mulai saat kontak memenuhi pemicu</b><div class=flow-detail>Trigger: Tag diterapkan / saat kontak masuk ke automation</div></div></div>\
<div class=flow>{empty}{rows}</div>\
<div class=flow-add><form method=post action='/admin/automation/step/add'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=automation_id value='{aid}'>\
<div class=formrow><label>Tambah langkah</label><select name=kind>{kind}</select></div>\
<div class=actions><button class=btn type=submit>+ Tambah langkah</button></div></form></div>",
        empty = empty, rows = rows, csrf = esc(csrf), aid = automation_id, kind = kind_opts)
}

/// Kontrol eksekusi: daftarkan kontak, jalankan tick, lihat log.
pub fn automation_run_section(
    aid: i64,
    enrollments: &[serde_json::Value],
    runs: &[serde_json::Value],
    csrf: &str,
) -> String {
    let esc = crate::render::esc;
    fn jval<'a>(v: &'a serde_json::Value, k: &str) -> &'a str {
        v[k].as_str().unwrap_or("")
    }
    let en_rows: String = if enrollments.is_empty() {
        "<div class=empty>Belum ada kontak terdaftar.</div>".into()
    } else {
        enrollments
            .iter()
            .map(|e| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(jval(e, "email")),
                    esc(jval(e, "status")),
                    e["step_idx"].as_i64().unwrap_or(0),
                    esc(jval(e, "next_run_at"))
                )
            })
            .collect()
    };
    let run_rows: String = if runs.is_empty() {
        "<div class=empty>Belum ada eksekusi.</div>".into()
    } else {
        runs.iter()
            .map(|r| {
                format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(jval(r, "created_at")),
                    esc(jval(r, "email")),
                    esc(jval(r, "kind")),
                    esc(jval(r, "result")),
                    esc(jval(r, "detail"))
                )
            })
            .collect()
    };
    format!("<div class=sec-h><h3>Eksekusi Automation</h3><span class=muted>Daftar kontak → Jalankan tick → Lihat log</span></div>\
<div class=formcard><form method=post action='/admin/automation/enroll'>\
<input type=hidden name=csrf value='{csrf}'><input type=hidden name=automation_id value='{aid}'>\
<div class=formrow><label>Daftarkan kontak (satu email per baris)</label><textarea name=emails rows=4 placeholder='nama@email.com'></textarea></div>\
<div class=actions><button class=btn type=submit>+ Daftarkan</button></div></form>\
<form method=post action='/admin/automation/run'><input type=hidden name=csrf value='{csrf}'><input type=hidden name=automation_id value='{aid}'>\
<div class=actions><button class=btn-outline type=submit>▶ Jalankan tick</button></div></form></div>\
<div class=card><h4>Kontak terdaftar ({n_en})</h4><table class=tbl><tr><th>Email</th><th>Status</th><th>Langkah</th><th>Jalan berikutnya</th></tr>{en_rows}</table></div>\
<div class=card><h4>Log eksekusi ({n_run})</h4><table class=tbl><tr><th>Waktu</th><th>Email</th><th>Langkah</th><th>Hasil</th><th>Detail</th></tr>{run_rows}</table></div>",
        aid=aid, csrf=esc(csrf), en_rows=en_rows, run_rows=run_rows, n_en=enrollments.len(), n_run=runs.len())
}

/// Halaman konfigurasi SMTP (diisi sekali saat deploy, disimpan di DB).
pub fn smtp_page(
    cfg: Option<&serde_json::Value>,
    ready: bool,
    msg: Option<&str>,
    email: &str,
    csrf: &str,
) -> String {
    let g = |k: &str| cfg.and_then(|v| v[k].as_str()).unwrap_or("");
    let port = cfg.and_then(|v| v["port"].as_i64()).unwrap_or(587);
    let secure = cfg.and_then(|v| v["secure"].as_i64()).unwrap_or(0) == 1;
    let mode = cfg
        .and_then(|v| v["mode"].as_str())
        .unwrap_or("smtp")
        .to_string();
    let status = if ready {
        "<div class='alert ok'>SMTP aktif. Kirim email lewat halaman Campaign → Kirim Uji.</div>"
    } else {
        "<div class='alert warn'>SMTP belum terkonfigurasi. Isi detail di bawah lalu Simpan.</div>"
    };
    let body = format!("<div class=subnav-h>{sub}</div>{status}{note}\
<div class=formcard><form method=post action='/admin/smtp/save'>\
<input type=hidden name=csrf value='{csrf}'>\
<div class=formrow><label>Metode</label><select name=mode><option value='smtp'{ms}>SMTP (username + password)</option><option value='api'{ma}>REST API SMTP2GO (API key)</option></select></div>\
<div class=formrow><label>Host / API URL</label><input name=host value='{host}' placeholder='smtp2go.com atau api.smtp2go.com'></div>\
<div class=formrow><label>Port</label><input name=port type=number value='{port}'></div>\
<div class=formrow><label>Username</label><input name=user value='{user}'></div>\
<div class=formrow><label>Password / API key</label><input name=pass type=password value=''><div class=hint>Kosongkan untuk mempertahankan nilai yang tersimpan.</div></div>\
<div class=formrow><label>From (email terverifikasi)</label><input name=from value='{from}'></div>\
<div class=formrow><label>Keamanan</label><select name=secure><option value='0'{s0}>STARTTLS (2525)</option><option value='1'{s1}>TLS langsung (465)</option></select></div>\
<div class=actions><button class=btn type=submit>Simpan Konfigurasi</button> <a class=ghost href='/admin/campaign'>Batal</a></div>\
</form></div>",
        sub = crate::design::admin_subnav("smtp"), status = status, note = note(msg), csrf = esc(csrf),
        host = esc(g("host")), port = port, user = esc(g("user")), from = esc(g("from")),
        s0 = if secure { "" } else { " selected" }, s1 = if secure { " selected" } else { "" },
        ms = if mode == "api" { "" } else { " selected" }, ma = if mode == "api" { " selected" } else { "" });
    shell_admin("Admin — SMTP", &body, email)
}
