#!/usr/bin/env python3
"""
Ekstrak isi course dari WordPress LearnDash -> staging JSON (BACA-SAJA, tanpa DB/WP write).

Data mentah diambil via curl baca-saja (lihat fetch di /tmp/wpfetch*.sh) dan
disimpan di /tmp/wpout:
  courses.json        daftar 69 course (id, slug, title, status)
  lessons{,2..6}.json daftar 536 lesson (id, slug, title, menu_order, link)
  topics_full_*.json  daftar 1918 topic (id, title, menu_order, link, content.rendered)

Korelasi memakai SLUG di `link` (WP memakai slug course/lesson, bukan ID):
  /courses/{course_slug}/lessons/{lesson_slug}/topic/{topic_slug}/

YouTube ID diambil dari <presto-player src="//www.youtube.com/embed/ID">
yang sudah ada di topic content.rendered (tidak perlu request ke presto-videos).

Output: {"source":..., "courses":[{slug,title,lessons:[{id,title,kind,order,topics,
content_html,videos:[{title,youtube_id}]}]}]}
"""
import argparse
import glob
import json
import os
import re

RAW = "/tmp/wpout"
YT = re.compile(r"(?:youtu\.be/|youtube\.com/(?:embed/|v/|watch\?v=))([\w-]{11})")
COURSE = re.compile(r"/courses/([^/]+)/")
LESSON = re.compile(r"/lessons/([^/]+)/")


def load_glob(pattern):
    out, seen = [], set()
    for f in sorted(glob.glob(os.path.join(RAW, pattern))):
        try:
            rows = json.load(open(f, encoding="utf-8"))
        except Exception:
            continue
        if not isinstance(rows, list):
            continue
        for r in rows:
            k = r.get("id")
            if k is not None and k in seen:
                continue
            if k is not None:
                seen.add(k)
            out.append(r)
    return out


def clean_html(raw):
    if not raw:
        return ""
    ps = re.findall(r"<p[^>]*>(.*?)</p>", raw, re.S)
    return " ".join(re.sub(r"<[^>]+>", "", p).strip() for p in ps).strip()


def ordkey(r):
    try:
        return (int(r.get("menu_order") or 0), int(r.get("id") or 0))
    except Exception:
        return (0, 0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", help="batasi slug course tertentu")
    a = ap.parse_args()

    courses = load_glob("courses.json")
    lessons = load_glob("lessons_full_*.json") or load_glob("lessons*.json")
    topics = load_glob("topics_full_*.json")

    slug2course = {c["slug"]: c for c in courses}
    # lesson slug -> lesson (link bisa duplicate; pakai yang pertama)
    lesson_by_slug = {}
    for l in lessons:
        m = LESSON.search(l.get("link", ""))
        if m:
            lesson_by_slug.setdefault(m.group(1), l)

    # topic dikelompokkan per lesson slug
    topics_by_lesson = {}
    for t in topics:
        link = t.get("link", "")
        ml = LESSON.search(link)
        if not ml:
            continue
        ids = list(dict.fromkeys(YT.findall((t.get("content", {}) or {}).get("rendered", "") or "")))
        if not ids:
            continue
        topics_by_lesson.setdefault(ml.group(1), []).append((t, ids))

    result = []
    for c in courses:
        slug = c["slug"]
        if a.only and a.only != slug:
            continue
        course_lessons = []
        for l in lessons:
            ml = LESSON.search(l.get("link", ""))
            mc = COURSE.search(l.get("link", ""))
            if not ml or not mc or mc.group(1) != slug:
                continue
            lslug = ml.group(1)
            videos = []
            seen_ids = set()
            # 1) video yang ditanam langsung di content lesson
            lraw = (l.get("content", {}) or {}).get("rendered", "") or ""
            for yid in dict.fromkeys(YT.findall(lraw)):
                videos.append({"title": (l.get("title", {}) or {}).get("rendered", "").strip() or lslug, "youtube_id": yid})
                seen_ids.add(yid)
            # 2) video dari topik di bawah lesson
            tlist = sorted(topics_by_lesson.get(lslug, []), key=lambda x: ordkey(x[0]))
            for t, ids in tlist:
                title = (t.get("title", {}) or {}).get("rendered", "").strip() or f"Video {len(videos)+1}"
                for yid in ids:
                    if yid in seen_ids:
                        continue
                    seen_ids.add(yid)
                    videos.append({"title": title, "youtube_id": yid})
            course_lessons.append(
                {
                    "id": f"l{l['id']}",
                    "wp_id": l["id"],
                    "title": (l.get("title", {}) or {}).get("rendered", "").strip() or lslug,
                    "kind": "Text",
                    "order": int(l.get("menu_order") or 0) or len(course_lessons) + 1,
                    "topics": len(videos),
                    "content_html": clean_html((l.get("content", {}) or {}).get("rendered", "")),
                    "source_url": "",
                    "videos": videos,
                }
            )
        course_lessons.sort(key=lambda x: x["order"])
        for i, l in enumerate(course_lessons, 1):
            l["order"] = i
        nv = sum(len(l["videos"]) for l in course_lessons)
        result.append(
            {
                "slug": slug,
                "sku": "",
                "title": (c.get("title", {}) or {}).get("rendered", "").strip(),
                "lessons": course_lessons,
                "gate": None,
            }
        )
        print(f"{slug}: {len(course_lessons)} lesson, {nv} video", flush=True)

    with open(a.out, "w", encoding="utf-8") as f:
        json.dump({"source": "WP LearnDash extraction (read-only)", "courses": result}, f, ensure_ascii=False, indent=2)
    n_all = sum(sum(len(l["videos"]) for l in c["lessons"]) for c in result)
    print(f"Tersimpan {len(result)} course, {n_all} video -> {a.out}")


if __name__ == "__main__":
    main()
