#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$skill/../../.."

suites="$*"
if [ -z "$suites" ]; then
  suites=$(for file in crates/gaff/tests/*.rs; do basename "$file" .rs; done)
fi

run=$(echo $suites | tr ' ' '+')
out="$(pwd)/target/demo/$run"

rm -rf "$out"
mkdir -p "$out"

for suite in $suites; do
  GAFF_DEMO_DIR="$out/$suite" cargo test -q -p gaff --test "$suite"
done

for frames in "$out"/*/*/; do
  [ -d "$frames" ] || continue
  suite=$(basename "$(dirname "$frames")")
  name=$(basename "$frames")
  ffmpeg -loglevel error -y -framerate 1 -i "$frames/%03d.png" -pix_fmt yuv420p "$out/$suite/$name.mp4"
  [ -f "$frames/shows.txt" ] && cp "$frames/shows.txt" "$out/$suite/$name.txt"
  rm -rf "$frames"
done

main=$(git worktree list --porcelain | awk '/^worktree /{print $2; exit}')
repo=$(basename "${main:-$(pwd)}")
here=$(basename "$(pwd)")
worktree=${GAFF_DEMO_WORKTREE:-$([ "$here" = "$repo" ] && echo "" || echo "$here")}

node "$skill/gallery.mjs" "$out" "$repo" "$worktree" > /dev/null
echo "$out/index.html"

command -v open >/dev/null && open "$out/index.html"
