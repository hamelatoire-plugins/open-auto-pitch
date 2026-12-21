#!/bin/sh
# Applies this folder's clap-wrapper patches to the clap-wrapper source (the current directory),
# each once: a patch the source already holds is skipped.
set -e
dir=$(cd "$(dirname "$0")" && pwd)
for p in clap-wrapper-main-thread clap-wrapper-rescan-pending; do
  git apply --reverse --check "$dir/$p.patch" 2>/dev/null || git apply "$dir/$p.patch"
done
