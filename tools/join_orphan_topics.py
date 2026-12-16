import json, glob, re, collections
posts = json.load(open('/tmp/wp_posts_map.json'))
meta = json.load(open('/tmp/wpdb_rel.json'))['meta']
courses = {}
for f in glob.glob('/tmp/wpout/courses.json'):
    for c in json.load(open(f)):
        courses[str(c['id'])] = c['slug']
L = []
for f in glob.glob('/tmp/wpout/lessons_full_*.json'):
    L += json.load(open(f))
lesson_course = {}
for l in L:
    m = re.search(r'/courses/([^/]+)/lessons/', l.get('link', ''))
    if m:
        lesson_course[str(l['id'])] = m.group(1)
# peta lesson id -> course via post_parent lesson -> meta course_id lesson, atau REST
T = []
for f in glob.glob('/tmp/wpout/topics_full_*.json'):
    T += json.load(open(f))
orph = [t for t in T if '/courses/' not in t.get('link', '')]
cnt = collections.Counter()
mapped = 0
for t in orph:
    tid = str(t['id'])
    m = {k.strip(): v.strip() for k, v in meta.get(tid, {}).items()}
    slug = None
    if m.get('course_id') in courses:
        slug = courses[m['course_id']]
    elif m.get('lesson_id') in lesson_course:
        slug = lesson_course[m['lesson_id']]
    else:
        par = posts.get(tid, {}).get('parent')
        if par and par != '0':
            lm = {k.strip(): v.strip() for k, v in meta.get(par, {}).items()}
            if lm.get('course_id') in courses:
                slug = courses[lm['course_id']]
            elif par in lesson_course:
                slug = lesson_course[par]
    if slug:
        mapped += 1
        cnt[slug] += 1
print('orphan total:', len(orph), 'terpetakan:', mapped, 'masih kosong:', len(orph) - mapped)
print('top course tujuan:', cnt.most_common(12))
