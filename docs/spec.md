# rules-core: spec

Status: Accepted in PR #1, updated by each slice · Date: 2026-12-21 · Owner: Dan

## 1. Problem
Dan's table games (crapless craps now, Chicago euchre next) each have a working rules engine in Python. Dan chose, on 2026-12-20, as deliberate and over-engineered portfolio work, to write one rules core in Rust instead, with a Python binding for the servers and WebAssembly for the browser later, so there is one backend for the rules (crapless ADR 0011). The games do not need this. The work is judged on how well the port is held to the engine it replaces.

## 2. Non-goals
- Anything the games need and the Python engines already do. No new crapless rules or bets. Another game's rules come here only with their own spec and an ADR: craps has them ([ADR 0011](adr/0011-craps-is-its-own-crate.md)); euchre's are euchre's to specify (§14).
- Speed for its own sake. Nothing is optimised ahead of a measurement (§10).
- A network service, a database or a UI. The core is a library.
- Real money, prizes or sales, ever (crapless ADR 0003).
- Native iOS or Android apps. Named in ADR 0011 as a later possibility; not planned.
- A public crate or package for other people. It may be published to install it (§11); that is not a product.

## 3. Appetite
- **Time:** several sessions over a few weeks. Each slice (§12) is a fair place to stop.
- **Money:** free tiers only. Rust, maturin, GitHub Actions and the crates used are free.
- **If time runs short, cut in this order:** WebAssembly (slice 8), the native-Rust property tests (slice 4b), the performance write-up's longer runs. **Never cut:** the golden traces passing exactly, and the crapless test suite passing through the binding.

## 4. Scope: what the core is
The core is crapless craps's rules engine, ported: the pure function `apply` over an immutable table, `spot_options` and `smallest_bet`, the event derivation, and the canonical JSON in and out. Everything that is today `src/crapless/engine/` in the crapless repo at commit `d7c5847` (about 1,300 lines of Python: model, settings, actions, apply, settle, spots, events, canonical).

**What decides the rules.** The golden traces in `conformance/` and this spec. How a game plays is crapless's `docs/spec.md` §4. The Python engine was the oracle for the port and was deleted in slice 7 (ADR 0008); where this spec says "oracle" below, it means that engine.

