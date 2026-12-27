# rules-core: instructions for Claude

One rules core in Rust for Dan's card and dice games, with Python and WebAssembly bindings. Crapless is ported first, Chicago euchre second. Dan chose this on 2026-12-20 as deliberate, over-engineered portfolio work (crapless ADR 0011), so "fun first" and "don't add a tool to show a skill" do not govern it. Use they/them for Dan.

## Status
Slices 1 to 6 of `docs/spec.md` §12 are done and `v0.1.0` is released (three wheels: macOS x86-64, macOS arm64, Linux x86-64, Python 3.14 abi3). Built: the crapless rules in Rust, the Python binding (`crapless_core`) and the golden-trace, house-edge and CI checks. Not built: WebAssembly in the page (slice 8; only a `wasm32` compile check runs), anything past crapless (Chicago euchre), and the Python engine is not deleted (slice 7). The live crapless site has run on the wheel since 2026-12-21, and `core` is the default of `CRAPLESS_ENGINE` (crapless ADR 0019); the evidence rests on little play. Read `docs/spec.md` first. The oracle is the Python engine in the crapless repo (`~/projects/crapless`, `src/crapless/engine/`), and the core is done when crapless runs on it and the Python engine is gone.

**Next:** see `docs/spec.md` §12 for the remaining slices (7 and 8). Each is a pull request. Quote no speed benefit for the core: see "Speed" in the README and `docs/performance.md`.

## How we work
- Pull requests only. Never push to `main`. Merged PRs are the project's record. (The first commit, the scaffolding, was the one exception, because an empty repo has no `main` to branch from.)
- Spec first, then one thin slice per PR. Start each slice in plan mode.
- Every decision that would be expensive to reverse gets an ADR in `docs/adr/` (format: ADR 0001). Don't decide quietly in code. ADRs are `Accepted` in the PR that adds them; supersede, never rewrite.
- When the spec and the code disagree, stop and ask. If the decision changes, update the spec in the same PR.
- **The oracle wins.** Where the Rust core and the Python engine disagree on a rules question, the Python engine and `~/projects/crapless/docs/spec.md` §4 are right, until the engine is deleted. After that, the golden traces and the spec in this repo are.
- Never edit `conformance/` by hand. It is copied from crapless (see its `PROVENANCE`).
- Built with Claude Code. The case study says so once, briefly, under "How it was built"; mistakes go under "What went wrong" without attributing them to the AI. Note real mistakes in PR descriptions. Use `.github/pull_request_template.md`.

## Constraints
- **Play money only.** The games here never involve real money, prizes or sales (crapless ADR 0003).
- This repo is public. No personal details about the people it's built for.
- Free tiers first. Nothing paid without Dan's go-ahead.
- Secrets never in the repo, logs or PR text.
- Never employer code, data or names beyond what's public.
- Target depth: tests and CI, ADRs, a measured performance note. (No deploy of its own; it ships inside the games.)
- Numbers in docs: honest estimates in words, never false precision.
- Check current library and tool docs (PyO3, maturin, wasm-bindgen, proptest and so on) before writing code. They are named from memory in the spec. Don't rely on memory.

## Invariants: never break these
1. **Pure:** no I/O, no clock, no randomness, no global state. The caller rolls the dice.
2. **Same answers:** for the same state and action the core gives byte-identical JSON to the oracle, or the difference is an ADR.
3. **No panics across the boundary:** bad input is a refusal, never a crash.
4. The crapless invariants hold through the core: the server decides; chips add up; each bet settles once; every bet pays what the rules say; one shooter.
