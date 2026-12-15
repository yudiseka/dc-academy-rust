# dc-academy-rust — fondasi rewrite academy (parallel, production aman)

Status: **prototipe/fondasi**. TIDAK terhubung ke academy produksi. Tidak mengubah harga, data, atau tracking.

## Arsitektur

```
src/model.rs    Product, Insight, Lead (harga disalin, tidak dihitung)
src/data.rs     loader CSV read-only dari /home/ubuntu/dconsulting/data/
src/render.rs     katalog + halaman produk + guard (myr.id, [ISI], H1)
src/course.rs     model Lesson/Course/Progress + DevSession
src/course_data.rs    loader data/courses.json (verifikasi SKU ke produk.csv)
src/course_render.rs  render daftar course + detail + progress bar
src/progress_store.rs store progres per-user (JSON file, DEV)
src/bin/server.rs   Axum: /healthz, /, /katalog, /p/{slug}, /leads,
                    /courses, /courses/{slug}, /courses/{slug}/complete, /progress
```

Build target: `x86_64-unknown-linux-musl` → binary statis ~1,4 MB.

## Uji lokal (sudah dijalankan 15 Des 2026)

```
PORT=8801 DC_DATA_ROOT=/home/ubuntu/dconsulting ./target/x86_64-unknown-linux-musl/release/dc-academy-server
curl localhost:8801/healthz        -> 200, 0.0003s
curl localhost:8801/               -> 200, 5612 B, 0.001s
curl localhost:8801/p/workshop-tax-makassar -> 200, 7401 B
curl -X POST /leads (valid)        -> {"ok":true,"received":"Uji","sku":"WTM01"}
curl -X POST /leads (invalid)      -> 422
curl /p/tidak-ada                  -> 404
```

Harga di halaman diverifikasi terhadap `data/produk.csv` WTM01: `2500000` (normal), `1888000` (bundling). Guard menolak `myr.id` dan `[ISI]`.

## Course & progres (fitur yang diminta)

Sumber: `data/courses.json`. **Belum diisi** — hanya `courses.example.json` (contoh, tidak di-load). Kalau file belum ada, server log warning dan **tidak menampilkan course palsu**. Isi dari data LearnDash asli sebelum dipakai.

Format (array atau `{ "courses": [...] }`):
```
{ "slug":"contoh-course", "sku":"CRS01", "title":"...",
  "lessons":[{"id":"l1","title":"...","kind":"text|video|quiz","order":1}] }
```
SKU divalidasi ke `produk.csv`; lesson duplikat/ `[ISI]` ditolak.

Endpoint (DEV ONLY — email via query string, **bukan auth produksi**):
```
GET  /courses
GET  /courses/{slug}?email=...          -> HTML + progress bar
POST /courses/{slug}/complete           -> form email + lesson_id
GET  /progress?email=...                -> JSON {"completed":[...]}
```

Uji nyata (15 Des 2026, fixture `courses.example.json`):
- `/courses` 200 (0,0004 dtk), `/courses/contoh-course` 200 (0,0005 dtk)
- complete `l1` → 33%, `l2` → 67%, `l3` → 100% `done:true`
- lesson_id ngawur → 400; progres tersimpan ke `data/progress/<email>.json`
- email dengan `../` disanitasi (tetap di folder progress)
- Tanpa `courses.json`: warning, katalog kosong — tidak mengarang data.

**Belum produksi:** login/session (cookie HttpOnly + CSRF), Postgres, sertifikat nyata. Jangan dipakai untuk user sungguhan sebelum itu.

## Deploy Fly.io

Prasyarat: akun Fly + kartu (free $5/bulan), `flyctl` terpasang, **belum saya jalankan**.

```
cd /home/ubuntu/dconsulting/academy-rust
fly auth login
fly launch --no-deploy --copy-config   # atau pakai fly.toml yang ada
fly secrets set ...                     # HANYA jika ada kredensial; tidak disimpan di repo
fly deploy
```

`fly.toml` memilih region `sin`, 1 shared vCPU / 256 MB (≈$2,19/bulan), health check `/healthz` tiap 30 detik, `auto_stop_machines = false` (mesin tidak tidur → TTFB stabil).

`Dockerfile`: multi-stage Rust → musl statis → image `scratch`, copy `data/produk.csv` + `wawasan.csv` ke `/app/data/`. `DC_DATA_ROOT=/app` (loader menambahkan `data/`).

## LearnDash rewrite — scope (b) [15 Des 2026]

Sumber data: dump **baca-only** dari LearnDash produksi via REST (69 course; 2 course Mahir Pajak). Disimpan di `data/courses.json`. Tidak ada data mengarang.

- Bonus: `mahir-pajak-bonus-workshop` — 13 lesson asli, gate token via env `DC_BONUS_TOKEN` (token tidak disimpan di repo).
- Asli: `mahir-pajak-umkm-dalam-21-hari` — 16 lesson, 69 topic.
- SKU divalidasi ke `produk.csv` (`CRS14`). Harga tidak diubah.

Fitur:
- `POST /login` — cookie `dc_sid` (HttpOnly) + `dc_email`; email harus ada di `data/enrollments.json` (156 email peserta Workshop Pajak). File ini **sengaja tidak di-commit** (data sensitif): salin `data/enrollments.example.json` → `data/enrollments.json` lalu isi dengan email peserta. Tanpa file itu, whitelist kosong & login ditolak.
- Gate token: `GET /courses/{slug}?token=...` → 200; tanpa/salah token → 403. Env kosong → gate ditutup (fail-closed).
- `POST /courses/{slug}/complete` — CSRF = sid; progres + sertifikat otomatis saat 100% kuis lulus.
- `POST /courses/{slug}/quiz` — skor, pass score, simpan skor terbaik.
- `GET /courses/{slug}/certificate` — kode sertifikat deterministik (8 hex, bukan secret).
- `GET /progress` — progres per email.

Uji nyata 15 Des 2026 (lokal, port 8810):
- gate: 403 / 200 / 403 / 200 sesuai token; login 200 + 2 Set-Cookie.
- complete 8% (1/13); quiz skor 100 → sertifikat terbit; GET certificate 200.
- CSRF kosong → 403.

**Belum produksi:** ini DEV-grade. Session tanpa expiry server-side & rotasi, password tidak diverifikasi (hanya whitelist email), penyimpanan JSON file (bukan Postgres). Jangan dipakai untuk user sungguhan sebelum itu.

## Yang BELUM ada (jangan dikira sudah)

- Checkout/Xendit + webhook
- Penyimpanan lead permanen + relay ke Jojo (sekarang hanya echo JSON)
- GA4/Meta/Clarity — sengaja tidak dipasang; butuh sign-off Udin (lihat todo)
- Domain/netlify deploy — butuh keputusan Yudis (lihat todo)
- SKU lain via slug_map — butuh persetujuan (lihat todo)

## Catatan kecepatan

Server hanya ~0,3 ms per halaman di lokal. Ini **bukan** bukti academy baru lebih cepat di produksi. Bottleneck academy sekarang ada di script pihak ketiga (gtag 1,46s, Facebook 1,36s, Clarity 1,32s). Ukur ulang setelah slice nyata jalan.
