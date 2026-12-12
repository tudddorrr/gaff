#!/bin/sh
set -e

cd "$(dirname "$0")/.."

pnpm -C server lint
pnpm -C server fmt
pnpm -C server typecheck
pnpm -C server test
pnpm -C server build

cargo fmt --all --check
cargo clippy -p gaff --all-targets -- -D warnings
cargo test -p gaff
