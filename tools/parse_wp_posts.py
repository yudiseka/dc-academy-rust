#!/usr/bin/env python3
import json

F = '/tmp/academy_wp_db.sql'
OUT = '/tmp/wp_posts_map.json'


def parse_tuples(buf):
    out, i, n = [], 0, len(buf)
    while i < n:
        while i < n and buf[i] != '(':
            i += 1
        if i >= n:
            break
        i += 1
        fields, cur, inq = [], '', False
        while i < n:
            ch = buf[i]
            if ch == '\\' and inq and i + 1 < n:
                cur += buf[i:i + 2]; i += 2; continue
            if ch == "'":
                if inq and i + 1 < n and buf[i + 1] == "'":
                    cur += "'"; i += 2; continue
                inq = not inq; i += 1; continue
            if ch == ',' and not inq:
                fields.append(cur.strip()); cur = ''; i += 1; continue
            if ch == ')' and not inq:
                fields.append(cur.strip()); out.append(fields); i += 1; break
            cur += ch; i += 1
        if inq:
            return out, buf[i - len(cur) - 1:]
    return out, ''


def add(rows, posts):
    for r in rows:
        if len(r) >= 21:
            posts[r[0]] = {'parent': r[17], 'type': r[20], 'slug': r[11], 'status': r[7]}


posts, buf, in_posts = {}, '', False
with open(F, encoding='utf-8', errors='replace') as f:
    for line in f:
        if line.startswith('INSERT INTO `wpu0_posts`'):
            if in_posts:
                rows, buf = parse_tuples(buf); add(rows, posts)
            in_posts = True
            buf = line.split('VALUES', 1)[-1]
        elif in_posts and line.startswith(('INSERT INTO', 'CREATE TABLE', 'LOCK TABLES', 'UNLOCK TABLES', 'COMMIT')):
            rows, buf = parse_tuples(buf); add(rows, posts)
            in_posts = False
        elif in_posts:
            buf += line
if in_posts:
    rows, _ = parse_tuples(buf); add(rows, posts)

json.dump(posts, open(OUT, 'w'))
print('posts=', len(posts), 'topic=', sum(1 for p in posts.values() if p['type'] == 'sfwd-topic'),
      'lesson=', sum(1 for p in posts.values() if p['type'] == 'sfwd-lessons'), '612=', posts.get('612'))
