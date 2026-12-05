#!/bin/sh
set -e

cd "$(dirname "$0")/.."

[ -f server/.env ] || sh scripts/setup.sh

(cd server && node --env-file-if-exists=.env --watch src/main.ts &)
trap 'kill 0' EXIT INT TERM

waited=0
while [ ! -f data/server.url ]; do
  if [ "$waited" -ge 25 ]; then
    echo "server did not start, see the log above" >&2
    exit 1
  fi
  sleep 0.2
  waited=$((waited + 1))
done

GAFF_DATA_DIR=./data cargo run -q -p gaff
