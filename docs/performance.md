# Performance

What was measured, how, and what was not. Numbers are rough and from one laptop (an Intel Mac,
Python 3.15 locally, the wheel built in release mode). Nothing is optimised before it is
measured (spec §14), and nothing here is a benchmark to quote.

## Measured in slice 5

**One `apply_json` call.** Replaying the 11 steps of the `shooter-turn` golden trace many times,
timing the whole loop in Python, including the caller's own JSON encoding and decoding of each
step:

| | per call |
|---|---|
| the Python reference core (the oracle behind JSON) | about 460 microseconds |
| the native core through the wheel | about 180 microseconds |

The native call is a little under three times faster here, but most of what is left is the
caller's `json.dumps` and `json.loads`, not the rules. For a game that takes one action every
few seconds, either number is invisible. The reason to move to Rust is one set of rules for
every game and for the browser, not speed.

**The crapless suite through the core.** 1328 tests pass, 8 are skipped by design, the property
file deselected:

| | time |
|---|---|
| plain (the Python engine, no JSON) | about 40 seconds |
| through the native core | about 80 seconds |

Through the core the suite is slower, not faster. The adapter turns every call into JSON and
back, and the suite builds a great deal of state through it; the Rust side is a small part of
the total. This is the cost of the text boundary the spec chose on purpose (§5), paid by the
tests, not by a player.

**The wheel.** About 360 KB compressed for one platform (about 920 KB for the library inside).

## Not measured yet

- The property file through the core (run by hand; see the slice 5 pull request for its time).
- A restart replay of a long room (spec §14, item 3). Slice 6.
- The `.wasm` size and its load time on a phone. Slice 8.
- Anything on Render. The free tier's build limits for the wheel path are not confirmed.
