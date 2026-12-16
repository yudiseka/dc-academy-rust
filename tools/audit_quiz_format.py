#!/usr/bin/env python3
"""Read-only: audit format soal/skor quiz WP untuk konversi ke Rust."""
import json, re, sys
src = open('/home/ubuntu/dconsulting/academy-rust/tools/audit_wp_progress.py').read().split('print("Memuat')[0]
ns={}; exec(src, ns); ins=ns['parse_inserts']

from collections import Counter
# 1. quiz posts
quizzes={}
for v in ins('wpu0_posts'):
    if len(v)>20 and v[20].strip()=='sfwd-quiz':
        quizzes[v[0].strip()]={'slug':v[11].strip(),'title':v[5].strip(),'parent':v[17].strip()}
print('QUIZ_POSTS=',len(quizzes),'sample=',list(quizzes.items())[:2] if len(quizzes)<3 else list(quizzes.items())[:2])

# 2. _sfwd-quiz meta sample + passingPercentage distribution
quiz_meta={}; pass_vals=Counter(); course_of_quiz={}; lesson_of_quiz={}
for v in ins('wpu0_postmeta'):
    if len(v)<4: continue
    pid,k,val=v[1].strip(),v[2].strip(),v[3]
    if k=='_sfwd-quiz' and pid in quizzes:
        quiz_meta[pid]=val
        m=re.search(r'passingPercentage";s:\d+:"([\d.]+)"',val)
        if m: pass_vals[m.group(1)]+=1
        m=re.search(r'sfwd-quiz_course";i:(\d+)',val)
        if m: course_of_quiz[pid]=m.group(1)
        m=re.search(r'sfwd-quiz_lesson";i:(\d+)',val)
        if m: lesson_of_quiz[pid]=m.group(1)
print('QUIZ_META=',len(quiz_meta),'PASS_VALS=',pass_vals.most_common(8))
print('COURSE_LINK=',len(course_of_quiz),'LESSON_LINK=',len(lesson_of_quiz))
sample_pid=next(iter(quiz_meta),None)
if sample_pid:
    v=quiz_meta[sample_pid]
    print('META_SAMPLE:', v[:700].replace('\n',' '))

# 3. quiz_pro_id dari postmeta
qpro={}
for v in ins('wpu0_postmeta'):
    if len(v)<4: continue
    k=v[2].strip()
    m=re.match(r'quiz_pro_id(?:_\d+)?$',k)
    if m: qpro[v[1].strip()]=v[3].strip()
print('QUIZ_PRO_MAP=',len(qpro),'sample=',list(qpro.items())[:3])

# 4. question rows sample
n=0
for v in ins('wpu0_learndash_pro_quiz_question'):
    if n>=2: break
    print('QUESTION:', 'id=',v[0],'quiz_id=',v[1],'points=',v[6] if len(v)>6 else '?')
    print('  title=',v[4][:120] if len(v)>4 else '')
    print('  question=',v[7][:200] if len(v)>7 else '')
    ad=v[15] if len(v)>15 else ''
    print('  answer_data=',ad[:600])
    n+=1

# 5. statistic_ref + statistic sample
n=0
for v in ins('wpu0_learndash_pro_quiz_statistic_ref'):
    if n>=2: break
    print('STAT_REF:', v[:8])
    n+=1
n=0
for v in ins('wpu0_learndash_pro_quiz_statistic'):
    if n>=3: break
    print('STAT:', v[:7], 'answer=', (v[7] or '')[:200] if len(v)>7 else '')
    n+=1

# simpan ringkasan
json.dump({'quiz_posts':quizzes,'pass_vals':dict(pass_vals),'course_of_quiz':course_of_quiz,
 'lesson_of_quiz':lesson_of_quiz,'quiz_pro':qpro}, open('/tmp/wp_quiz_audit.json','w'))
