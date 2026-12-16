#!/usr/bin/env python3
"""Read-only: audit ke mana quiz WP seharusnya ditempel (lesson induk)."""
import json
import phpserialize

src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns = {}; exec(src, ns); parse_inserts = ns['parse_inserts']

# post id -> slug, type
post = {}
for v in parse_inserts('wpu0_posts'):
    if len(v) > 20: post[v[0].strip()] = (v[11].strip(), v[20].strip())

# lesson id Rust per course
rust = json.load(open('/tmp/rust_lesson_ids.json'))
all_lessons = set(lid for ls in rust.values() for lid in ls)

# quiz -> lesson_id / course_id dari _sfwd-quiz
quiz_lesson = {}
for v in parse_inserts('wpu0_postmeta'):
    if len(v) < 4 or v[2].strip() != '_sfwd-quiz': continue
    try: d = phpserialize.loads(v[3].encode('utf-8'), decode_strings=True)
    except Exception: continue
    if not isinstance(d, dict): continue
    def gi(k):
        x = d.get(k)
        if isinstance(x, bytes): x = x.decode('utf-8','ignore')
        try: return int(x)
        except Exception: return 0
    quiz_lesson[v[1].strip()] = {
        'lesson': gi(b'sfwd-quiz_lesson') or gi('sfwd-quiz_lesson'),
        'course': gi(b'sfwd-quiz_course') or gi('sfwd-quiz_course'),
    }

# quiz yang benar-benar jadi lesson Quiz di DB
quiz_staging = json.load(open('/tmp/quiz_lessons.json'))
imported = {q['id'][1:]: slug for slug, qs in quiz_staging.items() for q in qs}  # quiz_post_id -> slug

res = {'imported_quiz': len(imported), 'with_lesson': 0, 'lesson_in_rust': 0,
       'lesson_same_course': 0, 'lesson_zero': 0, 'samples': []}
for qid, slug in imported.items():
    info = quiz_lesson.get(qid, {})
    lid = info.get('lesson', 0)
    if not lid:
        res['lesson_zero'] += 1; continue
    res['with_lesson'] += 1
    rust_id = f'l{lid}'
    if rust_id in all_lessons:
        res['lesson_in_rust'] += 1
        if rust_id in rust.get(slug, []): res['lesson_same_course'] += 1
    if len(res['samples']) < 8:
        p = post.get(str(lid), ('?','?'))
        res['samples'].append({'quiz': qid, 'quiz_slug': post.get(qid,('?','?'))[0],
                               'lesson_post': lid, 'lesson_type': p[1],
                               'in_rust': rust_id in all_lessons, 'course_slug': slug})
print(json.dumps(res, indent=2))
json.dump(quiz_lesson, open('/tmp/quiz_lesson_map.json','w'))
