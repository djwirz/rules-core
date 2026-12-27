# Events

What an accepted action did, as the core derives it (`crates/crapless/src/events.rs`). Moved from crapless when its Python engine was deleted (ADR 0008); the decisions behind it are [crapless ADR 0011](https://github.com/djwirz/crapless/blob/main/docs/adr/0011-events-for-crapless.md). Crapless's server stores these events (its ADR 0012), so a change here can freeze old rooms.

An event here is the **core layer**: `type`, `v` and `data`. The room runtime wraps it with `envelope`, `id`, `room`, `seq`, `recorded_at` and `cause` (the action), which are not derived by the engine and not in this file.

## Rules
- `type` is `crapless.<name>`. `v` is 1 for every type; a change to a type's fields is a new `v`.
- Plain JSON only: integers, strings, booleans, `null`, lists, objects. No floats. A ratio is `[numerator, denominator]`.
- `seat` is the engine's opaque player id. A `bet` is `{"kind": ..., "number": ...}`, `kind` being `pass`, `pass_odds`, `come`, `come_odds` or `place`, and `number` an integer or `null`.
- A rejected action has no events. An accepted action that changes nothing (a repeated bet total, refill, pedantic switch or working switch) has none either. Every change has at least one event.
- **Order of events for one action:** the action's own events, then `point_changed`, then `shooter_changed`, each only if it changed.
- **Order of `bet_settled` within a roll:** by the seat's position at the table, then by spot: `pass`, `pass_odds`, `come`, `come_odds`, `place`, a spot with no number before one with a number, numbers ascending. The order bets were made in is not part of the contract.
- A Place bet taken down also stops working. That is not a separate event.
- Canonical text of any of these is `json.dumps(value, sort_keys=True, separators=(",", ":"))`.

## Events
| Type | Caused by | `data` |
|---|---|---|
| `table_opened` | opening the table (no action) | `settings`, `rules_version` (1) |
| `seat_joined` | `Join` | `seat`, `bankroll` (the starting bankroll) |
| `seat_left` | `Leave` | `seat`, `bankroll` (taken with them), `bets`: `[{bet, amount}]` taken down, in spot order |
| `bankroll_refilled` | `Refill`, if the bankroll rose | `seat`, `from`, `to` |
| `pedantic_set` | `SetPedantic`, if it changed | `seat`, `on` |
| `bet_set` | `SetBet`, if the total changed | `seat`, `bet`, `from`, `to` (0 is no bet) |
| `working_set` | `SetWorking`, if it changed | `seat`, `number`, `working` |
| `dice_rolled` | `Roll` | `seat`, `die1`, `die2`, `total`, `roll_number` (the number this roll had) |
| `bet_settled` | `Roll`, one per settlement | `seat`, `bet`, `outcome` (`win`, `lose`, `returned`, `moved`), `amount`, `paid`, `returned` |
| `point_changed` | any action that moved it | `from`, `to` (`null` is a come-out) |
| `shooter_changed` | `Join` of the first seat, `Leave` or `PassDice` by the shooter, a seven-out | `from`, `to` (`null` is no one) |

`settings` is `min_bet`, `pedantic_place_min`, `max_bet`, `odds_multiple`, `come_odds_on_come_out`, `starting_bankroll` and `place_pays`, an object from number (as text) to `[n, d]`.

A seven-out or a point made is read from `point_changed` and `shooter_changed` with the roll; there is no event for it. A Come bet moving to its number is a `bet_settled` with outcome `moved`, and the new bet is not an event of its own.

## Actions (`cause.type` and `cause.body`)
Each action is written as an object with a `type` and its fields: `join`, `leave`, `refill` (`player`); `set_pedantic` (`player`, `on`); `set_bet` (`player`, `bet`, `amount`, `roll_number`); `set_working` (`player`, `number`, `working`, `roll_number`); `pass_dice` (`player`, `roll_number`); `roll` (`player`, `die1`, `die2`, `roll_number`). In a state, bets and the working set are sorted as above.

## Replay
Applying the logged actions in order from a new table gives the state and the events again, after `table_opened`. The caller does this; the core has no replay call. A logged action the rules now refuse means the log no longer replays.

## Stored form
How a server keeps events (sequence numbers, ids, causes) is the server's: see crapless ADR 0012 and `src/crapless/server/store.py`.
