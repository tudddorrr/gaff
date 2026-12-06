#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)

GAFF_DEMO_KEEP_FRAMES=1 exec sh "$skill/record.sh" "$@"
