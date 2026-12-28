# 14. Craps many runs: the core plays chunks of seeds and sums them up

Date: 2026-12-28
Status: Accepted

## Context
The craps spec §6 asks for one strategy over many seeds (the middle result, the spread, how often it ran short, money bet, expected loss, sample curves) and two strategies on the same dice, run off the main thread with progress and cancel (§5). The core is pure and keeps no state between calls.

## Options considered
1. **The page loops over `decide`, `apply` and `throw_json`:** nothing new in the core, but every throw goes through several JSON calls.
2. **One call that plays everything and returns a summary:** no progress, no cancel.
3. **A call that plays a list of seeds and returns one record a run, and calls that sum the records up:** the caller chunks as it likes.
4. **A call that takes and returns a running summary:** percentiles need every value anyway.

For expected loss: a number with a fraction (the canonical writer has none), or whole millionths of a chip.

## Decision
Option 3 (`batch_json`, `batch_summary_json`, `compare_json`; [craps-boundary.md](../craps-boundary.md)). The caller gives the seeds. Expected loss is in millionths of a chip. The house edges are worked out by the core from the rules, and a Come or Don't come bet has one edge however it was decided.

## Why
Joining chunks is joining lists, so chunked and whole answers cannot differ. A comparison is two batches over the same seeds, because dice depend only on seed and roll number. Integers keep the boundary's JSON as it is.

A Come bet is decided once, before or after it has a number. Charging each decision the whole bet's edge is what "house edge per bet resolved" means; working out an edge from the numbered spot alone does not give it.

## Consequences
- The page at craps `fa90757` works out its own expected loss for one run (`web/src/engine/edge.ts`). It agrees with the core except on Come and Don't come bets with a number, where it gives the wrong edge (below zero for Don't come on 4). The page needs that fixed to show the same figure for a run as a batch does.
- Records go back through JSON to be summed, about 190 bytes a run.
- A change to how a run is played (`decide`, `observe`, dice, settlement) changes batch answers and raises `RULES_VERSION` as before.
