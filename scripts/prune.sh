#!/bin/sh
set -e

cd "$(dirname "$0")/.."

# Dependencies stay: a worktree or a profile change leaves a full copy of this crate's objects behind.
cargo clean -p gaff
