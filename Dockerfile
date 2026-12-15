# Build di image Rust resmi (glibc), jalankan di bookworm-slim.
# Tidak ada kredensial di image — DATABASE_URL & DC_BONUS_TOKEN lewat env platform.
FROM rust:1.100-slim-bookworm AS builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --bins

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/dc-academy-server /usr/local/bin/dc-academy-server
COPY data/produk.csv data/wawasan.csv data/courses.json /app/data/
COPY data/enrollments.example.json /app/data/enrollments.json
WORKDIR /app
ENV PORT=3000 DC_DATA_ROOT=/app RUST_LOG=info
EXPOSE 3000
CMD ["/usr/local/bin/dc-academy-server"]
