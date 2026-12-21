#!/bin/sh
# Line cap for client sources and flow suites, with a shrinking exception list.
# Usage: scripts/file-size.sh [--update-exceptions [--allow-raise]]
set -eu

cd "$(dirname "$0")/.."

CAP=800
EXC=scripts/file-size-exceptions.txt
update=0
raise=0

for arg in "$@"; do
  case "$arg" in
    --update-exceptions) update=1 ;;
    --allow-raise) raise=1 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

files=$(git ls-files -- 'crates/gaff/src' 'crates/gaff/tests/flows' | grep '\.rs$' || true)
tmp=$(mktemp "${TMPDIR:-/tmp}/gaff-file-size.XXXXXX")
trap 'rm -f "$tmp"' EXIT INT TERM HUP

status=0
count() {
  awk 'END { print NR }' "$1"
}

ceiling() {
  [ -f "$EXC" ] || return 0
  awk -v want="$1" '
    { sub(/#.*/, ""); if (NF < 2) next; if ($1 == want) print $2 }
  ' "$EXC" | head -n 1
}

if [ "$update" -eq 1 ]; then
  : > "$tmp"
  for f in $files; do
    [ -f "$f" ] || continue
    n=$(count "$f")
    if [ "$n" -le "$CAP" ]; then
      continue
    fi
    old=$(ceiling "$f")
    if [ -z "$old" ]; then
      if [ "$raise" -eq 1 ]; then
        val=$n
      else
        echo "new oversized file $f ($n lines); rerun with --allow-raise" >&2
        status=1
        continue
      fi
    elif [ "$raise" -eq 1 ] || [ "$n" -lt "$old" ]; then
      val=$n
    else
      val=$old
    fi
    printf '%s %s\n' "$f" "$val" >> "$tmp"
    if [ "$n" -gt "$val" ]; then
      echo "$f is $n lines, above its ceiling $val" >&2
      status=1
    fi
  done
  sort -k1,1 "$tmp" > "$tmp.sorted"
  {
    echo "# <path> <ceiling>: line ceilings for files above $CAP. Ceilings only go down."
    echo "# Refresh with scripts/file-size.sh --update-exceptions."
    cat "$tmp.sorted"
  } > "$EXC"
  rm -f "$tmp.sorted"
  echo "wrote $EXC"
  exit "$status"
fi

if [ -f "$EXC" ]; then
  while IFS= read -r raw; do
    clean=${raw%%#*}
    set -- $clean
    if [ "$#" -eq 0 ]; then
      continue
    fi
    if [ "$#" -ne 2 ]; then
      echo "$EXC expects '<path> <ceiling>': $raw" >&2
      status=1
      continue
    fi
    path=$1
    limit=$2
    case "$limit" in
      ''|*[!0-9]*)
        echo "$EXC has a non-numeric ceiling for $path: $limit" >&2
        status=1
        continue
        ;;
    esac
    case "$path" in
      crates/gaff/src/*.rs|crates/gaff/tests/flows/*.rs) ;;
      *)
        echo "$EXC lists $path, which is outside the cap's scope" >&2
        status=1
        continue
        ;;
    esac
    if [ ! -f "$path" ]; then
      echo "$EXC lists a missing file: $path" >&2
      status=1
      continue
    fi
    n=$(count "$path")
    if [ "$n" -le "$CAP" ]; then
      echo "$EXC lists $path at $n lines, which needs no ceiling" >&2
      status=1
      continue
    fi
  done < "$EXC"
fi

for f in $files; do
  [ -f "$f" ] || continue
  n=$(count "$f")
  if [ "$n" -le "$CAP" ]; then
    continue
  fi
  c=$(ceiling "$f")
  if [ -z "$c" ]; then
    echo "$n lines: $f has no ceiling and is over the $CAP-line cap" >&2
    status=1
  elif [ "$n" -gt "$c" ]; then
    echo "$n lines: $f is above its ceiling $c" >&2
    status=1
  fi
  printf '%6d  ceiling %6s  %s\n' "$n" "${c:-none}" "$f" >> "$tmp"
done

sort -rn "$tmp"
count_over=$(awk 'END { print NR }' "$tmp")
echo "files over $CAP: $count_over"
exit "$status"
