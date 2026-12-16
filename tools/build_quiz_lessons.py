#!/usr/bin/env python3
"""Bangun lesson Quiz dari dump WP -> /tmp/quiz_lessons.json
Read-only thd DB; tulis file staging saja.
"""
import json, re, sys, html
import phpserialize

BASE='/home/ubuntu/dconsulting/academy-rust'
src=open(f'{BASE}/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns={}; exec(src, ns); ins=ns['parse_inserts']

def s(v): return (v or '').strip()
def clean(t):
    t=re.sub(r'<[^>]+>',' ', t or '')
    t=html.unescape(t).replace('\\t',' ').replace('\xa0',' ')
    return re.sub(r'\s+',' ',t).strip()

def objhook(name, fields): return dict(fields)

rust_raw=json.load(open('/tmp/rust_lesson_ids.json'))
wp_courses={str(c['id']):c['slug'] for c in json.load(open('/tmp/wpout/courses.json'))}

# 1. quiz meta: pass%, course id, lesson id, quiz_pro id
qmeta={}
for v in ins('wpu0_postmeta'):
    if len(v)<4 or s(v[2])!='_sfwd-quiz': continue
    try: d=phpserialize.loads(v[3].encode('utf-8'),object_hook=objhook)
    except Exception: continue
    def g(key):
        for k,val in d.items():
            if isinstance(k,bytes): k=k.decode('utf-8','ignore')
            if k==key: return val
        return None
    def gi(key):
        x=g(key)
        if isinstance(x,bytes): x=x.decode('utf-8','ignore')
        try: return int(x)
        except Exception: return None
    pid=s(v[1])
    qmeta[pid]={'course_id':gi('sfwd-quiz_course'),'lesson_id':gi('sfwd-quiz_lesson'),
                'pass':gi('sfwd-quiz_passingpercentage') or 80,'pro':gi('sfwd-quiz_quiz_pro')}
print('quiz meta',len(qmeta),file=sys.stderr)

# 2. pro id -> post id fallback
for v in ins('wpu0_postmeta'):
    if len(v)<4: continue
    k=s(v[2]); m=re.match(r'quiz_pro_id(?:_\d+)?$',k)
    if m and s(v[1]) in qmeta and qmeta[s(v[1])]['pro'] is None:
        try: qmeta[s(v[1])]['pro']=int(s(v[3]))
        except Exception: pass

# 3. questions per quiz_pro id
questions={}
for v in ins('wpu0_learndash_pro_quiz_question'):
    if len(v)<16: continue
    qid=s(v[1])
    if qid in ('0',''): continue
    prompt=clean(v[6] if len(v)>6 and v[6] else v[4])
    if not prompt: continue
    try: d=phpserialize.loads(v[15].encode('utf-8'),object_hook=objhook)
    except Exception: continue
    opts=[]; correct=0
    for k,o in sorted(d.items(), key=lambda kv: str(kv[0])):
        if isinstance(o,(bytes,str)):
            try: o=phpserialize.loads(o if isinstance(o,bytes) else o.encode('utf-8'),object_hook=objhook)
            except Exception: continue
        if not isinstance(o,dict): continue
        def gv(key):
            for a,b in o.items():
                aa=a.decode('utf-8','ignore') if isinstance(a,bytes) else str(a)
                if aa.rsplit('_',1)[-1]==key: return b
            return None
        ans=gv('answer'); corr=gv('correct')
        txt=clean(ans.decode('utf-8','ignore') if isinstance(ans,bytes) else str(ans or ''))
        if not txt: continue
        if corr in (True,b'1',1,'1'): correct=len(opts)
        opts.append(txt)
    if len(opts)>=2:
        questions.setdefault(qid,[]).append({'id':f'q{v[0]}','prompt':prompt,'correct':correct,'options':opts})
print('quiz pro with questions',len(questions),file=sys.stderr)

# 4. judul quiz dari posts
titles={}
for v in ins('wpu0_posts'):
    if len(v)>20 and s(v[20])=='sfwd-quiz':
        titles[s(v[0])]=clean(v[5])
print('quiz titles',len(titles),file=sys.stderr)

# 5. bangun lesson per course slug
out={}; stats={'quiz_total':0,'quiz_linked':0,'quiz_with_questions':0,'questions':0,'skip_no_course':0,'skip_no_questions':0}
for qid,m in qmeta.items():
    slug=wp_courses.get(str(m['course_id']))
    if not slug or slug not in rust_raw:
        stats['skip_no_course']+=1; continue
    qs=questions.get(str(m['pro']),[])
    if not qs:
        stats['skip_no_questions']+=1; continue
    stats['quiz_linked']+=1; stats['quiz_with_questions']+=1; stats['questions']+=len(qs)
    out.setdefault(slug,[]).append({
        'id':f'l{qid}','title':titles.get(qid,f'Kuis {qid}'),'kind':'Quiz','order':9999,
        'quiz':{'pass_score':max(1,min(100,m['pass'])),'questions':qs},
        'source_quiz_id':qid,
    })
# order: setelah lesson terakhir
for slug,qq in out.items():
    for i,q in enumerate(sorted(qq,key=lambda x:int(x['id'][1:]))):
        q['order']=1000+i
json.dump(out,open('/tmp/quiz_lessons.json','w'),indent=2,ensure_ascii=False)
json.dump(stats,open('/tmp/quiz_lessons_stats.json','w'),indent=2)
print(json.dumps(stats,indent=2))
