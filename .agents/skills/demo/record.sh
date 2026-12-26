#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$skill/../../.."

suites=${1:-$(for file in crates/gaff/tests/flows/*.rs; do name=$(basename "$file" .rs); [ "$name" = main ] || echo "$name"; done)}
filter=$2
tag=$(echo $suites $filter | tr ' ' '+')

# A new state holds long enough to read. A step of an animation plays back to back. A long
# wait is cut, so a review never sits through a server boot.
step=100
read=600
most=1500
# The output frame rate, and the length of one frame. 39 is a single quote in awk.
tick=50
rate=$((1000 / tick))

if [ -n "$GAFF_DEMO_KEEP_FRAMES" ]; then
  tag="$tag-frames"
fi

out=${GAFF_DEMO_OUT:-$(pwd)/target/demo/$tag}
rm -rf "$out"
mkdir -p "$out"

echo "$out"

for suite in $suites; do
  # Test output goes to stderr, so stdout holds only the run directory and its videos.
  GAFF_DEMO_DIR="$out/$suite" cargo test -q -p gaff --test flows -- "$suite::$filter" >&2
done

found=0

for frames in "$out"/*/*/; do
  [ -d "$frames" ] || continue

  if [ -n "$GAFF_DEMO_KEEP_FRAMES" ]; then
    pngs=$(find "$frames" -name '*.png' | sort)
    if [ -z "$pngs" ]; then
      echo "$frames holds no frame. Is rune's cpu-boot feature on in crates/gaff/Cargo.toml?" >&2
      exit 1
    fi
    printf '%s\n' "$pngs"
    found=$((found + 1))
    continue
  fi

  if ! [ -f "$frames/holds.txt" ]; then
    echo "$frames holds no frame. Is rune's cpu-boot feature on in crates/gaff/Cargo.toml?" >&2
    exit 1
  fi

  found=$((found + 1))

  suite=$(basename "$(dirname "$frames")")
  name=$(basename "$frames")
  video="$out/$suite/$name.mp4"
  list="$frames/list.txt"

  awk -v dir="$frames" -v step="$step" -v read="$read" -v most="$most" -v tick="$tick" '
    { gap[NR] = $1; kind[NR] = $2 }
    END {
      for (i = 1; i <= NR; i++) {
        if (kind[i] == "m" && i < NR) {
          ms = step
        } else {
          ms = gap[i] < read ? read : gap[i]
          if (ms > most) ms = most
        }

        shown = int((ms + tick - 1) / tick)
        for (k = 0; k < shown; k++) {
          printf "file %c%s/%03d.png%c\nduration %.3f\n", 39, dir, i, 39, tick / 1000
        }
      }
    }' "$frames/holds.txt" > "$list"

  ffmpeg -loglevel error -y -f concat -safe 0 -i "$list" -r "$rate" -pix_fmt yuv420p \
    -movflags +faststart "$video"
  if [ -f "$frames/shows.txt" ]; then
    cp "$frames/shows.txt" "$out/$suite/$name.txt"
  fi
  rm -rf "$frames"

  echo "$video"
done

if [ "$found" = 0 ]; then
  echo "No flow ran; check the suite and filter names." >&2
  exit 1
fi
