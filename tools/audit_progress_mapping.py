#!/usr/bin/env python3
"""AUDIT LANJUTAN: cakupan progres WP yang bisa dipetakan ke lesson ID Rust.
Read-only. Output: /tmp/wp_progress_mapping.json
"""
import json, re
from collections import defaultdict, Counter

src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns = {}; exec(src, ns)
parse_inserts = ns['parse_inserts']

# lesson ID Rust dari courses.json: "l<postid>"
raw = json.load(open('/tmp/rust_lesson_ids.json'))
rust_slug_lessons = {slug: set(re.match(r'l(\d+)$', x).group(1) for x in ids if re.match(r'l(\d+)$', x)) for slug,ids in raw.items()}
rust = [1]*len(raw)

# wp course id -> slug
wpc = {str(c['id']): c['slug'] for c in json.load(open('/tmp/wpout/courses.json'))}

# post id -> type & slug
posts = {}
for v in parse_inserts('wpu0_posts'):
    if len(v) > 20:
        posts[v[0].strip()] = {'type': v[20].strip(), 'slug': v[11].strip(), 'parent': v[17].strip()}

# Aktivitas: kumpulkan completed step (status=1, type lesson/topic) per (user,course slug)
completed = defaultdict(lambda: defaultdict(set))
users = set()
quiz_done = defaultdict(lambda: defaultdict(set))
for v in parse_inserts('wpu0_learndash_user_activity'):
    if len(v) < 9: continue
    uid, pid, cid, typ, status = v[1].strip(), v[2].strip(), v[3].strip(), v[4].strip(), v[5].strip()
    if not uid or uid == '0': continue
    users.add(uid)
    slug = wpc.get(cid)
    if not slug: continue
    if typ in ('lesson', 'topic') and status == '1':
        completed[uid][slug].add(pid)
    if typ == 'quiz' and status == '1':
        quiz_done[uid][slug].add(pid)

# Hitung yang bisa dipetakan ke lesson id Rust
total_completed = 0
mapped_completed = 0
users_with_mapped = set()
courses_with_mapped = set()
detail = []
for uid, byslug in completed.items():
    for slug, pids in byslug.items():
        rids = rust_slug_lessons.get(slug, set())
        hit = pids & rids
        total_completed += len(pids)
        mapped_completed += len(hit)
        if hit:
            users_with_mapped.add(uid)
            courses_with_mapped.add(slug)
        detail.append((uid, slug, len(pids), len(hit)))

detail.sort(key=lambda x: -x[3])
res = {
    'wp_users_with_activity': len(users),
    'pair_user_course_with_completed': len(detail),
    'total_completed_steps': total_completed,
    'mapped_to_rust_lesson_ids': mapped_completed,
    'users_with_at_least_one_mapped': len(users_with_mapped),
    'courses_with_at_least_one_mapped': len(courses_with_mapped),
    'total_rust_courses': len(rust),
    'total_rust_lessons': sum(len(v) for v in rust_slug_lessons.values()),
    'quiz_completed_rows': sum(len(v) for d in quiz_done.values() for v in d.values()),
    'top_pairs': [{'user':u,'slug':s,'completed':c,'mapped':m} for u,s,c,m in detail[:12]],
}
json.dump(res, open('/tmp/wp_progress_mapping.json','w'), indent=2)
print(json.dumps(res, indent=2))
