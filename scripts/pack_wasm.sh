#!/bin/sh
# Pack a built package (scripts/build_wasm.sh [crapless|craps]) into an npm tarball in OUTDIR,
# then replace pkg/ with what the tarball holds, so the tests run next are of the files that ship.
#
#   scripts/pack_wasm.sh OUTDIR [crapless|craps]
set -eu

[ $# -ge 1 ] && [ $# -le 2 ] || { echo "usage: $0 OUTDIR [crapless|craps]" >&2; exit 1; }
here=$(cd "$(dirname "$0")/.." && pwd)
if [ "${2:-}" = "craps" ]; then pkg="$here/bindings/craps-wasm/pkg"; else pkg="$here/bindings/wasm/pkg"; fi
mkdir -p "$1"
out=$(cd "$1" && pwd)

name=$(cd "$pkg" && npm pack --silent --pack-destination "$out")
rm -rf "$pkg"
mkdir "$pkg"
tar -xzf "$out/$name" -C "$pkg" --strip-components=1
echo "packed $out/$name"
