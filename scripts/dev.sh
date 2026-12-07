#!/bin/sh
set -e

cd "$(dirname "$0")/.."

{ [ -f server/.env ] && [ -d server/node_modules ]; } || sh scripts/setup.sh

# A killed server skips unpublish, so server.url can name a dead port.
up() {
  url=$(sed -n 's|^http ||p' data/server.url 2>/dev/null)

  [ -n "$url" ] && curl -fsS -m 1 "$url/health" >/dev/null 2>&1
}

if ! up; then
  (cd server && node --env-file-if-exists=.env --watch src/main.ts &)
  trap 'kill 0' EXIT INT TERM

  waited=0
  while ! up; do
    if [ "$waited" -ge 25 ]; then
      echo "server did not start, see the log above" >&2
      exit 1
    fi

    sleep 0.2
    waited=$((waited + 1))
  done
fi

# A plain debug build puts the window's binary here, and the watcher runs it direct.
client=${CARGO_TARGET_DIR:-target}/debug/gaff

# A save rebuilds the client and reopens the window. A build that fails leaves the window alone.
stamp=$(mktemp)
window=

launch() {
  touch "$stamp"

  if ! cargo build -q -p gaff; then
    echo "the client did not build, so the window is still the last good one" >&2
    return
  fi

  if [ -n "$window" ]; then
    kill "$window" 2>/dev/null || true
    wait "$window" 2>/dev/null || true
  fi

  GAFF_DATA_DIR=./data "$client" &
  window=$!
}

launch

while :; do
  sleep 0.5

  if [ -n "$(find crates -type f -newer "$stamp" -print -quit)" ]; then
    launch
  fi
done
