# rules-core

One rules core in Rust for Dan's table games, to run in a Python server today and in the browser later. Crapless craps goes first, Chicago euchre second. Mostly not built yet: [docs/spec.md](docs/spec.md) says what will be.

This is deliberate, over-engineered portfolio work. The games do not need it; the point is a rules engine held to exactly the behaviour of a working one, by recorded traces and by the same tests, then swapped in. The decision is [crapless ADR 0011](https://github.com/djwirz/crapless/blob/main/docs/adr/0011-events-for-crapless.md).

**Status:** slice 4 of [docs/spec.md](docs/spec.md) §12. Built: the crapless rules in Rust (`new_game_json`, `apply_json`, `spot_options_json`, `smallest_bet_json`, events, canonical JSON), held to the 13 golden traces copied from crapless in `conformance/` (see its `PROVENANCE`), with fmt, clippy, tests, a WebAssembly build check and a throwaway Python wheel in CI. The boundary answers `malformed` and `bad_settings` for input that is not a rule's business, held to a shared list of cases (ADR 0005). Every bet's house edge is reproduced exactly from `apply` over all 36 dice, to the fractions crapless's own test uses. Not built: the real Python binding (slice 5), a Render build, and anything past crapless. Design in [docs/spec.md](docs/spec.md) and [docs/adr/](docs/adr/).
