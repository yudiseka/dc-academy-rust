#!/usr/bin/env python3
"""Petakan quiz -> video (1 quiz per video) via urutan topic WP (menu_order)."""
import json, glob, re, collections
import phpserialize
RAW='/tmp/wpout'
YT=re.compile(r'(?:youtu\.be/|youtube\.com/(?:embed/|v/|watch\?v=))([\w-]{11})')
COURSE=re.compile(r'/courses/([^/]+)/'); LESSON=re.compile(r'/lessons/([^/]+)/')

def load(pat):
    out,seen=[],set()
    for f in sorted(glob.glob(RAW+'/'+pat)):
        try: rows=json.load(open(f,encoding='utf-8'))
        except Exception: continue
        for r in rows if isinstance(rows,list) else []:
            k=r.get('id')
            if k is not None and k in seen: continue
            if k is not None: seen.add(k)
            out.append(r)
    return out
lessons=load('lessons*.json'); topics=load('topics_full_*.json')

def slug_of(link,pat):
    m=pat.search(link or ''); return m.group(1) if m else None
def ordkey(x): return int(x.get('menu_order') or 0)
# course_slug|lesson_slug -> [(topic, [yid], topic_id)]
topics_by_lesson=collections.defaultdict(list)
for t in topics:
    ls=slug_of(t.get('link',''),LESSON); cs=slug_of(t.get('link',''),COURSE)
    if not ls or not cs: continue
    yids=list(dict.fromkeys(YT.findall((t.get('content',{}) or {}).get('rendered','') or '')))
    topics_by_lesson[(cs,ls)].append((t,yids))

# topic post id -> info
topic_by_id={str(t['id']):t for t in topics}

# quiz post id -> topic id
quiz_topic={}
src=open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns={}; exec(src,ns)
for v in ns['parse_inserts']('wpu0_postmeta'):
    if len(v)<4 or v[2].strip()!='_sfwd-quiz': continue
    try: d=phpserialize.loads(v[3].encode(),decode_strings=True)
    except Exception: continue
    if not isinstance(d,dict): continue
    x=d.get(b'sfwd-quiz_lesson') or d.get('sfwd-quiz_lesson')
    if isinstance(x,bytes): x=x.decode('utf-8','ignore')
    try: lid=int(x)
    except Exception: continue
    if lid: quiz_topic[v[1].strip()]=str(lid)

# staging: slug|lesson_id -> [video] (urutan sesuai extractor)
st=json.load(open('/tmp/staging_v2_merged.json'))
vidseq={}
for c in st['courses']:
    for l in c['lessons']:
        seq=[]
        ls=slug_of(l.get('source_url',''),LESSON) or re.sub(r'[^a-z0-9-]','',l['title'].lower())[:40]
        # cari lesson slug dari source_url atau topics_by_lesson berdasarkan wp_id
        for (cs,ls2),tl in topics_by_lesson.items():
            if cs!=c['slug']: continue
            lm=LESSON.search(next((x[0].get('link','') for x in tl),''))
            # cek wp id dari lessons
        # pakai wp_id: cari lesson WP object
        lw=next((x for x in lessons if str(x.get('id'))==str(l.get('wp_id'))),None)
        lslug=slug_of(lw.get('link',''),LESSON) if lw else None
        if lslug:
            tlist=sorted(topics_by_lesson.get((c['slug'],lslug),[]),key=lambda z:ordkey(z[0]))
            for t,yids in tlist:
                for y in yids: seq.append((t,y))
        vidseq[f"{c['slug']}|{l['id']}"]=seq

quiz=json.load(open('/tmp/quiz_lessons.json'))
q2l=json.load(open('/tmp/quiz_to_lesson.json'))
stat=collections.Counter(); result={}; seen=set()
for key,posts in q2l.items():
    slug,lid=key.split('|'); seq=vidseq.get(f'{slug}|{lid}',[])
    for pid in posts:
        q=next((q for q in quiz.get(slug,[]) if q['id'][1:]==str(pid)),None)
        if not q: continue
        tid=quiz_topic.get(pid)
        if not tid or tid not in topic_by_id:
            stat['no_topic']+=1; continue
        # cari index video dari topic ini
        hit=None
        for i,(t,y) in enumerate(seq):
            if str(t['id'])==tid: hit=i; break
        if hit is None:
            stat['topic_not_in_video']+=1; continue
        k=f'{slug}|{lid}'
        if (k,hit) in seen:
            stat['duplicate']+=1; continue
        seen.add((k,hit))
        result.setdefault(k,{})[str(hit)]={
            'pass_score':q['quiz']['pass_score'],'questions':q['quiz']['questions'],
            'quiz_title':q['title'], 'quiz_id':q['id']}
        stat['mapped']+=1
print(json.dumps(dict(stat),indent=2))
print('lesson dengan quiz per-video:',len(result))
for k,v in list(result.items())[:3]:
    print(' ',k,'->',{i:(x['quiz_title'],len(x['questions'])) for i,x in v.items()})
json.dump(result,open('/tmp/quiz_per_video_order_map.json','w'),ensure_ascii=False)
