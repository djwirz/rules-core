# 13. Craps dice come from ChaCha20, mapped to faces by us

Date: 2026-12-28
Status: Accepted

## Context
Craps ADR 0006 wants a seeded, named, documented generator in the core with our own mapping to 1 to 6. A run records its faces, but batches record only seeds, so the same seed has to keep giving the same dice. The core has no randomness of its own (invariant 1): a throw is a function of what the caller passes.

## Options considered
1. **ChaCha20** from RustCrypto's `chacha20` crate (0.10, its `rng` feature; the generator `rand` itself now builds on). A published standard with test vectors.
2. **`rand_chacha`:** the same algorithm behind another crate, with more built in than is used.
3. **A small generator written here** (PCG, xoshiro): no dependency, and a second thing to get right.
4. **`rand`'s own range sampling** for the faces: its output may change between versions.

## Decision
Option 1, with the mapping ours. The key is the seed text (1 to 32 printable ASCII characters) padded with zero bytes; the roll number is the stream; the keystream is read as little-endian 32-bit words from block 0; a word of 4294967292 or more is passed over; a face is `word % 6 + 1`; die 1 comes first.

## Why
Every step is written down, so any language can reproduce a throw. One stream per roll means roll 150 is read without the 149 before it.

## Consequences
- Tests pin the RFC 8439 zero-key output and the first throws of one seed, natively and in WebAssembly. The pinned faces were also reproduced by a separate, hand-written ChaCha20 when they were first recorded.
- A change to any step changes what old seeds mean and raises `RULES_VERSION`.
- The seed is not a secret and the dice are not fit for money, which this game never involves.
