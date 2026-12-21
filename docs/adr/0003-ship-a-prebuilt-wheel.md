# 3. Ship the binding as a prebuilt abi3 wheel

Date: 2026-12-21
Status: Accepted. The Render step is not yet proven (see Consequences); the decision stands unless that proof fails.

## Context
Crapless's Render build is `uv sync --locked --no-dev` with no Rust (crapless `render.yaml`). The binding is a compiled extension, so it has to reach Render somehow (spec §11 lists four options). Current docs, read on 2026-12-21: PyO3 0.30.1 offers `abi3-py314`, one wheel for CPython 3.14 and later, but the stable ABI `abi3` does not cover free-threaded builds; maturin 1.16.0 sets PyO3's extension-module build mode itself; `PyO3/maturin-action` builds `manylinux` wheels. Render's docs list Rust as its own native runtime, and an older forum post says Rust is not in the Python runtime; I found no current page that settles it, so building from source on Render is unverified.

## Options considered
1. **A. Prebuilt wheel attached to a GitHub Release, pinned by URL and hash in crapless's `uv.lock`.** Render only downloads a wheel, so its build stays as it is.
2. **B. Publish to PyPI.** A public package and a name to hold, for a core only crapless uses.
3. **C. Build from git on Render.** Needs Rust in the Python runtime: unverified, and slow if it works.
4. **D. Docker deploy.** A different deploy from today's; whether it stays free is unchecked.

## Decision
Option A. Build one `abi3` wheel (`abi3-py314`, crapless needs Python 3.14 or later) per platform: `manylinux` x86-64 for Render, plus macOS for Dan's laptop and the CI runners. Free-threaded Python is out of scope. The module is named `crapless_core` so `CRAPLESS_CORE=crapless_core` works unchanged. `crates/crapless` stays free of PyO3; only `bindings/python` depends on it, so the crate builds for `wasm32-unknown-unknown` (checked in CI).

If the Render step fails, fall back to D, then C. The server must never run without a core: if the import fails, the process refuses to start.

## Why
It keeps Render's build as it is, needs no account beyond GitHub, and one wheel serves several Python versions. A release step to maintain is the cost.

## Consequences
- Slice 2 proves the wheel builds and imports in CI and loads under crapless's `CRAPLESS_CORE`. It does **not** yet prove a Render build; that is a follow-up, and a crapless change.
- Rust is pinned in `rust-toolchain.toml` (1.100.1) and the workspace uses edition 2024. Crates in the workspace: `crapless` (pure) and `crapless-core-python` (the binding). Nothing else until slice 3 needs it.
- Releases and the `uv.lock` pin come with slice 5, not now.
