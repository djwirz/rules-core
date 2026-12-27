# The core boundary

What the core offers a server. Moved from crapless when its Python engine was deleted (ADR 0008).

## The boundary
Pure functions. Text in, text out (JSON), so a native binding crosses once per call. A **state** is the canonical JSON of [events.md](events.md), settings included; an **action** is as in events.md.

| Function | Gives |
|---|---|
| `new_game_json(settings)` | a state |
| `apply_json(state, action)` | `{"ok": true, "state", "events"}`, or `{"ok": false, "code", "reason"}` |
| `spot_options_json(state, player, bet)` | `{"ok": true, "options": {amount, step, low, high, removable}}`, or a refusal |
| `smallest_bet_json(state, player)` | an integer |

- `code` is one of the codes in [spec §5](spec.md#5-the-boundary). `reason` is the sentence shown to a player; the core returns it (ADR 0004). Golden traces compare `code` only.
- An amount or die that is not an integer is **not a crash**: the core answers `bad_amount` or `bad_dice`.
- Input that is not a rule's business gets one of two more codes, which exist **only here** and are not a game's refusals ([ADR 0005](adr/0005-malformed-and-bad-settings.md)): `malformed` (not valid JSON, the wrong shape, an unknown, missing or repeated field, a number outside ±(2^53 − 1), chips above 10^9, a state that does not hang together) and, from `new_game_json` only, `bad_settings` (settings that break a limit `Settings` checks). `conformance/malformed.json` is the list of cases the core is held to. Only the code is compared.
- Settlements are not on the boundary. A caller rebuilds them from the `bet_settled` events.
