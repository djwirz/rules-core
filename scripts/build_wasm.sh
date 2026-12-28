#!/bin/sh
# Build a WebAssembly package and print the .wasm size (docs/slice-8-replay.md §6):
# crapless (the default) into bindings/wasm/pkg, craps into bindings/craps-wasm/pkg.
#
#   scripts/build_wasm.sh [crapless|craps]
#
# Needs the wasm-bindgen CLI at the crate's pinned version:
#
#   cargo install --locked wasm-bindgen-cli --version "$(scripts/build_wasm.sh --cli-version)"
#
# WASM_BINDGEN names the CLI if it is not on the PATH.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
if [ "${1:-}" = "craps" ]; then
  game=craps; crate="$here/bindings/craps-wasm"
else
  game=crapless; crate="$here/bindings/wasm"
fi
pkg="$crate/pkg"
cli=${WASM_BINDGEN:-wasm-bindgen}

# The crate's pin is the one place the version is written.
pin=$(sed -n 's/^wasm-bindgen = "=\([0-9][0-9.]*\)"$/\1/p' "$crate/Cargo.toml")
[ -n "$pin" ] || { echo "no exact wasm-bindgen pin in $crate/Cargo.toml" >&2; exit 1; }
if [ "${1:-}" = "--cli-version" ]; then echo "$pin"; exit 0; fi

found=$("$cli" --version | cut -d' ' -f2)
[ "$found" = "$pin" ] || { echo "wasm-bindgen CLI is $found, the crate pins $pin" >&2; exit 1; }

cd "$here"
cargo build --release --locked -p "$game-core-wasm" --target wasm32-unknown-unknown
rm -rf "$pkg"
"$cli" --target web --out-name "${game}_core" --out-dir "$pkg" \
  "${CARGO_TARGET_DIR:-$here/target}/wasm32-unknown-unknown/release/${game}_core_wasm.wasm"
cp "$crate/package.json" "$here/LICENSE" "$pkg/"

node -e '
  const fs = require("node:fs"), zlib = require("node:zlib");
  const raw = fs.readFileSync(process.argv[1]);
  console.log(`.wasm bytes: raw ${raw.length}, gzip ${zlib.gzipSync(raw, { level: 9 }).length}, ` +
    `brotli ${zlib.brotliCompressSync(raw).length}`);
' "$pkg/${game}_core_bg.wasm"
