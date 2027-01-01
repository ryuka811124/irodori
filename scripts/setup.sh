#!/bin/sh
# Writes .env with fresh passwords. Keeps an existing one.
set -eu
cd "$(dirname "$0")/.."
[ -f .env ] && { echo ".env はそのまま使います"; exit 0; }
umask 077
word() { od -An -tx1 -N"$1" /dev/urandom | tr -d ' \n'; }
printf 'MINIO_PASSWORD=%s\nIRODORI_DEMO_PASSWORD=%s\n' "$(word 20)" "$(word 6)" > .env
echo ".env を作りました（デモのパスワードは IRODORI_DEMO_PASSWORD です）"
