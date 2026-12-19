#!/bin/sh
set -e

cd "$(dirname "$0")/.."

# mbx drops the whole managed target and the next build restores it from the store; without mbx only gaff's objects go.
if command -v mbx >/dev/null 2>&1; then
  mbx clean
else
  cargo clean -p gaff
fi
