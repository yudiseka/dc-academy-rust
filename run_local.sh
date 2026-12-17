#!/usr/bin/env bash
# Jalankan server lokal (MySQL Community) di PORT=3099.
# Password tidak disimpan di repo — diambil dari secrets file (chmod 600).
set -euo pipefail
cd "$(dirname "$0")"
source /home/ubuntu/.hermes/profiles/bambang/secrets/mysql_local.env
export DATABASE_URL="mysql://dcdev:${MYSQL_DEV}@127.0.0.1:3306/dc_academy_dev"
export PORT="${PORT:-3099}"
export DC_DATA_ROOT="$(pwd)"
exec ./target/release/dc-academy-server
