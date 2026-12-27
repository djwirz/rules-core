#!/bin/sh
# Check conformance/ (the golden scenarios and traces, and the malformed-input list) against the
# hashes in conformance/PROVENANCE. Never edit conformance/ by hand. The files were copied from
# crapless before its Python engine was deleted (ADR 0008).
#
#   scripts/sync_conformance.sh --check
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
dest="$here/conformance"

hashes() {
  (cd "$dest" && { find scenarios traces -type f -name '*.json'; echo malformed.json; } | LC_ALL=C sort | while read -r f; do
    printf '%s  %s\n' "$(shasum -a 256 "$f" | cut -d' ' -f1)" "$f"
  done)
}

if [ "${1:-}" != "--check" ]; then echo "usage: $0 --check" >&2; exit 2; fi
[ -f "$dest/PROVENANCE" ] || { echo "conformance/PROVENANCE is missing" >&2; exit 1; }
expected=$(sed -n '/^files:$/,$p' "$dest/PROVENANCE" | tail -n +2)
actual=$(hashes)
if [ "$expected" != "$actual" ]; then
  echo "conformance/ differs from PROVENANCE. It is never edited by hand" >&2
  exit 1
fi
echo "conformance/ matches PROVENANCE"
