# rules-core

One rules core in Rust for Dan's table games, to run in a Python server today and in the browser later. Crapless craps goes first, Chicago euchre second. Not built yet: [docs/spec.md](docs/spec.md) says what will be.

This is deliberate, over-engineered portfolio work. The games do not need it; the point is a rules engine held to exactly the behaviour of a working one, by recorded traces and by the same tests, then swapped in. The decision is [crapless ADR 0011](https://github.com/djwirz/crapless/blob/main/docs/adr/0011-events-for-crapless.md).

**Status:** spec stage. Design in [docs/spec.md](docs/spec.md) and [docs/adr/](docs/adr/).
