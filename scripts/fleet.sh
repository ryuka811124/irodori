#!/bin/sh
# Registers 300 simulated displays and keeps them running. Each has its own folder in var/fleet.
set -eu
cd "$(dirname "$0")/.."
. ./.env
URL=${IRODORI_URL:-http://127.0.0.1:8036}
DIR=${FLEET_DIR:-var/fleet}
json() { curl -fsS -H 'content-type: application/json' "$@"; }
TOKEN=$(json "$URL/api/login" -d "{\"login\":\"miura\",\"password\":\"$IRODORI_DEMO_PASSWORD\"}" | sed 's/.*"token":"\([0-9a-f]*\)".*/\1/')
# The first start of the server takes about a minute to prepare the demo; until then a group may be missing.
key() {
  for _ in $(seq 150); do
    json "$URL/api/keys" -H "authorization: Bearer $TOKEN" -d "{\"group\":\"$1\",\"uses\":$2}" 2>/dev/null | sed -n 's/.*"key":"\([0-9a-f]*\)".*/\1/p' | grep . && return
    [ "${waiting:-}" ] || echo "デモの準備ができるまで待っています" >&2
    waiting=1; sleep 2
  done
  echo "グループ $1 がありません。docker compose logs server を見てください" >&2; return 1
}
set -- displays --server "$URL" --dir "$DIR"
while read -r group count width height name; do
  # displays that have been registered before keep their identity; their key is not used again
  key=$(key "$group" "$count")
  set -- "$@" --batch "$key" "$name" "$count" "$width" "$height"
done <<LIST
mall 120 1920 1080 館内
gate 40 1080 1920 入口の柱
lobby 24 1920 1080 本社ロビー
factory 96 1920 1080 工場
square 20 3840 2160 駅前ビジョン
LIST
exec ${FLEET:-cargo run --release -q -p irodori-fleet --} "$@"
