#!/usr/bin/env bash
# Compile the paper to the repository root, naming the PDF after its title
# in snake_case.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
title=$(tr -d '\r' < "$root/paper/main.typ" | sed -n 's/^ *title: \[\(.*\)\],$/\1/p' | head -n 1)
[ -n "$title" ] || { echo "no title in paper/main.typ" >&2; exit 1; }
name=$(printf '%s' "$title" | tr '[:upper:]' '[:lower:]' | sed 's/[^a-z0-9]\{1,\}/_/g; s/^_//; s/_$//')

typst compile --root "$root/paper" "$root/paper/main.typ" "$root/$name.pdf" "$@"
echo "$name.pdf"
