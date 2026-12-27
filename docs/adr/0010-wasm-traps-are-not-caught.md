# 10. In WebAssembly a panic is a trap, not a refusal

Date: 2026-12-27
Status: Accepted. Narrows ADR 0006's guard to the Python binding.

## Context
No panic may cross the boundary as a crash (CLAUDE.md invariant 3). The Python binding wraps each call in `catch_unwind` (ADR 0006). On `wasm32-unknown-unknown` panics abort by default. wasm-bindgen's [catch-unwind page](https://wasm-bindgen.github.io/wasm-bindgen/reference/catch-unwind.html), read on 2026-12-27, says catching them needs `-Cpanic=unwind` with the standard library rebuilt, which needs a nightly toolchain.

## Options considered
1. **No guard.** A panic traps, JavaScript gets an exception, the page handles it.
2. **A nightly toolchain for the WebAssembly build**, with unwinding. The same guard as Python, but a second, unpinned-by-default toolchain and a rebuilt standard library.

## Decision
Option 1. The first line of defence is unchanged: the core forbids unsafe code and denies `unwrap`, `expect`, `panic` and indexing. If a call throws anyway, the page stops using that instance, logs the error to the console and says it can't replay until the page is reloaded. Nothing else on the page depends on the instance.

## Why
The pinned stable toolchain stays the only one. In the browser the core only re-derives what the server decided, so a trap loses a replay and nothing else.

## Consequences
- Invariant 3 holds in the browser by the lints and by the page's handling, not by a guard in the binding.
- Any later use of the core in the page that matters more than a replay revisits this.
- The instance is not reused after a throw: the docs do not say it is safe to.
