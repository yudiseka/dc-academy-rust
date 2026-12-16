#!/usr/bin/env python3
"""Stream-parse dump SQL WP -> relasi topik/lesson -> course.
Hanya baca file, tulis /tmp/wpdb_rel.json.
"""
import re, json

F = '/tmp/academy_wp_db.sql'
# INSERT baris bisa sangat panjang; baca per baris
meta = {}   # post_id -> {key: value}
posts = {}  # id -> {type, slug, status, parent, menu_order, title}

post_re = re.compile(
    r"\((\d+),\d+,'[^']*','[^']*','(?:[^'\\]|\\.)*'(?:,(?:'(?:[^'\\]|\\.)*'|NULL|\d+)){6},'([^']*)',..." )
# Parser lebih sederhana: split baris VALUES dengan regex tuple

def parse_tuples(line, ncols):
    """Parses SQL tuple list; handles escaped quotes."""
    out=[]; i=0; n=len(line)
    while i < n:
        if line[i] != '(': i+=1; continue
        i+=1; fields=[]; cur=''; inq=False; j=i
        while j < n:
            ch=line[j]
            if ch == '\\' and inq and j+1<n:
                cur += line[j:j+2]; j+=2; continue
            if ch == "'":
                if inq and j+1<n and line[j+1]=="'":
                    cur+="'"; j+=2; continue
                inq = not inq; j+=1; continue
            if ch == ',' and not inq:
                fields.append(cur); cur=''; j+=1; continue
            if ch == ')' and not inq:
                fields.append(cur); out.append(fields); j+=1; break
            cur+=ch; j+=1
        i=j
    return out

with open(F, encoding='utf-8', errors='replace') as f:
    mode=None
    for lineno,line in enumerate(f):
        if line.startswith('INSERT INTO `wpu0_posts`'):
            mode='posts'; continue
        if line.startswith('INSERT INTO `wpu0_postmeta`'):
            mode='meta'; continue
        if line.startswith('INSERT INTO') or line.startswith('CREATE TABLE') or line.startswith('DROP TABLE') or line.startswith('LOCK TABLES'):
            mode=None; continue
        if not line.strip().startswith('('): continue
        try:
            rows=parse_tuples(line, 0)
        except Exception:
            continue
        if mode=='posts':
            for r in rows:
                if len(r)<23: continue
                posts[int(r[0])]={'status':r[7].strip(),'slug':r[11].strip(),'parent':r[17].strip(),
                                   'order':r[19].strip(),'type':r[20].strip(),'title':r[5].strip()}
        elif mode=='meta':
            for r in rows:
                if len(r)<4: continue
                pid=int(r[1]); k=r[2]; v=r[3].replace("\\'","'").replace('\\\\','\\')
                meta.setdefault(pid,{})[k]=v
        if lineno % 200000 == 0:
            print('line',lineno,'posts',len(posts),'meta',len(meta),flush=True)

out={'posts':posts,'meta':meta}
json.dump(out,open('/tmp/wpdb_rel.json','w'))
print('SELESAI posts=',len(posts),'meta=',len(meta))
