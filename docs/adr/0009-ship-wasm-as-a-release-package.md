# 9. The WebAssembly build ships as a package on the GitHub Release

Date: 2026-12-27
Status: Accepted. Builds on ADR 0003 and ADR 0006, which do the same for the wheel. Not yet proven: slices 8a to 8d do that.

## Context
Slice 8 runs the core in crapless's web page ([slice-8-replay.md](../slice-8-replay.md)). Crapless's Render build is `npm ci` and `npm run build` for the page, then `uv sync`, with no Rust. The compiled `.wasm` and its JavaScript have to reach that build, and the page must run the same core as the server.

## Options considered
1. **An npm-format tarball attached to the same GitHub Release as the wheels**, named by URL in crapless's `web/package.json`, its integrity hash recorded in `package-lock.json`.
2. **Publish to the npm registry.** A normal dependency, but a public package to hold and a publish token or trusted publisher to set up, for a core only crapless uses.
3. **Build from source in crapless's build.** Needs a Rust toolchain on Render and a checkout of this repo at a pinned commit; slower, and unverified there (ADR 0003).
4. **Commit the built files to crapless.** Nothing to set up, but binaries in git that no one can review.

## Decision
Option 1. The release workflow builds the package, its version equal to the tag and the wheels', packs it with `npm pack`, attaches it to the release and lists it in `SHA256SUMS`. Crapless pins it by URL. A crapless CI check fails if the wheel and the package come from different tags.

## Why
It needs no account or secret beyond what publishing wheels already uses, Render needs no Rust, and one tag gives the server and the page the same core.

## Consequences
- A core change is a tag here, then a change in crapless to two pins that must move together.
- A browser that kept an old page is caught by the protocol version and by the viewer's comparison with the server's state.
- If the release disappears, `npm ci` fails, so crapless cannot deploy until it is restored. The wheel already has this.
- That `npm ci` checks the hash of a URL dependency is expected, not yet tried. If it does not, crapless checks `SHA256SUMS` itself before installing.
- Moving to the npm registry later changes only where crapless gets the package.
