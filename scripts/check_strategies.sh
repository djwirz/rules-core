#!/bin/sh
# Check strategies/ (copied from the craps repo, never edited here) against the hashes in
# strategies/PROVENANCE.
set -eu

dest=$(cd "$(dirname "$0")/.." && pwd)/strategies
[ -f "$dest/PROVENANCE" ] || { echo "strategies/PROVENANCE is missing" >&2; exit 1; }
expected=$(sed -n '/^files:$/,$p' "$dest/PROVENANCE" | tail -n +2)
actual=$(cd "$dest" && find . -name '*.json' | sed 's|^\./||' | LC_ALL=C sort | while read -r f; do
  printf '%s  %s\n' "$(shasum -a 256 "$f" | cut -d' ' -f1)" "$f"
done)
if [ "$expected" != "$actual" ]; then
  echo "strategies/ differs from PROVENANCE. It is never edited by hand" >&2
  exit 1
fi
echo "strategies/ matches PROVENANCE"
