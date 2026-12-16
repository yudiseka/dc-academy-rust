//! Halaman admin: kelola user & assignment course.
use crate::render::esc;

fn esc_textarea(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
use crate::course::Course;

fn form(title: &str, inner: &str, back: &str) -> String {
    format!(
        "<h1>{title}</h1><div class=card><form method=post>{inner}\
<p><button type=submit>Simpan</button> <a href='{back}'>Batal</a></p></form></div>",
        title = esc(title), inner = inner, back = esc(back)
    )
}

pub fn shell_admin(title: &str, body: &str, email: &str) -> String {
    crate::course_render::render_shell(title, body, Some(email), true)
}

pub fn users_page(users: &[serde_json::Value], msg: Option<&str>, email: &str) -> String {
    let rows: String = users.iter().map(|u| {
        let email = u["email"].as_str().unwrap_or("");
        let role = u["role"].as_str().unwrap_or("user");
        let active = u["active"].as_bool().unwrap_or(false);
        let courses = u["courses"].as_i64().unwrap_or(0);
        format!("<tr><td>{email}</td><td>{role}</td><td>{active}</td><td>{courses}</td><td><a href='/admin/access?email={email}'>kelola akses</a></td><td>\
<a href='/admin/user/edit?email={email}'>edit</a> · \
<form style='display:inline' method=post action='/admin/user/delete'><input type=hidden name=email value='{email}'>\
<button type=submit onclick=\"return confirm('Hapus user ini?')\">hapus</button></form></td></tr>",
            email = esc(email), role = esc(role), active = active, courses = courses)
    }).collect();
    let note = msg.map(|m| format!("<p class=muted>{}</p>", esc(m))).unwrap_or_default();
    shell_admin("Admin — User", &format!(
        "<div class=sec><div class=sec-h><h2>Kelola User</h2>\
<a class=btn href='/admin/user/new'>+ User baru</a></div>{note}\
<table style='width:100%;border-collapse:collapse;font-size:13px'><thead>\
<tr style='border-bottom:2px solid #eef0f2'><th>Email</th><th>Role</th><th>Aktif</th><th>Course</th><th>Akses</th><th>Aksi</th></tr></thead>\
<tbody>{rows}</tbody></table></div>\
<p><a class=btn href='/admin/access'>Kelola Akses Course →</a> · <a class=btn href='/admin/content'>Kelola Isi Course →</a> · <a href='/admin/courses'>Kelola Course →</a> · <a href='/admin/durasi'>Durasi Tonton →</a> · <a href='/admin/quiz-scores'>Skor Quiz →</a></p>",
        rows = rows, note = note), email)
}

pub fn user_edit(email: &str, role: &str, active: bool, is_new: bool) -> String {
    let sel_admin = if role == "admin" { "selected" } else { "" };
    let sel_user = if role != "admin" { "selected" } else { "" };
    let chk = if active { "checked" } else { "" };
    let email_field = if is_new {
        "<p><label>Email<br><input type=email name=email required style='width:100%;box-sizing:border-box'></label></p>".to_string()
    } else {
        format!("<input type=hidden name=email value='{}'><p><b>{}</b></p>", esc(email), esc(email))
    };
    let pass_label = if is_new { "Password" } else { "Password baru (kosongkan jika tidak diubah)" };
    let inner = format!(
        "{email_field}<p><label>{pass_label}<br><input type=password name=password style='width:100%;box-sizing:border-box'></label></p>\
<p><label>Role<br><select name=role style='width:100%'><option value=admin {sel_admin}>admin</option><option value=user {sel_user}>user</option></select></label></p>\
<p><label><input type=checkbox name=active value=1 {chk}> Aktif</label></p>",
        email_field = email_field, pass_label = pass_label, sel_admin = sel_admin, sel_user = sel_user, chk = chk);
    form(if is_new { "User Baru" } else { "Edit User" }, &inner, "/admin")
}

pub fn courses_page(courses: &[(String, String, String, bool)], assigns: &[(String, String)], msg: Option<&str>, email: &str) -> String {
    let rows: String = courses.iter().map(|(slug, title, _sku, active)| {
        let n = assigns.iter().filter(|(_, s)| s == slug).count();
        format!("<tr><td>{slug}</td><td>{title}</td><td>{active}</td><td>{n}</td><td>\
<a href='/admin/course/edit?slug={slug}'>edit</a> · \
<a href='/admin/assign?slug={slug}'>assignment</a> · \
<form style='display:inline' method=post action='/admin/course/delete'><input type=hidden name=slug value='{slug}'><button type=submit onclick=\"return confirm('Hapus course ini?')\">hapus</button></form></td></tr>",
            slug = esc(slug), title = esc(title), active = active, n = n)
    }).collect();
    let note = msg.map(|m| format!("<p class=muted>{}</p>", esc(m))).unwrap_or_default();
    shell_admin("Admin — Course", &format!(
        "<div class=sec><div class=sec-h><h2>Kelola Course</h2></div>{note}\
<table style='width:100%;border-collapse:collapse;font-size:13px'><thead>\
<tr style='border-bottom:2px solid #eef0f2'><th>Slug</th><th>Judul</th><th>Aktif</th><th>Di-assign</th><th>Aksi</th></tr></thead>\
<tbody>{rows}</tbody></table></div><p><a href='/admin'>← User</a></p>",
        rows = rows, note = note), email)
}

pub fn course_edit(slug: &str, title: &str, active: bool, email: &str) -> String {
    let chk = if active { "checked" } else { "" };
    let inner = format!(
        "<p><label>Slug<br><input name=slug value='{slug}' required style='width:100%;box-sizing:border-box'></label></p>\
<p><label>Judul<br><input name=title value='{title}' required style='width:100%;box-sizing:border-box'></label></p>\
<p><label><input type=checkbox name=active value=1 {chk}> Aktif</label></p>",
        slug = esc(slug), title = esc(title), chk = chk);
    let body = format!(
        "<h1>Edit Course</h1><div class=card><form method=post action='/admin/course/save'>{inner}\
<p><button type=submit>Simpan</button> <a href='/admin/courses'>Batal</a></p></form></div>",
        inner = inner);
    shell_admin("Admin — Edit Course", &body, email)
}

pub fn assign_page(slug: &str, users: &[serde_json::Value], assigned: &[String]) -> String {
    let boxes: String = users.iter().map(|u| {
        let email = u["email"].as_str().unwrap_or("");
        let ck = if assigned.iter().any(|e| e == email) { "checked" } else { "" };
        format!("<label style='display:block;padding:4px 0'><input type=checkbox name=email value='{email}' {ck}> {email}</label>",
            email = esc(email), ck = ck)
    }).collect();
    form(&format!("Assignment — {}", slug), &format!(
        "<input type=hidden name=slug value='{}'><p class=muted>Centang user yang boleh mengakses course ini.</p>{}",
        esc(slug), boxes), "/admin/courses")
}


/// Kelola akses course untuk SATU user (tambah/hapus akses).
pub fn access_page(email: &str, courses: &[Course], assigned: &[String], admin_email: &str) -> String {
    let rows: String = courses.iter().map(|c| {
        let on = assigned.iter().any(|x| x == &c.slug);
        let (act, cls, label) = if on {
            ("del", "btn-outline-danger", "Hapus akses")
        } else {
            ("add", "btn", "Tambah akses")
        };
        let badge = if on { "<span style='color:#1a7f37;font-weight:700'>● Aktif</span>" } else { "<span style='color:#9aa0a6'>○ Tidak ada akses</span>" };
        format!("<tr><td>{title}</td><td style='font-size:12px;color:#6c757d'>{slug}</td><td>{badge}</td><td>\
<form method=post action='/admin/access'>
<input type=hidden name=email value='{email}'>
<input type=hidden name=slug value='{slug}'>
<input type=hidden name=act value='{act}'>
<button class='{cls}' type=submit>{label}</button>
</form></td></tr>",
            title=esc(&c.title), slug=esc(&c.slug), badge=badge, email=esc(email), act=act, cls=cls, label=label)
    }).collect();
    let user_opts: String = courses.iter().map(|c| format!("<option value='{slug}'>{title}</option>", slug=esc(&c.slug), title=esc(&c.title))).collect();
    let body = format!(r##"<div class=sec><div class=sec-h><h2>Akses Course — {email}</h2><a href='/admin/users'>← User</a></div>
<table style='width:100%;border-collapse:collapse;font-size:13px'>
<thead><tr style='border-bottom:2px solid #eef0f2'><th>Course</th><th>Slug</th><th>Status</th><th>Aksi</th></tr></thead>
<tbody>{rows}</tbody></table></div>
<div class=sec><div class=sec-h><h2>Tambah akses cepat</h2></div>
<form method=post action='/admin/access'>
<input type=hidden name=email value='{email}'>
<input type=hidden name=act value='add'>
<p><label>Course<br><select name=slug style='width:100%;box-sizing:border-box;padding:8px'>{opts}</select></label></p>
<p><button class=btn type=submit>Tambah akses</button></p>
</form></div>"##, email=esc(email), rows=rows, opts=user_opts);
    shell_admin("Admin — Akses Course", &body, admin_email)
}


/// Daftar course untuk dikelola isinya (termasuk course buatan admin).
pub fn content_list_page(courses: &[Course], overridden: &[String], admin_email: &str, msg: Option<&str>) -> String {
    let note = msg.map(|m| format!("<p class=muted>{}</p>", esc(m))).unwrap_or_default();
    let rows: String = courses.iter().map(|c| {
        let src = if overridden.iter().any(|x| x == &c.slug) { "DB (admin)" } else { "courses.json" };
        format!("<tr><td>{title}</td><td style='font-size:12px;color:#6c757d'>{slug}</td><td>{v} video</td><td>{src}</td><td>\
<a class=btn href='/admin/content/edit?slug={slug}'>Edit isi</a> \
<form style='display:inline' method=post action='/admin/content/delete'><input type=hidden name=slug value='{slug}'>\
<button class=btn-outline-danger type=submit onclick=\"return confirm('Hapus course ini?')\">Hapus</button></form></td></tr>",
            title=esc(&c.title), slug=esc(&c.slug), v=c.lessons.iter().map(|l|l.videos.len()).sum::<usize>(), src=src)
    }).collect();
    let body = format!(r##"<div class=sec><div class=sec-h><h2>Kelola Isi Course</h2><a class=btn href='/admin/content/edit'> + Course baru</a></div>{note}
<p class=muted>Edit judul, materi, dan link video YouTube (ID video) per lesson. Perubahan disimpan di database dan langsung dipakai website.</p>
<table style='width:100%;border-collapse:collapse;font-size:13px'>
<thead><tr style='border-bottom:2px solid #eef0f2'><th>Course</th><th>Slug</th><th>Video</th><th>Sumber</th><th>Aksi</th></tr></thead>
<tbody>{rows}</tbody></table></div>"##, rows=rows, note=note);
    shell_admin("Admin — Isi Course", &body, admin_email)
}

/// Form edit isi course. lessons_json = array Lesson (JSON) di textarea.
pub fn content_edit_page(slug: &str, title: &str, sku: &str, lessons_json: &str, is_new: bool, admin_email: &str) -> String {
    // Rapikan JSON supaya mudah dibaca/diedit di textarea.
    let pretty = |raw: &str| -> String {
        match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(mut v) => {
                // Source lama memakai kind huruf kecil; normalisasi agar bisa di-save ulang.
                if let Some(arr) = v.as_array_mut() {
                    for item in arr.iter_mut() {
                        let fixed = item.get("kind").and_then(|x| x.as_str()).map(|k| {
                            match k.to_ascii_lowercase().as_str() {
                                "text" => "Text", "video" => "Video", "quiz" => "Quiz",
                                _ => k,
                            }.to_string()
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
    let val = pretty(if lessons_json.trim().is_empty() { example } else { lessons_json });
    let h = if is_new { "Course Baru" } else { "Edit Isi Course" };
    let body = format!(r##"<div class=sec><div class=sec-h><h2>{h}</h2><a href='/admin/content'>← Daftar course</a></div>
<form method=post action='/admin/content/save'>
<p><label>Slug (url)<br><input name=slug value='{slug}' required style='width:100%;box-sizing:border-box'></label></p>
<p><label>Judul course<br><input name=title value='{title}' required style='width:100%;box-sizing:border-box'></label></p>
<p><label>SKU (opsional)<br><input name=sku value='{sku}' style='width:100%;box-sizing:border-box'></label></p>
<p><label>Isi materi (JSON array)<br><textarea name=lessons_json rows=22 spellcheck=false style='width:100%;box-sizing:border-box;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;line-height:1.5;tab-size:2;white-space:pre'>{lessons}</textarea></label></p>
<p class=muted>Setiap lesson bisa punya banyak video; website menampilkan 1 video per halaman. Ganti <b>youtube_id</b> dengan ID video YouTube (mis. dQw4w9WgXcQ).</p>
<p><label><input type=checkbox name=active value=1 checked> Aktif</label></p>
<p><button class=btn type=submit>Simpan Course</button></p>
</form></div>"##, h=h, slug=esc(slug), title=esc(title), sku=esc(sku), lessons=esc_textarea(&val));
    shell_admin("Admin — Edit Isi", &body, admin_email)
}

/// Skor quiz semua user ( hasil import WP + kuis yang dikerjakan di Rust ).
/// Setiap entri: (email, slug course, lesson_id, skor, judul quiz, judul course).
pub fn quiz_scores_page(rows: &[(String,String,String,u8,String,String)], email: &str) -> String {
    let body_rows: String = rows.iter().map(|(em, slug, lid, score, qtitle, ctitle)| {
        format!("<tr><td>{em}</td><td>{ctitle}</td><td>{qtitle}</td><td style='text-align:right'>{score}%</td><td><a href='/courses/{slug}/lessons/{lid}'>lihat</a></td></tr>",
            em=esc(em), ctitle=esc(ctitle), qtitle=esc(qtitle), score=score,
            slug=esc(slug), lid=esc(lid))
    }).collect();
    let empty = if rows.is_empty() { "<p class=muted>Belum ada skor quiz.</p>" } else { "" };
    shell_admin("Admin — Skor Quiz", &format!(
        "<div class=sec><div class=sec-h><h2>Skor Quiz Semua User</h2><a href='/admin/users'>← User</a></div>\
<p class=muted>Total {} entri skor. Diurutkan berdasarkan email.</p>{empty}\
<table style='width:100%;border-collapse:collapse;font-size:13px'>\
<thead><tr style='border-bottom:2px solid #eef0f2'><th>Email</th><th>Course</th><th>Quiz</th><th style='text-align:right'>Skor</th><th>Aksi</th></tr></thead>\
<tbody>{body_rows}</tbody></table></div>\
<p><a class=btn href='/admin/access'>Kelola Akses →</a> · <a class=btn href='/admin/content'>Kelola Isi →</a> · <a class=btn href='/admin/durasi'>Durasi Tonton →</a></p>",
        rows.len(), empty=empty, body_rows=body_rows), email)
}
