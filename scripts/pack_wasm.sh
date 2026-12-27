#!/bin/sh
# Pack bindings/wasm/pkg (build it first: scripts/build_wasm.sh) into an npm tarball in OUTDIR,
# then replace pkg/ with what the tarball holds, so the tests run next are of the files that ship.
#
#   scripts/pack_wasm.sh OUTDIR
set -eu

[ $# -eq 1 ] || { echo "usage: $0 OUTDIR" >&2; exit 1; }
here=$(cd "$(dirname "$0")/.." && pwd)
pkg="$here/bindings/wasm/pkg"
mkdir -p "$1"
out=$(cd "$1" && pwd)

name=$(cd "$pkg" && npm pack --silent --pack-destination "$out")
rm -rf "$pkg"
mkdir "$pkg"
tar -xzf "$out/$name" -C "$pkg" --strip-components=1
echo "packed $out/$name"
