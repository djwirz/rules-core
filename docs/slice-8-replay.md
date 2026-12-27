# Slice 8: the core in the page, as a replay viewer

Status: Accepted in its PR · Date: 2026-12-27 · Owner: Dan

## 1. What it is
The crapless page runs the rules core as WebAssembly to replay a table's own hands. A player at a table opens **Replay** and steps through what has happened there since it started: each roll's dice, the point, every player's bets, what they won and lost, and their bankrolls.

Like the rest of this repo's work it is portfolio work: the game does not need it. It is the first use of the core in the browser, for something the page cannot do today.

Dan's choices (2026-12-27): the replay viewer only; it replays your table so far; it shows everyone's bet amounts. [spec.md](spec.md) §12 had named legal moves and bot seats as well. Legal moves in the page are not planned, because the server already sends every allowed amount (`spots`) and the page needs no rules to bet. Bot seats are wanted later, at the shared table and decided by the server, which needs no WebAssembly and gets its own spec.

## 2. Not in this slice
- Bots, or any change to how a bet or a roll is decided.
- Sharing, saving or exporting a replay; replays of other tables; a live replay that follows the table.
- Offline or solo play.
- The trace exporter and Rust property tests. They are still left for hardening.

## 3. The viewer
- **Replay** is offered to a seated player, with the other table actions (invite, pass, leave).
- It is a **snapshot**: the hands up to the moment it was opened. Opening it again fetches again. The table carries on underneath, and nothing in the viewer can change it.
- It steps **roll by roll**, forward and back, and can jump to the first or last. What was bet between two rolls is shown with the roll that followed. Bets made since the last roll are the final step.
- It is a panel that reuses the dice drawing (`web/src/table/Dice.tsx`), not a second felt. The felt is drawn from one player's view of a live table, which the server builds; the page would have to copy that logic to drive it.
- Players are named as the table names them now. Someone who has left is shown by their seat id ("Seat 3"), because the log holds no names.
- **Everyone's amounts are shown.** The live table shows others' bets without amounts (crapless spec §6). The replay does not, and crapless's spec says so in the same PR.
- **When it cannot replay** (§5, §6), it says so. It never shows a partial or guessed table.

## 4. The server still decides
The page only re-derives what the server has already decided. It rolls no dice and sends nothing but the request for the history.

1. `new_game_json(settings)` gives the opening state.
2. `apply_json(state, action)` for each action in order, keeping each state and its events.
3. The last state is compared **byte for byte** with the state text the server sent. Any difference, or any refusal along the way, means "can't replay".

There is no replay call in the core ([events.md](events.md), Replay): the caller loops. [core-boundary.md](core-boundary.md) does not change.

## 5. The history request (a crapless change, with its own ADR there)
A new request and answer on the socket the seat already holds, so no new way to prove who is asking:

| Direction | `type` | Fields |
|---|---|---|
| Client | `history` | `id` |
| Server | `history` | `id`, `rules_version`, `settings`, `actions` (in order), `state` (the canonical state text after the last one) |

- `settings`, each action and `state` are exactly the shapes of [events.md](events.md). An action holds a seat id, a bet, an amount, dice and a roll number.
- **Not sent:** tokens, the invite code, request ids, or any name.
- Answered to the seat that asked, only. The existing per-connection rate limit applies.
- **Protocol version 4**, so a page and server that differ are told to reload.
- **The server keeps the list in memory**, one entry for each accepted action that produced events, including those the server makes itself (passing the dice on, releasing a seat). On a restore it is filled from the actions replayed. So it works with or without a store, and asking costs no database read.
- **A cap.** Past a limit, around ten thousand actions to start, the list is dropped and the table answers that replay is no longer available. It is never truncated, since a log with no beginning cannot be replayed. The number is revisited once the message size is measured.
- Where the code goes: `Table._apply` and `Tables._rebuild` in `src/crapless/server/tables.py`, the models in `server/messages.py`, the client in `web/src/connection.ts`.

