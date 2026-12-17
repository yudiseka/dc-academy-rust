#!/usr/bin/env python3
"""Copy penuh Neon (Postgres) -> MySQL Community lokal. Hanya di local-mysql branch."""
import json, os, sys
import psycopg2, pymysql
from urllib.parse import urlparse

SRC = [l.split('=',1)[1].strip() for l in open('/home/ubuntu/dconsulting/academy-rust/.env') if l.startswith('DATABASE_URL=')][0]
DST_PW = [l.split('=',1)[1].strip() for l in open('/home/ubuntu/.hermes/profiles/bambang/secrets/mysql_local.env') if l.startswith('MYSQL_DEV=')][0]

TABLES = [
 'dc_sessions','dc_progress','dc_certificates','dc_allowed_email','dc_watch',
 'dc_users','dc_courses','dc_user_courses','dc_course_deleted','dc_leads',
 'dc_course_override','dc_login_attempt',
]

pg = psycopg2.connect(SRC, sslmode='require')
pc = pg.cursor()
my = pymysql.connect(host='127.0.0.1', user='dcdev', password=DST_PW,
                     database='dc_academy_dev', charset='utf8mb4')
mc = my.cursor()

# pastikan tabel kosong (hapus dulu untuk idempoten)
mc.execute('SET FOREIGN_KEY_CHECKS=0')
for t in TABLES:
    mc.execute(f'DELETE FROM `{t}`')
mc.execute('SET FOREIGN_KEY_CHECKS=1')
my.commit()

report = {}
for t in TABLES:
    pc.execute(f'SELECT * FROM {t}')
    cols = [d[0] for d in pc.description]
    rows = pc.fetchall()
    if not rows:
        report[t] = 0
        continue
    ph = ','.join(['%s'] * len(cols))
    cl = ','.join(f'`{c}`' for c in cols)
    # JSON & boolean ditangani driver: kirim string JSON, bool -> int
    conv = []
    for r in rows:
        rr = []
        for v in r:
            if isinstance(v, (dict, list)):
                rr.append(json.dumps(v, ensure_ascii=False))
            elif isinstance(v, bool):
                rr.append(1 if v else 0)
            else:
                rr.append(v)
        conv.append(tuple(rr))
    try:
        mc.executemany(f'INSERT INTO `{t}` ({cl}) VALUES ({ph})', conv)
        my.commit()
    except Exception as e:
        print('ERR', t, e); sys.exit(1)
    report[t] = len(rows)

mc.execute('SET FOREIGN_KEY_CHECKS=0')
for t in TABLES:
    mc.execute(f'SELECT COUNT(*) FROM `{t}`')
    report[t] = (report[t], mc.fetchone()[0])
mc.execute('SET FOREIGN_KEY_CHECKS=1')

print(json.dumps(report, indent=1))
pg.close(); my.close()
