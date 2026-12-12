#!/bin/sh
set -e

cd "$(dirname "$0")/.."

pnpm -C server install
cargo fetch

if [ ! -f server/.env ]; then
  printf 'GAFF_DATA_DIR=../data\n' > server/.env
fi

# The primary checkout's database holds the folders, documents and agent settings a worktree
# starts from, so a new worktree does not open empty.
seed() {
  if [ -f data/app.db ]; then
    return
  fi

  common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return
  source="$(dirname "$common")/data"

  if [ "$source" = "$PWD/data" ] || [ ! -f "$source/app.db" ]; then
    return
  fi

  url=''

  if [ -f "$source/server.url" ]; then
    url=$(sed -n 's|^http ||p' "$source/server.url")
  fi

  if [ -n "$url" ] && curl -fsS -m 1 "$url/health" >/dev/null 2>&1; then
    echo "kept the worktree empty: the server in $source holds the database, stop it and rerun" >&2
    return
  fi

  mkdir -p data
  cp "$source/app.db" data/app.db
  echo "copied documents and settings from $source/app.db"
}

seed

cat server/.env
