#!/usr/bin/env python3
"""Bangun map embed quiz -> lesson induk, + remap skor lama -> lesson baru."""
import json, collections
quiz = json.load(open('/tmp/quiz_lessons.json'))          # slug -> [quiz lesson]
q2l  = json.load(open('/tmp/quiz_to_lesson.json'))        # 'slug|lLAMA' -> [quiz_post_id]
rust = json.load(open('/tmp/rust_lesson_ids.json'))       # slug -> [lesson id]

# quiz_post_id -> (slug, quiz_lesson_id, quiz obj)
by_post = {}
for slug, qs in quiz.items():
    for q in qs:
        qid = q['id'][1:]
        by_post[qid] = (slug, q['id'], q)
        by_post.setdefault('__by_lesson__', {})[q['id']] = q

# target lesson per quiz lesson id
target = {}
for key, posts in q2l.items():
    slug, old_lid = key.split('|')
    for pid in posts:
        # cari quiz lesson id dari quiz obj
        for q in quiz.get(slug, []):
            if q['id'][1:] == str(pid):
                target[q['id']] = old_lid
                break

# quiz free -> lesson terakhir di course
for slug, qs in quiz.items():
    last = rust.get(slug, [None])[-1]
    for q in qs:
        target.setdefault(q['id'], last)

# agregat soal per target lesson
embed = collections.defaultdict(lambda: {'pass_score': 80, 'questions': []})
remap = {}
for slug, qs in quiz.items():
    for q in qs:
        old = q['id']
        tgt = target.get(old)
        if not tgt: continue
        key = f'{slug}|{tgt}'
        embed[key]['questions'].extend(q['quiz']['questions'])
        remap[old] = {'slug': slug, 'target': tgt}

# dedup soal by id
for v in embed.values():
    seen = set(); uniq = []
    for qq in v['questions']:
        if qq['id'] in seen: continue
        seen.add(qq['id']); uniq.append(qq)
    v['questions'] = uniq

out = {'embed': dict(embed), 'remap': remap,
       'counts': {'quiz': sum(len(v) for v in quiz.values()),
                  'target_lessons': len(embed),
                  'free_quiz': sum(1 for q in quiz.values() for x in q if x['id'] not in target)}}
json.dump(out, open('/tmp/quiz_embed_map.json', 'w'), ensure_ascii=False)
print(json.dumps(out['counts'], indent=2))
print('sample target:', list(embed)[:3])
print('sample questions:', len(list(embed.values())[0]['questions']))
