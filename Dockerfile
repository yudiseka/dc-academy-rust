# Dockerfile — build binary Rust statis (musl), jalankan di image scratch kecil.
# Tidak menyimpan kredensial. Data CSV di-copy read-only.

FROM rust:1.100-slim-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends musl-tools ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-musl
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --bins --target x86_64-unknown-linux-musl

FROM scratch
COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/dc-academy-server /dc-academy-server
COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
# Data sumber. Di produksi bisa diganti mount/secret bila sumber berubah.
# File contoh; courses.json diisi dari data LearnDash asli (tidak di-commit bila sensitif).
COPY data/produk.csv data/wawasan.csv /app/data/
COPY data/courses.example.json /app/data/
WORKDIR /app
ENV PORT=8080 DC_DATA_ROOT=/app RUST_LOG=info
EXPOSE 8080
ENTRYPOINT ["/dc-academy-server"]
