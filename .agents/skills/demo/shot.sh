#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$skill/../../.."

if [ "$1" = scene ]; then
  name=${2:-}
  if [ -z "$name" ]; then
    echo "usage: sh .agents/skills/demo/shot.sh scene <name|all>" >&2
    exit 1
  fi

  out=${GAFF_DEMO_OUT:-$(pwd)/target/demo/scenes}
  rm -rf "$out"
  mkdir -p "$out"

  if [ "$name" = all ]; then
    names=$(cargo run -q -p gaff -- --list-scenes)
  else
    names=$name
  fi

  for scene in $names; do
    png="$out/$scene.png"
    cargo run -q -p gaff -- --scene "$scene" --size 1280x720 --at 0.4 --snap "$png" >&2
    echo "$png"
  done
  exit 0
fi

GAFF_DEMO_KEEP_FRAMES=1 exec sh "$skill/record.sh" "$@"