## 6. The binding and the package
- `bindings/wasm`: a crate using `wasm-bindgen`, exporting the same four text functions as the Python binding, under the same names. `crates/crapless` stays free of it.
- Built with `cargo build --target wasm32-unknown-unknown` and the `wasm-bindgen` CLI, `--target web`. The crate and the CLI are pinned to the same exact version. No `wasm-pack`: it would add a second tool to pin for one command.
- The output is packed as an npm-format tarball and attached to the GitHub Release ([ADR 0009](adr/0009-ship-wasm-as-a-release-package.md)). It is `crapless-core-<version>.tgz`. The release fails unless the tag, the wheel's version and the package's agree (`scripts/check_versions.sh`).
- The page takes the `.wasm` file's address with Vite's `?url` import and passes it to the generated init function. Both the JavaScript and the `.wasm` are loaded **only when Replay is first opened**, so sitting down costs nothing extra.
- A panic in WebAssembly is a trap, not a refusal ([ADR 0010](adr/0010-wasm-traps-are-not-caught.md)).

Read on 2026-12-27: the [wasm-bindgen releases](https://github.com/wasm-bindgen/wasm-bindgen/releases) (latest 0.2.131), its [deployment](https://wasm-bindgen.github.io/wasm-bindgen/reference/deployment.html), [CLI](https://wasm-bindgen.github.io/wasm-bindgen/reference/cli.html), [size](https://wasm-bindgen.github.io/wasm-bindgen/reference/optimize-size.html) and [catch-unwind](https://wasm-bindgen.github.io/wasm-bindgen/reference/catch-unwind.html) pages, and Vite's [WebAssembly](https://vite.dev/guide/features.html#webassembly) and [assets](https://vite.dev/guide/assets) pages.

**Those pages did not settle these, so slice 8a or 8d proves each by trying it.**

Tried in 8a:
- Vite 8 emits and serves the `.wasm` this way. A throwaway app on Vite 8.4.6 installed the packed tarball and imported the JavaScript and the `?url` address on a click: the build wrote one hashed `.wasm` file (not inlined), both loaded only after the click, `vite preview` served it as `application/wasm`, and a golden trace ran in the browser. `vite dev` ran it too.
- The CLI does **not** always refuse a mismatched crate version: 0.2.130 accepted this crate, built with 0.2.131, without a word, and its output happened to pass the tests. So `scripts/build_wasm.sh` compares the CLI's version with the crate's pin and stops if they differ.

Tried in 8d:
- `npm ci` (npm 10.9) refuses a tarball URL whose contents no longer match the lockfile's hash, with `EINTEGRITY`, when it has to fetch it. With the good copy already in its cache it installs that copy. So crapless needs no `SHA256SUMS` check of its own.
- Crapless's server sends `.wasm` as `application/wasm`; a server test and a browser test there hold it. The live host sends it too, with Brotli (checked after the merge, 2026-12-27).

## 7. Tests
- **rules-core CI:** the built package runs every golden trace and every case in `conformance/malformed.json` under Node, compared as the Rust runners compare them (traces byte for byte, malformed by code). This is what "same answers" means in the browser.
- **crapless server:** the history of a played table, replayed through the wheel, gives the state sent with it; it holds no token, code, request id or name; a restored table serves the same history; the cap is honoured.
- **crapless page:** unit tests for turning events into steps; a browser test that plays some hands, opens Replay and checks the steps against what was on screen.
- **By hand:** a phone, before the last PR merges.

## 8. To measure
In [performance.md](performance.md), with what was not measured. No speed claim is made for any of it.
- The `.wasm` size, raw and compressed.
- On a phone: time to load it, and to replay a long room. Every step writes and reads the whole state as JSON (the text boundary), so a long room is the case to watch.
- The history message's size for a long room.

Replay yields to the page between chunks of actions. A Web Worker, a size-optimised build profile or `wasm-opt` are added only if a measurement calls for one, and a build profile must not change the wheel's.

## 9. Slices (one pull request each)
| | Repo | What | Done when |
|---|---|---|---|
| 8a | rules-core | `bindings/wasm`, the Node conformance test, CI, size measured, a throwaway Vite build that loads the package | all traces and malformed cases pass in CI; Vite builds and runs it |
| 8b | rules-core | the release workflow builds the tarball and adds it to `SHA256SUMS` | Dan tags `v0.2.0` and the release holds the wheels and the package |
| 8c | crapless | the history request (protocol 4), its ADR, the wheel moved to `v0.2.0` | server tests pass; nothing to see yet |
| 8d | crapless | the viewer, the pinned package, the spec line about amounts, GIFs re-recorded as crapless's CLAUDE.md requires | the live site replays a table on Dan's phone |

If time runs short, 8b is a fair place to stop: the core runs in WebAssembly, held to the traces.
