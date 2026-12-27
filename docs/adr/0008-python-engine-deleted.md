# 8. The Python engine is deleted; this repo owns the contract

Date: 2026-12-27
Status: Accepted. Slice 7 of the spec. Ends the oracle rule of ADR 0002 and the switch of ADR 0007.

## Context
Slice 6 put crapless's live site on the core. The spec had slice 7 wait until the core had run in production for a while. It had run for six days with very little play.

## Options considered
1. **Wait for more play.** Keeps a way back by one setting. The games are played rarely, so the evidence would grow slowly.
2. **Delete now** and harden once the planned slices are built.

## Decision
Option 2, Dan's call: the user base is small enough that interim parity is not worth holding work for.

- The golden traces in `conformance/` and the spec here decide what the rules do. How a game plays is still crapless's `docs/spec.md` §4.
- The traces are the last ones the Python engine wrote (`conformance/PROVENANCE` records the commit). Nobody edits them by hand.
- `docs/core-boundary.md` and `docs/events.md` live here.
- No trace exporter yet. The first rule change writes one.

## Why
The traces, the malformed-input list and crapless's rules, house-edge and property tests all still check the core without the Python engine.

## Consequences
- There is no switch back. Going back means redeploying an older crapless commit; the engine is in its git history.
- A wrong answer the traces and tests do not cover is now the rule until someone notices it.
- Until the exporter exists, a rule change cannot update the traces.
