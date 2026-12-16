#!/usr/bin/env python3
"""
Dry-run impor course ke dc_course_override — TIDAK MENULIS KE DB.
Dipakai untuk memvalidasi aturan sebelum impor sungguhan.

Mode:
  python3 tools/import_courses_dryrun.py                 # validasi courses.json lokal (2 course)
  python3 tools/import_courses_dryrun.py --wp            # fetch metadata 69 course dari WP (1 req, jeda)

Yang divalidasi:
  - slug unik & aman (^[a-z0-9-]+$)
  - lesson punya id, title, order > 0, kind valid (Text/Video/Quiz)
  - video punya youtube_id 11 karakter & title
  - urutan order tidak duplikat per course
  - slide kosong / lessons kosong dilaporkan, bukan error fatal
  - duplikat slug dengan data lokal ditandai 'upsert' (bukan tambah)
"""
import argparse
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SLUG_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
YT_RE = re.compile(r"^[A-Za-z0-9_-]{11}$")
KINDS = {"Text", "Video", "Quiz"}


def load_local():
    p = os.path.join(ROOT, "data", "courses.json")
    with open(p, encoding="utf-8") as f:
        return json.load(f).get("courses", [])


def fetch_wp_meta():
    """Hanya metadata course (1 request per halaman, jeda 1s). Tanpa isi materi."""
    import time
    import urllib.request
    import base64

    user = "admin2"
    pw = os.environ.get("WORDPRESS_ACADEMY_DCONSULTING_ID_PASSWORD", "").replace(" ", "")
    if not pw:
        print("WORDPRESS_ACADEMY_DCONSULTING_ID_PASSWORD tidak ada di env", file=sys.stderr)
        return None
    auth = base64.b64encode(f"{user}:{pw}".encode()).decode()
    out, page = [], 1
    while True:
        url = (
            "https://academy.dconsulting.id/wp-json/wp/v2/sfwd-courses"
            f"?per_page=100&page={page}&_fields=id,slug,title,status,link"
        )
        req = urllib.request.Request(
            url,
            headers={
                "User-Agent": "DCImportDryRun/1.0 (internal audit)",
                "Authorization": "Basic " + auth,
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=40) as r:
                rows = json.loads(r.read())
        except Exception as e:
            print(f"Gagal fetch halaman {page}: {e}", file=sys.stderr)
            break
        if not rows:
            break
        out.extend(rows)
        if len(rows) < 100:
            break
        page += 1
        time.sleep(1.0)  # jeda antar halaman — jangan burst
    return out


def validate(courses, known_slugs=None):
    known = set(known_slugs or [])
    report = {"total": len(courses), "ok": 0, "upsert": 0, "errors": [], "warnings": [], "bytes": 0}
    seen = set()
    for c in courses:
        slug = str(c.get("slug", ""))
        label = slug or "<tanpa slug>"
        errs, warns = [], []
        if not SLUG_RE.match(slug):
            errs.append(f"slug tidak aman: {slug!r}")
        if slug in seen:
            errs.append("slug duplikat di batch")
        seen.add(slug)
        if slug in known:
            report["upsert"] += 1
        title = str(c.get("title", "")).strip()
        if not title:
            warns.append("judul kosong")
        lessons = c.get("lessons")
        if not isinstance(lessons, list):
            errs.append("lessons bukan list")
            lessons = []
        if not lessons:
            warns.append("tidak ada lesson — course tetap diimpor sebagai shell")
        orders = set()
        for i, l in enumerate(lessons):
            lid = str(l.get("id", ""))
            if not lid:
                errs.append(f"lesson #{i+1} tanpa id")
            raw_kind = str(l.get("kind", ""))
            kind = raw_kind[:1].upper() + raw_kind[1:].lower()
            if kind not in KINDS:
                errs.append(f"lesson {lid} kind invalid: {raw_kind!r}")
            elif kind != raw_kind:
                warns.append(f"lesson {lid} kind dinormalkan: {raw_kind!r} -> {kind!r}")
            try:
                order = int(l.get("order", 0))
            except (TypeError, ValueError):
                order = 0
            if order < 1:
                errs.append(f"lesson {lid} order < 1")
            if order in orders:
                errs.append(f"lesson {lid} order duplikat ({order})")
            orders.add(order)
            if not str(l.get("title", "")).strip():
                warns.append(f"lesson {lid} judul kosong")
            for v in l.get("videos", []) or []:
                yid = str(v.get("youtube_id", ""))
                if not YT_RE.match(yid):
                    errs.append(f"video {lid}/{yid!r} youtube_id bukan 11 char")
                if not str(v.get("title", "")).strip():
                    warns.append(f"video {lid} judul kosong")
        report["bytes"] += len(json.dumps(c, ensure_ascii=False).encode())
        if errs:
            report["errors"].extend(f"{label}: {e}" for e in errs)
        else:
            report["ok"] += 1
        report["warnings"].extend(f"{label}: {w}" for w in warns)
    return report


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--wp", action="store_true", help="fetch metadata course dari WordPress")
    ap.add_argument("--out", default="", help="simpan metadata WP ke file JSON (bukan DB)")
    a = ap.parse_args()

    known = [c.get("slug") for c in load_local()]
    if a.wp:
        rows = fetch_wp_meta()
        if rows is None:
            return 2
        courses = [
            {"slug": r.get("slug", ""), "title": r.get("title", {}).get("rendered", ""), "lessons": []}
            for r in rows
        ]
        if a.out:
            with open(a.out, "w", encoding="utf-8") as f:
                json.dump(courses, f, ensure_ascii=False, indent=2)
        print(f"WP metadata: {len(courses)} course (isi materi belum diambil)")
    else:
        courses = load_local()
        print(f"Lokal courses.json: {len(courses)} course")

    rep = validate(courses, known)
    print(f"total={rep['total']} lolos={rep['ok']} upsert={rep['upsert']} "
          f"estimasi_bytes={rep['bytes']} ({rep['bytes']/1024:.0f} KB)")
    print(f"errors={len(rep['errors'])} warnings={len(rep['warnings'])}")
    for e in rep["errors"][:20]:
        print("  ERROR", e)
    for w in rep["warnings"][:20]:
        print("  WARN ", w)
    print("KESIMPULAN:", "AMAN untuk tahap import" if not rep["errors"] else "PERLU DIPERBAIKI dulu")
    return 0 if not rep["errors"] else 1


if __name__ == "__main__":
    sys.exit(main())
