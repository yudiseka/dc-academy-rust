#!/usr/bin/env python3
"""Bangun staging import user+progress+quiz_scores+enrollment dari dump WP.
Output /tmp/user_import.json. Read-only thd DB.
"""
import json, re, sys, collections
import phpserialize

src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns = {}; exec(src, ns)
parse_inserts = ns['parse_inserts']

# --- WP course id -> slug (course = post_type sfwd-courses; id = post id) ---
post_slug = {}
wpc = {}
for v in parse_inserts('wpu0_posts'):
    if len(v) > 20:
        pid, slug, typ = v[0].strip(), v[11].strip(), v[20].strip()
        post_slug[pid] = slug
        if typ == 'sfwd-courses': wpc[pid] = slug

# --- email per WP user ---
email = {}
for v in parse_inserts('wpu0_users'):
    if len(v) > 5:
        uid = v[0].strip()
        em = v[4].strip().lower()
        if uid and em and '@' in em: email[uid] = em

# --- lesson id Rust per course ---
rust_lessons = json.load(open('/tmp/rust_lesson_ids.json'))
rust_set = {lid for ls in rust_lessons.values() for lid in ls}

# --- quiz post id yang sekarang jadi lesson Quiz (dari staging) ---
quiz_by_course = json.load(open('/tmp/quiz_lessons.json'))
quiz_lesson_ids = set()
for qs in quiz_by_course.values():
    for q in qs: quiz_lesson_ids.add(q['id'])

# --- completed lesson per (uid, course slug) ---
completed = collections.defaultdict(lambda: collections.defaultdict(set))
for v in parse_inserts('wpu0_learndash_user_activity'):
    if len(v) < 9: continue
    uid, pid, cid, typ, status = v[1].strip(), v[2].strip(), v[3].strip(), v[4].strip(), v[5].strip()
    if not uid or uid == '0': continue
    slug = wpc.get(cid)
    if not slug: continue
    if typ in ('lesson', 'topic') and status == '1':
        lid = 'l' + pid
        if lid in rust_set: completed[uid][slug].add(lid)

# --- quiz scores (skor tertinggi per user per quiz id) ---
quiz_scores = collections.defaultdict(dict)  # uid -> {lesson_id: score}
for v in parse_inserts('wpu0_usermeta'):
    if len(v) < 4 or v[2].strip() != '_sfwd-quizzes': continue
    uid = v[1].strip()
    if uid not in email: continue
    try: d = phpserialize.loads(v[3].encode('utf-8'), decode_strings=True)
    except Exception: continue
    if not isinstance(d, dict): continue
    for x in d.values():
        if not isinstance(x, dict): continue
        qid = x.get(b'quiz') or x.get('quiz')
        pct = x.get(b'percentage') or x.get('percentage')
        if not qid or pct is None: continue
        lid = 'l' + str(qid).strip()
        if lid not in quiz_lesson_ids: continue
        try: sc = int(float(pct))
        except Exception: continue
        sc = max(0, min(100, sc))
        k = lid
        if k not in quiz_scores[uid] or sc > quiz_scores[uid][k]:
            quiz_scores[uid][k] = sc

out = []
for uid, em in sorted(email.items(), key=lambda kv: kv[1]):
    prog = {}
    comp = sorted(set().union(*completed[uid].values()) if completed[uid] else set())
    if comp or quiz_scores.get(uid):
        prog = {'completed': comp, 'quiz_scores': quiz_scores.get(uid, {})}
    # enroll dari completed + dari quiz lesson yang dilewati user
    lesson_to_course = {}
    for cslug, qs in quiz_by_course.items():
        for q in qs: lesson_to_course[q['id']] = cslug
    enroll_set = {s for s in completed[uid] if completed[uid][s]}
    for lid in (quiz_scores.get(uid, {}) or {}):
        cslug = lesson_to_course.get(lid)
        if cslug and cslug in rust_lessons: enroll_set.add(cslug)
    enroll = sorted(enroll_set)
    out.append({'wp_uid': uid, 'email': em, 'progress': prog, 'enroll': enroll})

json.dump(out, open('/tmp/user_import.json', 'w'), ensure_ascii=False)
nprog = sum(1 for u in out if u['progress'])
nquiz = sum(1 for u in out if u['progress'].get('quiz_scores'))
print(f'USERS={len(out)} WITH_PROGRESS={nprog} WITH_QUIZ_SCORE={nquiz}')
print(f'QUIZ_LESSONS={len(quiz_lesson_ids)} COURSES={len(wpc)}')
