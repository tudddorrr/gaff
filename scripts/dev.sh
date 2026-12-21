#!/bin/sh
set -e

cd "$(dirname "$0")/.."

cargo_run() {
  if command -v mbx >/dev/null 2>&1; then
    mbx "$@"
  else
    cargo "$@"
  fi
}

{ [ -f server/.env ] && [ -d server/node_modules ]; } || sh scripts/setup.sh

# A killed server skips unpublish, so server.url can name a dead port.
up() {
  url=$(sed -n 's|^http ||p' data/server.url 2>/dev/null)

  [ -n "$url" ] && curl -fsS -m 1 "$url/health" >/dev/null 2>&1
}

# For a debugger that needs source lines, use cargo run: dev-fast drops debug info.
# The build and the server boot do not wait on each other.
echo "building client..." >&2
cargo_run build --profile dev-fast -p gaff &
build=$!

if ! up; then
  (cd server && node --env-file-if-exists=.env --watch src/main.ts &)
  trap 'kill 0' EXIT INT TERM

  waited=0
  while ! up; do
    if [ "$waited" -ge 100 ]; then
      echo "server did not start, see the log above" >&2
      exit 1
    fi

    sleep 0.05
    waited=$((waited + 1))
  done
fi

wait "$build"

GAFF_DATA_DIR=./data ./target/dev-fast/gaff
