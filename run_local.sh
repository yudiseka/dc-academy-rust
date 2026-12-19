#!/usr/bin/env bash
set -euo pipefail
source /home/ubuntu/.hermes/profiles/bambang/secrets/mysql_local.env
[ -f /home/ubuntu/dconsulting/academy-rust/secrets/smtp.env ] && source /home/ubuntu/dconsulting/academy-rust/secrets/smtp.env
export DATABASE_URL="mysql://dcdev:${MYSQL_DEV}@127.0.0.1:3306/dc_academy_dev"
export PORT=3099
export DC_DATA_ROOT=/home/ubuntu/dconsulting/academy-rust
exec /home/ubuntu/dconsulting/academy-rust/target/release/dc-academy-server
