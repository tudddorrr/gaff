#!/bin/sh
set -e

cd "$(dirname "$0")/.."

pnpm -C server install
cargo fetch

if [ ! -f server/.env ]; then
  printf 'GAFF_DATA_DIR=../data\n' > server/.env
fi

cat server/.env
