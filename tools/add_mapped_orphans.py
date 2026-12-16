#!/usr/bin/env python3
"""Tambahkan video topik orphan yang bisa dipetakan via postmeta course_id/lesson_id."""
import json, glob, re, collections

YT = re.compile(r'(?:youtube\.com/embed/|youtu\.be/|youtube\.com/watch\?v=)([\w-]{6,})')
meta = json.load(open('/tmp/wpdb_rel.json'))['meta']
courses = {str(c['id']): c['slug'] for f in glob.glob('/tmp/wpout/courses.json') for c in json.load(open(f))}
L = []
for f in glob.glob('/tmp/wpout/lessons_full_*.json'):
    L += json.load(open(f))
lesson_course = {}
for l in L:
    m = re.search(r'/courses/([^/]+)/lessons/', l.get('link', ''))
    if m:
        lesson_course[str(l['id'])] = m.group(1)
T = []
for f in glob.glob('/tmp/wpout/topics_full_*.json'):
    T += json.load(open(f))

staging = json.load(open('/tmp/staging_v2_merged.json'))
by_slug = {c['slug']: c for c in staging['courses']}
seen = {v['youtube_id'] for c in staging['courses'] for ls in c['lessons'] for v in ls['videos']}
added = collections.Counter()

for t in T:
    if '/courses/' in t.get('link', ''):
        continue
    raw = (t.get('content', {}) or {}).get('rendered', '') or ''
    vids = list(dict.fromkeys(YT.findall(raw)))
    if not vids:
        continue
    m = {k.strip(): v.strip() for k, v in meta.get(str(t['id']), {}).items()}
    slug = courses.get(m.get('course_id', '')) or lesson_course.get(m.get('lesson_id', ''))
    if not slug or slug not in by_slug:
        continue
    new = [v for v in vids if v not in seen]
    if not new:
        continue
    title = (t.get('title', {}) or {}).get('rendered', '').strip() or 'Video tambahan'
    last = by_slug[slug]['lessons'][-1]
    for v in new:
        seen.add(v)
        last['videos'].append({'title': title, 'youtube_id': v})
        last['topics'] = len(last['videos'])
        added[slug] += 1

json.dump(staging, open('/tmp/staging_v3.json', 'w'))
print('total video ditambahkan:', sum(added.values()))
print('course terkena:', len(added))
for k, v in added.most_common(10):
    print(' ', k, '+', v)
