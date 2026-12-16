#!/usr/bin/env python3
"""AUDIT READ-ONLY: baca progres LearnDash dari dump SQL WP.
Tidak menulis ke DB Rust, tidak mengubah dump. Output: /tmp/wp_progress_audit.json
"""
import json, re, sys
from collections import defaultdict, Counter

DUMP = "/tmp/academy_wp_db.sql"
WP_COURSES = "/tmp/wpout/courses.json"
OUT = "/tmp/wp_progress_audit.json"

def load_wp_courses():
    data = json.load(open(WP_COURSES))
    return {str(c["id"]): c["slug"] for c in data}

def parse_inserts(table):
    """Yield tuple-tuple dari blok INSERT INTO `table` ... ; dengan parser quote-aware."""
    pat = re.compile(r"INSERT INTO `%s`\s*\([^)]*\)\s*VALUES\s*" % re.escape(table))
    with open(DUMP, encoding="utf-8", errors="replace") as f:
        buf = ""
        for line in f:
            if buf or "INSERT INTO" in line:
                buf += line
                if not line.rstrip().endswith(";"):
                    continue
                if pat.search(buf):
                    yield from parse_tuples(buf[pat.search(buf).end():])
                buf = ""
            elif pat.search(line):
                buf = line

def parse_tuples(s):
    i, n = 0, len(s)
    while i < n:
        # cari tuple
        while i < n and s[i] not in "(":
            i += 1
        if i >= n:
            break
        i += 1
        vals, cur, in_q, esc = [], [], False, False
        while i < n:
            ch = s[i]
            if in_q:
                if esc:
                    cur.append(ch); esc = False
                elif ch == "\\":
                    esc = True
                elif ch == "'":
                    in_q = False
                else:
                    cur.append(ch)
                i += 1
            elif ch == "'":
                in_q = True; i += 1
            elif ch == ",":
                vals.append("".join(cur).strip()); cur = []; i += 1
            elif ch == ")":
                vals.append("".join(cur).strip()); i += 1; break
            else:
                cur.append(ch); i += 1
        yield vals

print("Memuat course map...", file=sys.stderr)
course_slug = load_wp_courses()

print("Parsing wpu0_learndash_user_activity...", file=sys.stderr)
acts = []
for v in parse_inserts("wpu0_learndash_user_activity"):
    if len(v) < 9:
        continue
    acts.append({
        "activity_id": v[0], "user_id": v[1], "post_id": v[2],
        "course_id": v[3], "type": v[4], "status": v[5],
        "started": v[6], "completed": v[7], "updated": v[8],
    })
print("  activity rows:", len(acts), file=sys.stderr)

# Parsing post ID -> (type, slug, parent, title) dari wpu0_posts
print("Parsing wpu0_posts (ID->slug/type)...", file=sys.stderr)
posts = {}
for v in parse_inserts("wpu0_posts"):
    # kolom: 0 ID, 5 title, 7 status, 11 post_name, 17 post_parent, 19 menu_order, 20 post_type
    if len(v) < 21:
        continue
    posts[v[0]] = {"type": v[20], "slug": v[11], "parent": v[17], "title": v[5], "status": v[7]}
print("  posts:", len(posts), file=sys.stderr)

# agregasi per user
by_user = defaultdict(lambda: {"courses": defaultdict(lambda: {"completed_steps": set(), "started":0,"completed_course":False, "quizzes":[]}), "types":Counter()})
type_counts = Counter()
none_user = 0
for a in acts:
    type_counts[a["type"]] += 1
    uid = a["user_id"]
    if not uid or uid == "0":
        none_user += 1
    p = posts.get(a["post_id"], {})
    cid = a["course_id"]
    slug = course_slug.get(cid)
    c = by_user[uid]["courses"][cid]
    if slug:
        c["slug"] = slug
    if p.get("type") in ("sfwd-lessons", "sfwd-topic", "sfwd-quiz"):
        if a["type"] in ("lesson", "topic") and str(a["status"]) == "1":
            c["completed_steps"].add(a["post_id"])
        if a["type"] == "quiz":
            c["quizzes"].append(a["post_id"])
    if a["type"] == "course" and str(a["status"]) == "1":
        c["completed_course"] = True
    by_user[uid]["types"][a["type"]] += 1

# parsing usermeta: course progress meta keys
print("Parsing wpu0_usermeta (progress keys)...", file=sys.stderr)
meta_keys = Counter()
meta_samples = {}
for v in parse_inserts("wpu0_usermeta"):
    if len(v) < 4:
        continue
    k = v[2].strip()
    if any(x in k.lower() for x in ("course", "progress", "completed", "quiz", "lesson")):
        meta_keys[k] += 1
        if k not in meta_samples:
            meta_samples[k] = {"user_id": v[1], "value": v[3][:120]}

# hasil
res = {
    "activity_rows": len(acts),
    "posts_parsed": len(posts),
    "type_counts": dict(type_counts),
    "users_with_activity": len(by_user),
    "activities_user_zero": none_user,
    "course_id_slug_map_size": len(course_slug),
    "courses_with_activity": sum(1 for cid in set(a["course_id"] for a in acts) if cid in course_slug),
    "courses_unmapped_ids": sorted(set(a["course_id"] for a in acts) - set(course_slug))[:30],
    "meta_progress_keys": dict(meta_keys.most_common(25)),
    "meta_samples": meta_samples,
    # ringkasan per-user (bukan isi penuh, agar ringan)
    "user_sample": [],
}
# contoh 5 user dengan aktivitas terbanyak
for uid, d in sorted(by_user.items(), key=lambda kv: -sum(len(c["completed_steps"]) for c in kv[1]["courses"].values()))[:5]:
    res["user_sample"].append({
        "user_id": uid,
        "courses": [
            {"cid": cid, "slug": c.get("slug"), "completed_steps": len(c["completed_steps"]),
             "completed_course": c["completed_course"], "quizzes": len(c["quizzes"])}
            for cid, c in list(d["courses"].items())[:4]
        ],
    })
json.dump(res, open(OUT, "w"), indent=2, default=str)
print("SELESAI ->", OUT, file=sys.stderr)
print(json.dumps({
    "activity_rows": res["activity_rows"],
    "users_with_activity": res["users_with_activity"],
    "type_counts": res["type_counts"],
    "courses_with_activity_mapped": res["courses_with_activity"],
    "meta_progress_keys_top5": dict(list(res["meta_progress_keys"].items())[:5]),
}, indent=2))
