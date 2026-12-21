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

server_pid=''
cleanup() {
  if [ -n "$server_pid" ]; then
    kill "$server_pid" 2>/dev/null || true
  fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

(
  pnpm -C server lint
  pnpm -C server fmt
  pnpm -C server typecheck
  pnpm -C server test
  pnpm -C server build
) &
server_pid=$!

status=0
sh scripts/file-size.sh || status=1
cargo fmt --all --check || status=1

# mbx gives clippy its own check lane, so test runs beside it.
cargo_run clippy -p gaff --all-targets -- -D warnings &
clippy=$!
cargo_run test -p gaff &
tests=$!
wait "$server_pid" || status=1
server_pid=''
wait "$clippy" || status=1
wait "$tests" || status=1
exit "$status"