**Not in the core** (it stays in each game's server, Python): the per-seat `view` (what a seat is shown), the "can I roll, pass or refill" answers, request-id de-duplication, timers and the shooter-away rules, who is connected, display names and colours, tokens, the store and the log. ADR 0011 may later move some of these (`view`, `legal`) into the core with euchre, where hidden hands make `view` real; that is a later ADR (§14).

**Craps** (regular craps, added by ADR 0011) is a second set of rules in its own crate. What it does is the craps repo's `docs/spec.md` §4, with [craps.md](craps.md) for what that leaves open. The sections below are about crapless unless they say otherwise; craps has its own boundary, [craps-boundary.md](craps-boundary.md).

## 5. The boundary
Four pure functions. Text in, text out (JSON), so a binding crosses once per call. The contract is [core-boundary.md](core-boundary.md); a change to it is an ADR here.

| Function | Gives |
|---|---|
| `new_game_json(settings)` | a state |
| `apply_json(state, action)` | `{"ok": true, "state", "events"}` or `{"ok": false, "code", "reason"}` |
| `spot_options_json(state, player, bet)` | `{"ok": true, "options": {amount, step, low, high, removable}}` or a refusal |
| `smallest_bet_json(state, player)` | an integer |

- **State, action, settings, event shapes:** as in [events.md](events.md). Eight actions (`join`, `leave`, `refill`, `set_pedantic`, `set_bet`, `set_working`, `pass_dice`, `roll`), eleven event types, `rules_version` 1. The golden traces fix the shapes.
- **Refusals** carry a `code` (one of fifteen: `not_seated`, `already_seated`, `stale_roll`, `not_shooter`, `no_one_to_pass_to`, `shooter_needs_pass_bet`, `bad_dice`, `bad_amount`, `not_now`, `locked`, `no_flat_bet`, `uneven_amount`, `below_minimum`, `above_maximum`, `not_enough_chips`) and a `reason`, the sentence shown to a player (crapless ADR 0008).
- **Not a crash:** an amount or die that is not an integer (`5.0`, `"5"`, `true`, `null`) is `bad_amount` or `bad_dice`. A state or action that is not well formed (missing field, unknown field, unknown type) is a different case, §6.
- **Settlements** are not on the boundary. A caller rebuilds them from the `bet_settled` events.
- **Pure and total.** Same text in, same text out, always. No clock, no randomness, no global state, no I/O. The dice come in inside a `roll`.

## 6. Malformed input
The Python engine trusts its callers: a state that does not parse or a settings object that breaks a limit raises in Python. A Rust core cannot raise across the boundary, and a panic must never reach a caller (CLAUDE.md invariant 3). So the core defines, and the reference core and the binding both follow:

`{"ok": false, "code": "malformed", "reason": <text>}` for input that is not valid JSON, is not an object of the right shape, has an unknown or missing field, or holds a number outside §7. And `{"ok": false, "code": "bad_settings", "reason": <text>}` from `new_game_json` for settings that break the limits the Python `Settings` checks (`1 <= min_bet <= max_bet`; `1 <= pedantic_place_min <= min_bet`; `odds_multiple >= 0`; `starting_bankroll >= 1`; all ten place pays present and positive; the first allowed Place multiple fits under `max_bet`).

These two codes are new: the boundary had fifteen. Adding them was an **amendment to the boundary**, taken in slice 3b (§12) as ADR 0005 here and crapless ADR 0016, which makes the reference core return them too, so the suites stay one. They exist at the boundary only, not in crapless's `Rejection`. A shared list, `conformance/malformed.json`, holds both cores to the same answers. Golden traces compare only the fifteen.

## 7. Numbers
Python integers have no bound; Rust's do. So the core states one.
- **Every integer on the boundary is an `i64` and must also lie within ±(2^53 − 1)** (JavaScript's safe range, so the same text works in the browser). Outside it, `malformed`.
- **Settings limits are far smaller in practice.** Recommended further bound, to be fixed in ADR 0004 (§12): chips amounts and limits at most 10^9, so that `amount × numerator` for the largest place pay (11/2) and a sum of every bet at a table cannot overflow `i64`. The core uses checked arithmetic everywhere and treats an overflow it cannot prove away as `malformed`, never wraps, never panics.
- **Ratios are exact.** Place pays and true odds are `[n, d]` pairs; the core never uses floating point (crapless ADR 0006: nothing is rounded).
- **The house-edge file** solves each bet's edge with exact fractions. In Rust it uses an exact rational type or `i128` pairs; the choice is in slice 4 and does not touch the boundary.

## 8. Canonical JSON, byte for byte
Golden traces compare exactly, so the output text is fixed, not just its meaning. The rules, from `canonical_json` in the oracle:
- Object keys sorted; no spaces (separators `,` and `:`).
- Integers only, no `.0`, no exponent, no `+`. A negative zero cannot occur.
- **Non-ASCII is escaped as `\uXXXX`** (Python's `ensure_ascii=True`), with characters above U+FFFF as surrogate pairs. Seat ids are opaque caller strings, so this matters: a test with a non-ASCII and an astral-plane seat id is required.
- Lowercase hex in escapes; `"`, `\`, and control characters escaped as Python does (`\n`, `\r`, `\t`, `\b`, `\f`, `\u00XX` for the rest); `/` is not escaped; U+007F **is** escaped, as `\u007f` (the oracle's `ensure_ascii` escapes everything outside space to `~`; this line said otherwise until slice 3 checked it against Python).
- Arrays in the order the contract gives: `bets` by seat position then spot order, `working` by seat position then number, `bet_settled` events by seat position then spot, `seats` in seat order.
- Parsing accepts any JSON a Python `json.loads` accepts for these shapes, and refuses duplicate keys (a duplicate is `malformed`; Python would silently keep the last, so a test pins this).

## 9. Layout (Cargo workspace)
```
rules-core/
  Cargo.toml            workspace; rust-toolchain.toml pins the toolchain
  crates/
    crapless/           the game's core: pure Rust, #![forbid(unsafe_code)], no I/O
    craps/              regular craps, the same rules of purity (ADR 0011)
    core-common/        the JSON reader, canonical writer and field readers both use (ADR 0012)
  bindings/
    python/             PyO3 + maturin; importable module `crapless_core` (four functions)
    wasm/               wasm-bindgen; the same four functions (slice 8a)
    craps-wasm/         wasm-bindgen; the craps package (ADR 0012)
  conformance/          the golden traces; never edited by hand
    scenarios/ traces/ PROVENANCE
  docs/ spec.md adr/ case-study.md (later) performance.md (later)
  scripts/
```
- The crate has no dependencies beyond a JSON reader and writer. Hand-writing the canonical writer is expected (§8's rules are not serde_json's defaults); the reader may be `serde_json`. Chosen in slice 3.
- A game is a crate. Euchre becomes `crates/euchre/` and a binding module `euchre_core`, in this repo, sharing `core-common`. Whether it stays in one repo is revisited then.
- The module a game loads is named for the game (`crapless_core`).

## 10. Testing: the contract is the suite
This section is how the port was proved. Since slice 7 the differential run is gone; the golden traces and malformed list run here, and crapless's rules, house-edge and property tests run against the released wheel.

The oracle's tests are the conformance suite; this repo runs them rather than rewriting them.

1. **Golden traces, in Rust (`cargo test`).** `conformance/` holds the 13 scenarios and traces from crapless (about 264 KB). A Rust runner builds the table, applies each action, and compares `result`, `code`, `events` and `state` with the trace **exactly**, text for text. A test fails if the set stops covering every `Rejection` code, event type, settlement outcome and bet kind, as crapless's does.
2. **The crapless suite through the binding.** From slice 5, a crapless CI job builds the wheel and runs `CRAPLESS_CORE=crapless_core uv run pytest`: the exact house-edge file, the Hypothesis property machine (chips add up, settled once, one shooter, repeat is a no-op, offered equals accepted), the server tests and the golden traces. This is the main route. `tests/test_core_adapter.py` already requires straight and through-the-core agreement step by step.
3. **Differential run.** A script runs the Python oracle and the Rust core side by side on the same random action sequences and compares every output text. Run in CI for a fixed number of seeds, and by hand for longer.
4. **Rust property tests (slice 4b, cuttable).** The same invariants again with a Rust property-testing crate. (`proptest` is the likely one, named from memory; check current docs.)
5. **Malformed input.** A fuzz-style test feeds the boundary garbage (truncated JSON, wrong types, huge numbers, unicode seat ids, duplicate keys) and requires `malformed`, never a panic. `cargo-fuzz` is optional and cuttable.
6. **Traces are regenerated in crapless, not here,** until the Python engine is deleted (`scripts/golden_export.py` is the exporter). A script here, `scripts/sync_conformance.sh`, copies the files from a crapless checkout, writes `PROVENANCE` (crapless commit, file hashes) and fails CI if the files differ from it. After slice 7 this repo owns them, regenerated from the Rust core by an exporter written then, and the final Python traces are committed before the deletion.

## 11. Shipping to the server (decided in ADR 0003; the Render step is not yet proven)
Crapless's Render build today is `uv sync --locked --no-dev`, with no Rust. The binding is a compiled extension, so it must reach Render somehow. **Unverified, to settle in slice 2 (an ADR) by reading current Render and maturin docs, not from memory:**

| Option | What it takes | Concern |
|---|---|---|
| A. Prebuilt wheel from GitHub Releases, pinned in crapless's `uv.lock` | CI builds a `manylinux` wheel for Render's platform | simple at deploy; a release step to maintain |
| B. Wheel from PyPI | publish under a free name | public package; name clash; more ceremony |
| C. Build on Render from git | Rust toolchain at build time | may not exist on the free native Python runtime; slow builds |
| D. Docker deploy on Render | a Dockerfile building both | different from today's deploy; check it is still free |

Also open: the platforms to build (Linux x86-64 for Render; Dan's laptop, macOS Intel today, Apple silicon later; GitHub's runners), whether to use the stable-ABI wheel (`abi3`) so one wheel serves several Python versions (crapless is on 3.14), and whether the free-threaded build matters (probably not). The server must never run without a core: if the binding cannot import, the process fails to start, loudly.

## 12. Slices (one pull request each)
Slices 1–2 are in this repo, 3–4 mostly here, 5–7 touch both repos, 8 is later. Each says what done is.

0. **Scaffold (done, direct to `main`).** Repo, CLAUDE.md, licence, PR template, CI with secret scanning, ADR 0001. The one commit that could not be a PR.
1. **This spec, and ADR 0002** (the decision to keep the core in its own repo, crapless first, the oracle rule). Done when merged. Includes a README that says what is and is not built.
2. **Tooling and shipping.** Install the Rust toolchain on Dan's machine (Dan's OK; rustup), read current docs for PyO3, maturin, `abi3`, and Render's Python/Docker build, then decide §11 and the crate list in **ADR 0003**, and number bounds (§7) and the JSON writer choice in **ADR 0004**. A hello-world binding that imports from Python and builds a wheel in CI proves the path, including to a Render preview if free. Done when a throwaway `crapless_core.new_game_json` loads in crapless's test run and in a Render build.
3. **The crate, golden traces first (done).** Model, settings, actions, canonical JSON (§8), `new_game`, `apply`, settlement and events in `crates/crapless`; `conformance/` vendored with the sync script; the Rust golden runner and coverage test; the malformed/`bad_settings` amendment (§6) with its small crapless PR. Done when all 13 traces pass `cargo test`, `fmt`, `clippy -D warnings` are in CI. Taken in two parts: 3 ported the rules with the fifteen existing codes, and **3b** was the `malformed`/`bad_settings` amendment (ADR 0005 here, crapless ADR 0016, a re-sync of `conformance/`).
4. **`spot_options`, `smallest_bet` and the house edge (done; 4b cut).** Done when a Rust test reproduces every bet's exact edge from `apply` over all 36 dice, to the same fractions as the Python file. 4b (cuttable): the Rust property tests. Cut: the offered-equals-accepted invariant is walked over the golden scenarios instead, and the Hypothesis machine runs through the binding in slice 5.
5. **The Python binding (rules-core half done: binding, wheel, release workflow; crapless's CI job and the differential run follow the first release).** `bindings/python`, the wheel in CI, and in crapless a CI job that runs the whole suite with `CRAPLESS_CORE=crapless_core`, property file included (by hand if too slow for CI; the reference core took about nine times longer through JSON, a native core is unmeasured). Done when the whole crapless suite passes through it and the differential run agrees.
6. **Crapless uses it (done 2026-12-27; crapless ADR 0018 and 0019).** The server calls the binding in place of the Python engine, behind an environment switch that defaults to the core once proven; the Python engine still in the tree. Done when the live site runs on the core for a while with no `store_errors` and no rejected-differently report, and Dan has played a table on a phone. Met thinly: the site has run on the core since 2026-12-21, a week of its logs showed no `store_error` or server error, and the difference report is the shadow trial's, since `core` mode compares nothing. A phone table was played on 2026-12-27, but there was little play overall (crapless ADR 0019 has the counts).
7. **Delete the Python engine (done 2026-12-27; ADR 0008, crapless ADR 0020).** The only step with no switch back. The final golden traces, `core-boundary.md` and `events.md` are here; the exporter and the differential run are gone. Done when crapless runs on the core only and its suite still passes.
8. **WebAssembly in the page: a replay viewer** (roadmap step 6). Specified in [slice-8-replay.md](slice-8-replay.md), taken as 8a to 8d, with ADR 0009 (how the package ships) and ADR 0010 (panics). Legal moves in the page, also named in the roadmap, are not planned: the server already sends every allowed amount. The crate must already build for `wasm32-unknown-unknown` with `std` only (checked in CI from slice 3 so it does not rot).
9. **Euchre** (its spec and ADRs, in its own repo first). It decides the shared envelope's second user, `view`, and whether this repo holds both games.

10. **Craps** (the craps spec §9, slice 1; [ADR 0011](adr/0011-craps-is-its-own-crate.md)). **1a (done):** `crates/craps` with pass, don't pass, come, don't come, odds, place and field; done when every bet's exact edge comes out of `apply` and property tests hold that spec's invariants. **1b (built, not released):** strategies, `observe` and `decide`, seeded dice, a text boundary and the `craps-core` package ([ADR 0012](adr/0012-craps-boundary-and-strategies.md), [ADR 0013](adr/0013-craps-dice-chacha20.md)); done when every dice list in `strategies/` plays out natively and in WebAssembly. The release is Dan's tag. **Many runs and comparing (built, not released):** the core part of the craps spec's slice 4 ([ADR 0014](adr/0014-craps-many-runs.md)).

**Later, not numbered:** bot seats at the shared table, decided by the server, with their own spec. They need no WebAssembly.

## 13. Invariants and failure modes
The crapless invariants (spec §5 there) must hold **through the core**: the server decides; chips add up; each bet settles at most once; every bet pays what the rules table says; one shooter. The core adds:
- **Same answers.** For every state and action in the conformance set, the core's text equals the trace's. A change is a rules change: an ADR, new traces, and `rules_version` if old logs would replay differently.
- **No panic escapes.** `#![forbid(unsafe_code)]` in the core crate; the binding may need `unsafe` only through PyO3's macros; a `catch_unwind` at the boundary turns a stray panic into `malformed` and a log line, as a last line of defence, not the plan.
- **Failure modes.** The binding fails to import at startup → the server refuses to start. A core change that alters old rooms → crapless checks events at restart (its ADR 0012) and freezes a room that does not replay to its own events; a rules change that alters outcomes raises `RULES_VERSION`. A wheel built for the wrong platform → the import error names it.
- **Rollback.** The previous crapless deploy. There has been no engine switch since slice 7 (ADR 0008).

## 14. Open points
- **Reason texts.** Does the core return the sentence (the boundary assumes yes) or only the code, with the server mapping codes to text? Recommendation: the core returns it, byte-identical to the oracle's, so the Python server and a future page show the same words; golden traces still compare only `code`, so the suite adds an exact-reason check on the refusals scenario. Decided in ADR 0004: the core returns the sentence. Euchre's reasons would then also live here.
- **`view` and `legal`.** Barely testable with crapless (no hidden information). Moving them into the core is a real change to the server; left for euchre.
- **Where euchre's core lives.** One workspace, or a second repo sharing a `core-common` crate. Decided when euchre starts; nothing here blocks either.
- **Rust property-test and fuzz tooling, PyO3 and wasm-bindgen specifics.** Named from memory; check current docs first (§11, slice 2). Read for wasm-bindgen on 2026-12-27 ([slice-8-replay.md](slice-8-replay.md) §6).
- **Render details.** Free-tier build time and size limits for a Rust build, whether Docker is free there, whether a deploy briefly runs two instances. Not confirmed.
- **Name.** `rules-core` was chosen because it is meant to hold two games. If euchre ends up elsewhere the name is only a name.
- **Performance** (honest estimates in words; nothing measured yet). To measure, in this order and write up whatever is found, limits and failures included, in `docs/performance.md`:
  1. The cost of one `apply_json` through the binding against the Python engine and against the reference core (JSON crossing).
  2. The time of the crapless suite through the core, house-edge and property files separately.
  3. A restart replay of a long room (crapless's replay runs on the event loop today; ADR 0015).
  4. The wheel size, and later the `.wasm` size and its load time on a phone.
  Nothing is optimised before it is measured.

## 15. Acceptance criteria (the core is "done")
- All 13 conformance traces pass in Rust, and the crapless suite, property file included, passes through the binding.
- The live crapless site runs on the core, and the Python engine is deleted.
- CI in this repo runs `cargo fmt --check`, `clippy -D warnings`, `cargo test`, the wheel build and gitleaks, all pinned by SHA like the other repos.
- ADRs for each expensive-to-reverse choice; a case study in `docs/case-study.md` with "How it was built" (Claude Code, once, briefly) and "What went wrong"; `docs/performance.md` with what was measured and what was not.
