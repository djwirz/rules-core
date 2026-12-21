# 4. Number bounds, JSON handling and reason texts

Date: 2026-12-21
Status: Accepted

## Context
Python integers have no bound and Rust's do (spec §7). Golden traces compare text exactly (spec §8), and `serde_json`'s defaults differ from Python's `json.dumps(sort_keys=True, ensure_ascii=True, separators=(",", ":"))`. Spec §14 also leaves open whether the core returns refusal sentences.

## Decision
1. **Integers.** Every integer on the boundary is an `i64` within ±(2^53 − 1); outside, `malformed`. Chip amounts and settings limits are at most 10^9, so `amount × numerator` (largest place pay 11/2) and a sum over every bet at a table fit in `i64`. All arithmetic is checked; an overflow that cannot be ruled out is `malformed`, never a wrap or a panic.
2. **Ratios** are exact `[n, d]` integer pairs. No floating point anywhere in the core.
3. **JSON.** Read with `serde_json`, with duplicate keys refused. Write with a small hand-written canonical writer in `crates/crapless` (sorted keys, no spaces, `\uXXXX` for non-ASCII with surrogate pairs, escapes as Python does). Chosen over configuring `serde_json` because its defaults differ in ways the golden traces would catch only after the fact. Revisit when a second game needs it (`core-common`).
4. **Reason texts.** The core returns the refusal sentence, byte-identical to the oracle's, so the server and a future page show the same words. Golden traces still compare `code`; slice 3 adds an exact-reason check on the refusals scenario.
5. **House-edge arithmetic** (an exact rational type or `i128` pairs) is decided in slice 4; it does not touch the boundary.

## Why
Bounds below 2^53 keep one text valid in Python, Rust and a browser. Checked arithmetic with a refusal keeps invariant 3 (no panic across the boundary). Owning the writer is a small amount of code for byte-exactness.

## Consequences
- Slice 3 writes the writer and reader with the tests spec §8 requires (non-ASCII and astral seat ids, duplicate keys).
- A settings value above 10^9 is refused as `malformed`, which the oracle accepts; this needs a crapless-side amendment together with spec §6's `bad_settings` change in slice 3. Until then the difference is documented here, as invariant 2 requires.
