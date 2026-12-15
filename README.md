# dc-academy-rust — fondasi rewrite academy (parallel, production aman)

Status: **prototipe/fondasi**. TIDAK terhubung ke academy produksi. Tidak mengubah harga, data, atau tracking.

## Arsitektur

```
src/model.rs    Product, Insight, Lead (harga disalin, tidak dihitung)
src/data.rs     loader CSV read-only dari /home/ubuntu/dconsulting/data/
src/render.rs   katalog + halaman produk + guard (myr.id, [ISI], H1)
src/bin/server.rs   Axum server: /healthz, /, /katalog, /p/{slug}, /leads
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

## Yang BELUM ada (jangan dikira sudah)

- Login/session, course progres, sertifikat (LearnDash)
- Checkout/Xendit + webhook
- Penyimpanan lead permanen + relay ke Jojo (sekarang hanya echo JSON)
- GA4/Meta/Clarity — sengaja tidak dipasang; butuh sign-off Udin (lihat todo)
- Domain/netlify deploy — butuh keputusan Yudis (lihat todo)
- SKU lain via slug_map — butuh persetujuan (lihat todo)

## Catatan kecepatan

Server hanya ~0,3 ms per halaman di lokal. Ini **bukan** bukti academy baru lebih cepat di produksi. Bottleneck academy sekarang ada di script pihak ketiga (gtag 1,46s, Facebook 1,36s, Clarity 1,32s). Ukur ulang setelah slice nyata jalan.
