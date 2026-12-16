#!/usr/bin/env python3
"""Read-only: petakan quiz -> lesson Rust induk via sfwd-topic_lesson / sfwd-quiz_lesson."""
import json, collections
import phpserialize
src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns = {}; exec(src, ns); parse_inserts = ns['parse_inserts']

# topic post id -> lesson post id
topic_lesson = {}
for v in parse_inserts('wpu0_postmeta'):
    if len(v) < 4: continue
    key = v[2].strip()
    if key not in ('_sfwd-topic', '_sfwd-quiz'): continue
    try: d = phpserialize.loads(v[3].encode('utf-8'), decode_strings=True)
    except Exception: continue
    if not isinstance(d, dict): continue
    def gi(k):
        x = d.get(k) or d.get(k.encode() if isinstance(k,str) else k)
        if isinstance(x, bytes): x = x.decode('utf-8','ignore')
        try: return int(x)
        except Exception: return 0
    lesson = gi('sfwd-topic_lesson') or gi('sfwd-quiz_lesson')
    if lesson:
        topic_lesson[v[1].strip()] = str(lesson)

rust = json.load(open('/tmp/rust_lesson_ids.json'))
all_lessons = set(x for ls in rust.values() for x in ls)
quiz_staging = json.load(open('/tmp/quiz_lessons.json'))
imported = {q['id'][1:]: slug for slug, qs in quiz_staging.items() for q in qs}

# quiz post id -> topic post id (dari audit_quiz_attachment: sfwd-quiz_lesson)
quiz_lesson_map = json.load(open('/tmp/quiz_lesson_map.json'))

stat = collections.Counter()
by_lesson = collections.defaultdict(list)
for qid, slug in imported.items():
    topic = str(quiz_lesson_map.get(qid, {}).get('lesson') or 0)
    lesson = topic_lesson.get(topic) or topic_lesson.get(qid)
    if not lesson:
        stat['no_lesson'] += 1; continue
    rust_id = 'l' + lesson
    if rust_id not in all_lessons:
        stat['lesson_not_in_rust'] += 1; continue
    if rust_id not in rust.get(slug, []):
        stat['lesson_other_course'] += 1; continue
    by_lesson[(slug, rust_id)].append(qid)
    stat['mapped'] += 1

multi = {k: v for k, v in by_lesson.items() if len(v) > 1}
print(json.dumps({'stat': dict(stat), 'lessons_with_quiz': len(by_lesson),
                  'multi_quiz_lessons': len(multi),
                  'samples_multi': {f'{k[0]}/{k[1]}': v[:5] for k,v in list(multi.items())[:5]},
                  'samples_single': [f'{k[0]}/{k[1]}' for k in list(by_lesson)[:8]]}, indent=2))
json.dump({f'{k[0]}|{k[1]}': v for k,v in by_lesson.items()},
          open('/tmp/quiz_to_lesson.json','w'))
