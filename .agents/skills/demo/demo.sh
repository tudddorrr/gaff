#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$skill/../../.."

listing=$(sh "$skill/record.sh" "$@")
out=$(printf '%s\n' "$listing" | head -1)

main=$(git worktree list --porcelain | awk '/^worktree /{print $2; exit}')
repo=$(basename "${main:-$(pwd)}")
here=$(basename "$(pwd)")
worktree=${GAFF_DEMO_WORKTREE:-$([ "$here" = "$repo" ] && echo "" || echo "$here")}

node "$skill/gallery.mjs" "$out" "$repo" "$worktree" > /dev/null
echo "$out/index.html"

command -v open >/dev/null && open "$out/index.html"
