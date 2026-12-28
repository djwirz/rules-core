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

## Measured in slice 6

**The property file through the core.** About 5.5 minutes on an Intel Mac (a 1.4 GHz laptop),
about 1 minute on the GitHub runner. The earlier slice 5 estimate for the whole job in crapless
("about eight minutes") was made before it ran; the `core` job took about 1 minute 20 seconds in
CI: the whole suite with the property file, 1329 passed in about 61 seconds, then the
differential run, 162,445 comparisons, all identical.

**What the server pays for the core**, from crapless's own code on the same laptop (not on Render,
whose free instance has a fraction of a CPU, so expect worse):

| | Python engine | through the core |
|---|---|---|
| one call | about 23 microseconds | about 350 microseconds |
| replaying a room of about 2,000 actions on restart | about 46 ms | about 0.7 s (in a thread) |
| building one broadcast to six seats (about 20 `spot_options` each) | about 1.8 ms | about 15 ms (on the event loop) |

The core is not slower at the rules; the cost is writing the whole table as JSON for every call
and reading it back, which is the text boundary chosen on purpose (spec §5). For play this is
small, but the broadcast figure is the one to watch on Render, and it is not yet measured there.
If it shows, the remedy is fewer `spot_options` calls per view, not dropping the core.

## Measured in slice 8a

**The `.wasm` file** (`scripts/build_wasm.sh`, the default release profile, no `wasm-opt`), built
on the Intel Mac: about 400 KB raw, about 105 KB with gzip at its highest level and about 80 KB
with Brotli. The generated JavaScript beside it is about 10 KB before a bundler minifies it. What
a player downloads depends on how the server compresses it (measured in slice 8d, below). CI prints the
same three sizes for its own build.

## Measured in slice 8d

**A long room**, made by a script: four players, 10,000 actions (the server's cap), about 3,200
rolls.

- **The history message:** about 890 KB, about 50 KB with zlib and 35 KB with Brotli. Whether the
  live connection compresses it was not checked.
- **Replaying it in the page,** in desktop Chromium on a 1.4 GHz Intel laptop, the CPU slowed by
  the browser to stand in for something weaker. The page pauses every 250 actions, so it stays
  responsive. The message was put into the socket by the test, so no network time is in these.

| CPU | replay | from the tap to the first roll shown |
|---|---|---|
| as is | about 1 s | about 2 s |
| slowed four times | about 3.5 s | about 4.5 s |
| slowed six times | about 5 s | about 6 s |

Loading the core (from the same machine, so no download time) took under a tenth of a second.
About a tenth of a millisecond per action on the laptop is small for a few friends' tables, so no Web Worker, size
build profile or `wasm-opt` was added.

**The `.wasm` from the live site,** read on 2026-12-27 after the deploy: served as
`application/wasm` with Brotli, about 101 KB to download (about 400 KB when not compressed). Dan
tried Replay on a phone that day and it worked; nothing was timed there.

## Not measured yet

- On a real phone: the time to load the `.wasm` over its network, and to replay a long room. The
  page writes both timings to the browser console. A slowed desktop CPU is not a phone.
- On Render's free instance, the three timings above, and its CPU and build minutes. Its build does
  install the wheel: the live site has run on the core since 2026-12-21.
- Any delay seen on a phone. Tables have been played there and went well, but nothing was timed.

## Measured for craps many runs

`batch_json`, 1,000 runs of 200 throws each (about 200,000 throws; The 111 makes about a tenth fewer because some runs run short), default table, on the same Intel laptop (1.4 GHz i5), which was doing other work. The range is across the five strategies and a few repeats.

| | 1,000 runs |
|---|---|
| native (`cargo run --release -p craps --example time_batch`, one call) | about 1.3 to 3 s |
| WebAssembly in Node 22 (`node scripts/time_batch.mjs`, calls of 100 runs) | about 1 to 1.5 s |

- A chunk of 100 runs usually took about 0.1 to 0.15 s, now and then 0.3 s. A worker asking for 100 at a time can show progress and cancel.
- 10,000 runs in WebAssembly took about 10 to 16 s (measured once).
- `batch_summary_json` took under 10 ms for 1,000 runs and under 0.1 s for 10,000.
- A comparison plays both strategies, so it takes about twice as long.
- WebAssembly was the faster one here. The likely reason is the memory allocator, since every bet tried copies the table; this was not checked, and nothing was optimised.
- The craps `.wasm` grew from about 430 KB to about 580 KB raw, and from about 81 KB to about 101 KB with Brotli.

Not measured: any browser, any worker, and any phone. A phone is likely to be slower than these.
