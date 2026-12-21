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

pnpm -C server lint
pnpm -C server fmt
pnpm -C server typecheck
pnpm -C server test
pnpm -C server build

sh scripts/file-size.sh

cargo fmt --all --check

# mbx gives clippy its own check lane, so test runs beside it.
status=0
cargo_run clippy -p gaff --all-targets -- -D warnings &
clippy=$!
cargo_run test -p gaff &
tests=$!
wait "$clippy" || status=1
wait "$tests" || status=1
exit "$status"
