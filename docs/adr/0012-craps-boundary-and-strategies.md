# 12. Craps decides strategies in the core, behind its own boundary and package

Date: 2026-12-28
Status: Accepted. Settles what ADR 0011 left to slice 1b.

## Context
The craps page holds no rules: strategies are data, and `observe` and `decide` are pure functions in the core, text in and text out (craps ADRs 0004 and 0005). The page is its only caller. The craps spec §4 and §5 say what happens to a bet over the table maximum and to a bankroll that runs short.

## Options considered
For shared JSON code:
1. **A small crate, `crates/core-common`**, with the reader, the canonical writer and the typed field readers.
2. **`craps` depends on `crapless`** for them: ties the two games together.
3. **A second copy.**

For a legal-bet check in `decide`:
1. **Try each change with `apply`** on a copy of the table.
2. **A second set of checks** in `decide`.

For the package:
1. **A second package, `craps-core`**, from `bindings/craps-wasm`, on the same GitHub Release as the others (ADR 0009).
2. **Both games in `crapless-core`:** the live crapless page would load craps and a dice generator it never uses.

## Decision
Option 1 in each case.

- `crapless` re-exports `core-common`'s `json`, so its paths and its traces are as before.
- The functions and shapes are [craps-boundary.md](../craps-boundary.md). Strategies are read strictly: an unknown field or word is refused.
- `decide` is all or nothing. A bankroll that does not cover the set gives `short` and no actions; a bet the rules refuse gives `stop` and no actions. It tells them apart by first trying the set with money no bankroll limits.
- The package carries the same version as the wheel and `crapless-core`, and `RULES_VERSION` says which rules a saved run was made under.

## Why
One place says what is legal, so a strategy cannot be allowed something a player is not. All or nothing means the table is never left half set for a roll that will not happen.

## Consequences
- A release now holds two WebAssembly packages. A tag for one game releases both.
- A new word in the strategy format needs a core release, and an older core refuses a strategy that uses it.
- Every call reads the strategy and the state from text again. That is simple, and slow next to the work done; see [craps.md](../craps.md). Many-run batches (craps slice 4) measure it first.
