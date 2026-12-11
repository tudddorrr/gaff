#!/bin/sh
set -e

skill=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$skill/../../.."

orig="${ORCA_TERMINAL_HANDLE:?not an Orca terminal - run the ux-review skill from one}"
short=$(uuidgen | tr 'A-Z' 'a-z' | cut -c1-8)
session=$(uuidgen | tr 'A-Z' 'a-z')

orca="${ORCA_CLI_COMMAND:-${ORCA_CLI_BIN_DIR:+$ORCA_CLI_BIN_DIR/orca}}"
command -v "$orca" >/dev/null || orca=orca

# --worktree active keeps the study in this checkout, so it reads the app you see.
# @file hands the brief over as pi's first message, so nothing is typed into a TUI still drawing.
"$orca" terminal create \
  --worktree active \
  --title "ux-$short" \
  --command "UX_SHORT=$short UX_ORIG=$orig pi --session-id $session @$skill/brief.md" \
  --json
