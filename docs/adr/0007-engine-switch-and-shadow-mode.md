# 7. Crapless chooses its engine at start; shadow mode is how the core is trialled

Date: 2026-12-21
Status: Accepted. The rules-core side of crapless ADR 0018. Builds on ADR 0003 and ADR 0006; it changes neither.

## Context
Slice 6 (spec §12) has crapless's server call the binding. The core must go live without risk to players, with the Python engine still in the tree, and spec §13 requires that a server which cannot load its core refuses to start.

## Decision
As crapless ADR 0018, which has the detail. For this repo:
- **Switch.** `CRAPLESS_ENGINE` = `python` (default), `shadow` or `core`, read once at start. The default is `python` until the core has run clean; a later small pull request flips it.
- **Shadow mode** answers from the Python engine and compares the core's text with the oracle's on every call, counting and logging differences (no state, name, token or code in the log). It is the "rejected-differently report" that spec §12 asks for, which nothing produced before.
- **Refuse to start.** A bad value, a core that will not import, or one that does not answer a join at a new table stops the server, naming the platform (spec §13).
- **Pin.** The wheel is pinned in crapless's `uv.lock` by URL and SHA-256, for the three platforms the release builds. A bump is a new tag here and a reviewed change to the three URLs, `tests/core.lock` and `uv.lock` there.
- **Rollback** is the variable set back to `python`, until slice 7.

## Why
It gives a trial that cannot hurt a player, a way back that needs a restart and no deploy, and a record that can be searched.

## Consequences
- The core's own events are compared only in `shadow`; in `core` mode crapless derives the logged events again in Python.
- Render is not yet proved (spec §11): the first build with the pinned wheel is the test, and does not change behaviour.
- The cost per call and a broadcast's cost are in `docs/performance.md`; neither is measured on Render.
- Slice 6 is done only when the live site has run on the core for a while with no `store_errors` and no difference, and Dan has played a table on a phone. That has not happened.
