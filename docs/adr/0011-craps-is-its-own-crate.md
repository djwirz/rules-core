# 11. Craps is its own crate

Date: 2026-12-28
Status: Accepted

## Context
The craps app ([djwirz/craps](https://github.com/djwirz/craps)) wants its rules here: its own ADR 0004 asks for that and leaves the shape to this repo. This repo's spec ruled out new games' rules (§2), which this ADR changes for craps. Craps and crapless share a shape (seats, a shooter, a point, bets settled by two dice) but not their rules: craps has 2, 3, 11 and 12 as line results and not as points, don't bets, a field, other odds limits and other table settings. Crapless is live, held to golden traces that must not change.

## Options considered
1. **A separate crate, `crates/craps`, sharing only small common parts.** Crapless stays untouched. Seats, chip accounting and settlement are written twice.
2. **A variant setting inside `crates/crapless`.** Less duplication. But every craps change edits the live game's settlement, its types gain bet kinds it must refuse, and its settings and canonical JSON would have to grow without changing a byte of the traces.

## Decision
Option 1. A game is a crate (spec §9), and craps is a game.

**Shared parts.** Nothing moves in slice 1a, whose Rust API needs none of crapless's code. The canonical JSON reader and writer are the first candidate: they move to a shared crate when craps gets its text boundary (slice 1b), in a change that leaves crapless's traces as they are. Settlement, settings and bet types stay per game.

**What decides craps's rules.** The craps spec §4, with [docs/craps.md](../craps.md) here for the points it leaves open. There is no older engine to compare with and there are no golden traces: the checks are exact house edges from `apply` over all 36 dice, property tests of the craps spec's invariants and a test of every bet against every total.

## Why
The risk of a variant falls on the one game people play, and what it would save is a few hundred lines.

## Consequences
- A fix to something both do, such as how a don't-less Come bet travels, is made twice.
- Craps's correctness rests on its own tests; a misread rule would pass them if it were misread in both places.
- The package a page loads for craps, and its release, are decided with slice 1b.
