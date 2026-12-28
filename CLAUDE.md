# rules-core: instructions for Claude

One rules core in Rust for Dan's card and dice games, with Python and WebAssembly bindings. Crapless is ported first, Chicago euchre second; regular craps was added on 2026-12-28 (ADR 0011). Dan chose this on 2026-12-20 as deliberate, over-engineered portfolio work (crapless ADR 0011), so "fun first" and "don't add a tool to show a skill" do not govern it. Use they/them for Dan.

## Status
Slices 1 to 8 of `docs/spec.md` §12 are done. `v0.1.0` was the first release (three wheels: macOS x86-64, macOS arm64, Linux x86-64, Python 3.14 abi3). Built: the crapless rules in Rust, the Python binding (`crapless_core`) and the golden-trace, house-edge and CI checks, and (slice 8a) the WebAssembly binding in `bindings/wasm`, held to the traces in CI; `scripts/build_wasm.sh` builds it, and (slice 8b) the release workflow packs it as `crapless-core-<version>.tgz` beside the wheels, from `v0.2.0` on. The live crapless site runs on the wheel and its Python engine is deleted (ADR 0008). In slices 8c and 8d crapless replays a table in the page with it (crapless ADRs 0021 and 0022), live since 2026-12-27 and tried by Dan on a phone. Craps slices 1a and 1b are built: `crates/craps` holds the rules, strategies, seeded dice and text boundary, and `bindings/craps-wasm` the `craps-core` package, not yet released (`docs/craps.md`, `docs/craps-boundary.md`). Not built: a release holding it, craps slice 2 and later, Chicago euchre. Read `docs/spec.md` first.

**Next:** a release for the craps page (a version bump and a tag) when Dan says. Quote no speed benefit for the core: see "Speed" in the README and `docs/performance.md`. Dan's call (2026-12-27): push to the final iteration and harden there.

## How we work
- Pull requests only. Never push to `main`. Merged PRs are the project's record. (The first commit, the scaffolding, was the one exception, because an empty repo has no `main` to branch from.)
- Spec first, then one thin slice per PR. Start each slice in plan mode.
- Every decision that would be expensive to reverse gets an ADR in `docs/adr/` (format: ADR 0001). Don't decide quietly in code. ADRs are `Accepted` in the PR that adds them; supersede, never rewrite.
- When the spec and the code disagree, stop and ask. If the decision changes, update the spec in the same PR.
- **The traces decide.** The golden traces and the spec in this repo say what the rules do; how a game plays is crapless's `docs/spec.md` §4. Craps has no traces: the craps repo's `docs/spec.md` §4 and §5 and `docs/craps.md` here say what it does, and its dice lists are checked.
- `strategies/` is copied from the craps repo (see its `PROVENANCE`): copy it again, never edit it here.
- Never edit `conformance/` by hand (see its `PROVENANCE`). A rule change needs a trace exporter written first (ADR 0008).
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
2. **Same answers:** for the same state and action the core gives byte-identical JSON to the golden traces; a change is a rules change and needs an ADR.
3. **No panics across the boundary:** bad input is a refusal, never a crash.
4. The crapless invariants hold through the core: the server decides; chips add up; each bet settles once; every bet pays what the rules say; one shooter.
5. The craps invariants (its spec §5) hold: chips add up; each bet settles at most once a roll; every bet pays what the rules and settings say; same inputs, same result; the dice never depend on the bets.
