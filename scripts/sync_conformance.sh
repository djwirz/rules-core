#!/bin/sh
# Copy the golden scenarios and traces, and the malformed-input list, from a crapless checkout into conformance/, and write
# conformance/PROVENANCE (commit and a SHA-256 per file). Never edit conformance/ by hand.
#
#   scripts/sync_conformance.sh <crapless-checkout> <commit>   copy, then write PROVENANCE
#   scripts/sync_conformance.sh --check                        verify conformance/ against PROVENANCE
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
dest="$here/conformance"

hashes() {
  (cd "$dest" && { find scenarios traces -type f -name '*.json'; echo malformed.json; } | LC_ALL=C sort | while read -r f; do
    printf '%s  %s\n' "$(shasum -a 256 "$f" | cut -d' ' -f1)" "$f"
  done)
}

if [ "${1:-}" = "--check" ]; then
  [ -f "$dest/PROVENANCE" ] || { echo "conformance/PROVENANCE is missing" >&2; exit 1; }
  expected=$(sed -n '/^files:$/,$p' "$dest/PROVENANCE" | tail -n +2)
  actual=$(hashes)
  if [ "$expected" != "$actual" ]; then
    echo "conformance/ differs from PROVENANCE. It is copied, never edited: run scripts/sync_conformance.sh" >&2
    exit 1
  fi
  echo "conformance/ matches PROVENANCE"
  exit 0
fi

[ $# -eq 2 ] || { echo "usage: $0 <crapless-checkout> <commit> | --check" >&2; exit 2; }
src=$1
want=$2
[ -z "$(git -C "$src" status --porcelain)" ] || { echo "$src has uncommitted changes" >&2; exit 1; }
have=$(git -C "$src" rev-parse HEAD)
[ "$have" = "$want" ] || { echo "$src is at $have, not $want" >&2; exit 1; }

rm -rf "$dest/scenarios" "$dest/traces"
mkdir -p "$dest/scenarios" "$dest/traces"
cp "$src"/tests/golden/scenarios/*.json "$dest/scenarios/"
cp "$src"/tests/golden/traces/*.json "$dest/traces/"
cp "$src"/tests/golden/malformed.json "$dest/malformed.json"
{
  echo "Copied from crapless (tests/golden/) by scripts/sync_conformance.sh. Never edited by hand."
  echo "source: $(git -C "$src" remote get-url origin | sed 's#\.git$##')"
  echo "commit: $have"
  echo "files:"
  hashes
} > "$dest/PROVENANCE"
echo "synced $(hashes | wc -l | tr -d ' ') files from $have"
