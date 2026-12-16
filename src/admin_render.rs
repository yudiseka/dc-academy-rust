//! Halaman admin: kelola user & assignment course.
use crate::render::esc;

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
        format!("<tr><td>{email}</td><td>{role}</td><td>{active}</td><td>{courses}</td><td>\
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
<tr style='border-bottom:2px solid #eef0f2'><th>Email</th><th>Role</th><th>Aktif</th><th>Course</th><th>Aksi</th></tr></thead>\
<tbody>{rows}</tbody></table></div>\
<p><a href='/admin/courses'>Kelola Course & Assignment →</a> · <a href='/admin/durasi'>Durasi Tonton →</a></p>",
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

pub fn course_edit(slug: &str, title: &str, active: bool) -> String {
    let chk = if active { "checked" } else { "" };
    let inner = format!(
        "<p><label>Slug<br><input name=slug value='{slug}' required style='width:100%;box-sizing:border-box'></label></p>\
<p><label>Judul<br><input name=title value='{title}' required style='width:100%;box-sizing:border-box'></label></p>\
<p><label><input type=checkbox name=active value=1 {chk}> Aktif</label></p>",
        slug = esc(slug), title = esc(title), chk = chk);
    form("Edit Course", &inner, "/admin/courses")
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
