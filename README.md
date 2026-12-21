# rules-core

One rules core in Rust for Dan's table games, to run in a Python server today and in the browser later. Crapless craps goes first, Chicago euchre second. Mostly not built yet: [docs/spec.md](docs/spec.md) says what will be.

This is deliberate, over-engineered portfolio work. The games do not need it; the point is a rules engine held to exactly the behaviour of a working one, by recorded traces and by the same tests, then swapped in. The decision is [crapless ADR 0011](https://github.com/djwirz/crapless/blob/main/docs/adr/0011-events-for-crapless.md).

**Status:** slice 3 of [docs/spec.md](docs/spec.md) §12. Built: the crapless rules in Rust (`new_game_json`, `apply_json`, events, canonical JSON), held to the 13 golden traces copied from crapless in `conformance/` (see its `PROVENANCE`), with fmt, clippy, tests, a WebAssembly build check and a throwaway Python wheel in CI. Not built: `spot_options` and `smallest_bet` and the house edge (slice 4), the real Python binding (slice 5), the `malformed` and `bad_settings` amendment to the boundary (slice 3b), a Render build, and anything past crapless. Design in [docs/spec.md](docs/spec.md) and [docs/adr/](docs/adr/).
