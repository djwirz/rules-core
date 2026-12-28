#!/bin/sh
# The wheel and the WebAssembly packages must carry one version, and a release tag must name it
# (ADR 0009):
#
#   scripts/check_versions.sh          # the two agree
#   scripts/check_versions.sh v1.2.3   # and the tag is theirs
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
wheel=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$here/bindings/python/pyproject.toml")
package=$(node -p 'require(process.argv[1]).version' "$here/bindings/wasm/package.json")

[ -n "$wheel" ] || { echo "no version in bindings/python/pyproject.toml" >&2; exit 1; }
[ "$wheel" = "$package" ] || { echo "the wheel is $wheel, the package is $package" >&2; exit 1; }
craps=$(node -p 'require(process.argv[1]).version' "$here/bindings/craps-wasm/package.json")
[ "$wheel" = "$craps" ] || { echo "the wheel is $wheel, the craps package is $craps" >&2; exit 1; }
if [ $# -gt 0 ] && [ "$1" != "v$wheel" ]; then
  echo "tag $1 does not match version $wheel" >&2
  exit 1
fi
echo "version $wheel"
