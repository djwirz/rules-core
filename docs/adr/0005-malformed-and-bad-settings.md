# 5. The boundary has two more codes: `malformed` and `bad_settings`

Date: 2026-12-21
Status: Accepted. Builds on ADR 0004 and ADR 0002 (a change to the boundary is an ADR in both repos). The same decision is crapless ADR 0016, merged first; `conformance/` was re-synced from crapless `43aa50d`.

## Context
The Python engine raises on input it does not like; a Rust core behind a JSON boundary must answer, never panic (invariant 3). Slice 3 returned `malformed` for everything of that kind, settings included, until the amendment spec §6 describes was agreed in both repos.

## Decision
As crapless ADR 0016, which has the full list. In this core:
- `malformed` for input that is not valid JSON, the wrong shape, an unknown, missing or repeated field, a wrong type, an integer outside ±(2^53 − 1), chips above 10^9, a place pay with denominator 0, an overflow, or a state that does not hang together (a bet, working entry or shooter for a player with no seat, two seats for one player, a point that is not on the dice, a bet that cannot exist). A state whose embedded settings break a limit is `malformed`.
- `bad_settings`, from `new_game_json` only, for settings that are well formed and within bounds but break a limit the oracle's `Settings` checks. **Bounds are checked first**, so settings that break both are `malformed`.
- The reason is a sentence and is not compared between cores; only the code is.
- `conformance/malformed.json` is held to exactly: 65 cases, each built from a base text and edits, run by `crates/crapless/tests/malformed.rs`.

## Why
The traces cannot hold the core to behaviour the Python engine does not have; a shared list of inputs can. Checking bounds before limits makes the answer independent of which limit a caller broke first.

## Consequences
- Differences from the oracle that remain, none reachable by a producer of canonical JSON: `-0` is read as a float (Python reads 0); an integer beyond 2^64 is read as a float, so as a bet amount it is `bad_amount` here and `malformed` in the reference core; lone surrogates are refused (Python accepts them).
- `spot_options_json` and `smallest_bet_json` read strictly too; their own refusal cases come with slice 4.
- The unit tests of the boundary (`crates/crapless/tests/boundary.rs`) stay as the Rust-only checks; the list is the shared contract.
