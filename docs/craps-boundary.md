# The craps boundary: what the page calls

The package is `craps-core`, built by `scripts/build_wasm.sh craps` from `bindings/craps-wasm` ([ADR 0012](adr/0012-craps-boundary-and-strategies.md)). Load it with its default export, `await init()`. Every function but `rules_version` takes JSON text and returns JSON text with `ok`. A refusal is `{"ok": false, "code", "reason"}`; `reason` is a sentence for a person. If a call throws, drop the instance (ADR 0010).

| Function | Returns, beside `ok` |
|---|---|
| `rules_version()` | the number for a saved run's `rules_version` |
| `new_table_json(settings)` | `state` |
| `apply_json(state, action)` | `state`, `settlements`, `roll` |
| `spot_options_json(state, player, bet)` | `options`: `amount`, `step`, `low`, `high`, `removable` |
| `start_json(strategy)` | `memory` |
| `observe_json(strategy, memory, roll)` | `memory` |
| `decide_json(strategy, state, player, memory)` | `actions`, `capped`, `short`, `stop` |
| `throw_json(seed, roll_number)` | `die1`, `die2` |

`player` and `seed` are plain text, not JSON. `strategy` is the text of a strategy file. `state`, `memory`, `roll`, `bet` and each action are the objects the core returned or that are described here, passed back with `JSON.stringify`.

## A game
```
state  = new_table_json("{}").state
state  = apply_json(state, {type:"join", player:"p"}).state
memory = start_json(strategy).memory          // only with a strategy

each roll:
  d = decide_json(strategy, state, "p", memory)
  if d.short or d.stop: pause and say why
  for step in d.actions: state = apply_json(state, step.action).state
  t = throw_json(seed, state.roll_number)     // the first roll is 0
  r = apply_json(state, {type:"roll", player:"p", die1:t.die1, die2:t.die2,
                         roll_number:state.roll_number})
  state  = r.state
  memory = observe_json(strategy, memory, r.roll).memory
```
Call `observe_json` after every roll, whoever placed the bets, so the counters stay true when a person takes over and hands back. To coach, show `d.actions` with each `why` and apply them only when accepted.

`throw_json` numbers throws by `roll_number`, which starts at 0 on a new table. A run that should replay on its own dice keeps the faces (craps ADR 0006).

## Settings
Any of these; `{}` is the default table. A state holds all of them.

`min_bet`, `max_bet`, `starting_bankroll`, `odds: {four_ten, five_nine, six_eight}`, `lay_multiple`, `field_pays: "las_vegas" | "pennsylvania"`, `barred: 2 | 12`, `place_on_come_out`, `come_odds_on_come_out`, `dont_come_odds_on_come_out`.

## State, bets, actions
```
state = {settings, seats:[{player, bankroll}], shooter, point, roll_number,
         bets:[{seat, bet, amount}]}
bet   = {kind, number}
```
`kind`: `pass`, `dont_pass`, `pass_odds`, `dont_pass_odds`, `come`, `dont_come`, `come_odds`, `dont_come_odds`, `place`, `field`. `number` is `null` for the line bets, their odds, the field, and a come or don't come bet still travelling.

Actions: `{type:"join"|"leave"|"refill", player}`, `{type:"set_bet", player, bet, amount, roll_number}` (the total wanted on the spot; 0 takes it down) and `{type:"roll", player, die1, die2, roll_number}`.

## What a roll returns
`settlements`: `{player, bet, outcome, amount, paid, returned}`, with `outcome` one of `win`, `lose`, `push`, `returned`, `moved`. `bet` and `amount` are as they stood when the dice landed. `paid` is the winnings; `returned` is stake coming back to the bankroll. A `moved` come or don't come bet goes to the roll's total. A pass bet taking the point is not a settlement: read `state.point`.

`roll`: `{die1, die2, total, point, seven_out}`, where `point` is the one the dice were thrown at. It is `null` for other actions.

## What `decide` returns
- `actions`: `{action, why, capped}` in the order to apply them. `capped` is the amount asked for if the table maximum cut it, else `null`.
- `capped`: `{bet, asked, amount}` for every spot the strategy wants more on than the table takes, on every roll it does, changed or not. The page shows it on the bet.
- `short`: `null`, or `{bet, needed, bankroll}`: the first bet that does not fit, the new money the whole set takes, and the bankroll. `actions` is then empty. `refill` tops up to the starting bankroll, which may still not be enough (The 111 at a high minimum).
- `stop`: `null`, or `{code, reason, bet, amount, why}`: a bet the rules refuse as things stand, with `actions` empty. The shipped strategies are tested not to give one from their own bets.

`decide` changes nothing: asking twice gives the same answer.
