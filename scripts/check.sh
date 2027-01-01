#!/bin/sh
# Every test, or only a part: check.sh [rust|web]
# Needs Rust, Node.js, FFmpeg, Docker and a browser (`npx playwright install chromium`, or BROWSER_CHANNEL=chrome).
# Starts its own throw-away storage.
set -eu
cd "$(dirname "$0")/.."
docker build -q -t irodori-minio deploy/minio > /dev/null
NAME=irodori-check-$$
docker run --rm -d --name "$NAME" --tmpfs /data:size=1g -p 127.0.0.1::9000 -e MINIO_ROOT_USER=irodori -e MINIO_ROOT_PASSWORD=test-storage-1 irodori-minio sh -c 'mkdir -p /data/irodori && exec minio server /data' > /dev/null
trap 'docker stop "$NAME" > /dev/null' EXIT
MINIO_URL=http://$(docker port "$NAME" 9000/tcp); export MINIO_URL
export MINIO_PASSWORD=test-storage-1
web() { ( cd web && "$@" ); }
if [ "${1:-web}" = web ]; then
  [ -d web/node_modules ] || web npm ci --no-audit --no-fund
  web npm -s run check; web npm -s test; web npm -s run build
fi
if [ "${1:-rust}" = rust ]; then
  cargo test --workspace --lib --bins --test api
  cargo test --workspace --test outages -- --nocapture
fi
if [ "${1:-web}" = web ]; then
  cargo build -p irodori-server -p irodori-agent
  web npm -s run e2e
fi
