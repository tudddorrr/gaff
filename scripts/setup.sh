#!/bin/sh
set -e

cd "$(dirname "$0")/.."

pnpm -C server install
cargo fetch

# Every checkout keeps its own data directory for the published address and the view state, and
# opens the primary checkout's database, so an agent setting made in a worktree reaches every
# other one and nothing is copied back and forth.
env=server/.env
primary=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")

if [ ! -f "$env" ]; then
  printf 'GAFF_DATA_DIR=../data\n' > "$env"
fi

share() {
  if [ "$PWD" = "$primary" ]; then
    return
  fi

  if grep -q '^GAFF_DB=' "$env"; then
    return
  fi

  db="$primary/data/app.db"
  mkdir -p "$primary/data"

  # The first checkout to share the file leaves a copy behind, so a table a branch rewrites can
  # still be opened by hand.
  if [ -f "$db" ]; then
    cp "$db" "$db.bak-$(date +%s)"
  fi

  printf 'GAFF_DB=%s\n' "$db" >> "$env"
  echo "opened the database at $db"
}

share

# A database this worktree kept before it shared one holds documents nothing else reads.
if grep -q '^GAFF_DB=' "$env" && [ -f data/app.db ]; then
  echo "this worktree still holds its own database at data/app.db, and nothing reads it now" >&2
fi

cat "$env"
