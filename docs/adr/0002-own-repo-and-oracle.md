# 2. The core lives in its own repo, and the Python engine is the oracle

Date: 2026-12-21
Status: Accepted. Builds on crapless ADR 0011, which chose a Rust core and the order (crapless first, euchre second) but not where it lives.

## Context
Dan chose a single Rust rules core, with a Python binding and WebAssembly, for crapless and later Chicago euchre (crapless ADR 0011). The crapless repo already holds what makes the port checkable: the Python engine, a reference core behind a JSON boundary, golden traces and a test suite that can run against another core (`CRAPLESS_CORE`). Where the Rust code goes was left open. Euchre is a separate repo that will need the same core.

## Options considered
1. **A `core/` directory inside the crapless repo.** Nothing to link; the oracle and the port sit side by side. But euchre would depend on a game's repo, the crapless history mixes the port with the game, and the two projects' CLAUDE.md rules differ (the game is "fun first", the core is not).
2. **A new repo for the core, from the start.** The core has its own history, CI, CLAUDE.md, ADRs and case study, and euchre can depend on it without depending on crapless. The cost is two repos to keep in step while the oracle exists.
3. **Wait to decide until euchre starts.** Moving a half-built core later loses history and pull-request context.

## Decision
Option 2: `djwirz/rules-core`, public, MIT, created 2026-12-21.

- **The oracle rule.** Until crapless deletes its Python engine (slice 7 of the spec), the Python engine and crapless `docs/spec.md` §4 decide the rules. The conformance files here are copied from crapless, never edited, with a `PROVENANCE` of the commit and hashes. After the deletion this repo's traces and spec decide.
- **Crapless drives the proof.** The conformance suite runs in crapless (`CRAPLESS_CORE=crapless_core`) and in this repo (golden traces in `cargo test`), so neither repo's tests are rewritten.
- **Crates by game, shared parts later.** `crates/crapless` now; a shared crate only when euchre is a second user.
- **First commit exception.** The scaffolding went to `main` directly because an empty repository has no branch to open a pull request from. Everything after it is a pull request.

## Why
The core is meant to outlive any one game, and the work is portfolio work that deserves its own record: its pull requests, ADRs, CI and case study should read as one project, not as a folder in a dice game. The oracle rule keeps the argument about rules in one place while both engines exist.

## Consequences
- Two repos move together for a while. A change to the boundary is an ADR in both until the Python engine is gone, and `core-boundary.md` and `events.md` move here at slice 7.
- Crapless's CI will need to fetch or install the binding (shipping is open: spec §11).
- The case study and brag record for this work come from this repo's merged pull requests.
- Not decided: whether euchre's core joins this workspace (spec §14).
