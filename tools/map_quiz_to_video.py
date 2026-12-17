#!/usr/bin/env python3
"""Petakan quiz -> video (bukan lesson) via judul topic WP == judul video staging."""
import json, collections, re
import phpserialize
src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns = {}; exec(src, ns); ins = ns['parse_inserts']

def norm(s):
    s = re.sub(r'&#0*38;', '&', s or '')
    return re.sub(r'[^a-z0-9]+', '', str(s).lower())

# topic post -> judul & lesson induk
topic_title = {}
for v in ins('wpu0_posts'):
    if len(v) > 20 and v[20].strip() == 'sfwd-topic':
        topic_title[v[0].strip()] = v[5].strip()

# quiz -> topic id
quiz_topic = {}
for v in ins('wpu0_postmeta'):
    if len(v) < 4 or v[2].strip() != '_sfwd-quiz': continue
    try: d = phpserialize.loads(v[3].encode(), decode_strings=True)
    except Exception: continue
    if not isinstance(d, dict): continue
    x = d.get(b'sfwd-quiz_lesson') or d.get('sfwd-quiz_lesson')
    if isinstance(x, bytes): x = x.decode('utf-8','ignore')
    try: lid = int(x)
    except Exception: continue
    if lid: quiz_topic[v[1].strip()] = str(lid)

# staging video per lesson
st = json.load(open('/tmp/staging_v2_merged.json'))
videos = {}  # slug|lesson_id -> [(idx, title)]
for c in st['courses']:
    for l in c['lessons']:
        videos[f"{c['slug']}|{l['id']}"] = [(i, v['title']) for i,v in enumerate(l.get('videos',[]))]

quiz = json.load(open('/tmp/quiz_lessons.json'))
q2l = json.load(open('/tmp/quiz_to_lesson.json'))  # slug|lLAMA -> [quiz post ids]

stat = collections.Counter()
result = {}  # slug|lesson_id -> {video_idx: {pass_score, questions}}
seen_video = set()
for key, posts in q2l.items():
    slug, lid = key.split('|')
    vlist = videos.get(f'{slug}|{lid}', [])
    for pid in posts:
        # cari quiz obj
        q = next((q for q in quiz.get(slug,[]) if q['id'][1:] == str(pid)), None)
        if not q: continue
        tid = quiz_topic.get(pid)
        ttitle = topic_title.get(tid, '')
        # cocokkan judul topic ke video
        hit = None
        if ttitle:
            nt = norm(ttitle)
            for i, vt in vlist:
                if nt and (nt in norm(vt) or norm(vt) in nt):
                    hit = i; break
        if hit is None:
            stat['no_video_match'] += 1
            continue
        k = f'{slug}|{lid}'
        if (k, hit) in seen_video:
            # video sudah punya quiz, simpan yang terbaik? ambil yang pertama
            stat['duplicate_video'] += 1
            continue
        seen_video.add((k, hit))
        result.setdefault(k, {})[hit] = {'pass_score': q['quiz']['pass_score'],
                                          'questions': q['quiz']['questions'],
                                          'quiz_title': q['title'], 'topic_title': ttitle}
        stat['mapped'] += 1

print(json.dumps(dict(stat), indent=2))
print('lesson dengan quiz:', len(result))
samples = list(result.items())[:3]
for k,vmap in samples:
    print(' ', k, '->', {i:(v['quiz_title'],len(v['questions'])) for i,v in vmap.items()})
json.dump(result, open('/tmp/quiz_per_video_map.json','w'), ensure_ascii=False)
