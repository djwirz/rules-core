# The craps boundary: what the page calls

The package is `craps-core`, built by `scripts/build_wasm.sh craps` from `bindings/craps-wasm` ([ADR 0012](adr/0012-craps-boundary-and-strategies.md)). Load it with its default export, `await init()`. Every function but `rules_version` takes JSON text and returns JSON text with `ok`. A refusal is `{"ok": false, "code", "reason"}`; `reason` is a sentence for a person. If a call throws, drop the instance (ADR 0010).

| Function | Returns, beside `ok` |
|---|---|
| `rules_version()` | the number for a saved run's `rules_version` |
| `new_table_json(settings)` | `state` |
| `apply_json(state, action)` | `state`, `settlements`, `roll`, `commission` |
| `spot_options_json(state, player, bet)` | `options`: `amount`, `step`, `low`, `high`, `removable` |
| `expected_loss_json(settings, bet, amount)` | `expected_loss_micro` |
| `start_json(strategy)` | `memory` |
| `observe_json(strategy, memory, roll)` | `memory` |
| `decide_json(strategy, state, player, memory)` | `actions`, `capped`, `short`, `stop` |
| `throw_json(seed, roll_number)` | `die1`, `die2` |
| `batch_json(strategy, request)` | `runs` |
| `batch_summary_json(runs)` | `summary` |
| `compare_json(runs_a, runs_b)` | `a`, `b`, `difference`, `a_ahead`, `b_ahead`, `level` |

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

`min_bet`, `max_bet`, `starting_bankroll`, `odds: {four_ten, five_nine, six_eight}`, `lay_multiple`, `field_pays: "las_vegas" | "pennsylvania"`, `barred: 2 | 12`, `place_on_come_out`, `come_odds_on_come_out`, `dont_come_odds_on_come_out`, `commission: "on_bet" | "on_win"`, `hardways_on_come_out`.

`place_on_come_out` covers buy bets too, and `dont_come_odds_on_come_out` lay bets.

## State, bets, actions
```
state = {settings, seats:[{player, bankroll}], shooter, point, roll_number,
         bets:[{seat, bet, amount}]}
bet   = {kind, number}
```
`kind`: `pass`, `dont_pass`, `pass_odds`, `dont_pass_odds`, `come`, `dont_come`, `come_odds`, `dont_come_odds`, `place`, `field`, `buy`, `lay`, `hardway`, `any_seven`, `any_craps`, `two`, `three`, `eleven`, `twelve`. `number` is `null` for the line bets, their odds, the field, the one-roll bets, and a come or don't come bet still travelling.

Actions: `{type:"join"|"leave"|"refill", player}`, `{type:"set_bet", player, bet, amount, roll_number}` (the total wanted on the spot; 0 takes it down) and `{type:"roll", player, die1, die2, roll_number}`.

## What a roll returns
`settlements`: `{player, bet, outcome, amount, paid, returned, commission}`, with `outcome` one of `win`, `lose`, `push`, `returned`, `moved`. `bet` and `amount` are as they stood when the dice landed. `paid` is the winnings; `returned` is stake coming back to the bankroll; `commission` is what the house takes from it (a winning buy or lay bet, [ADR 0015](adr/0015-craps-commission.md)), so the bankroll gains `paid + returned - commission`. A `moved` come or don't come bet goes to the roll's total. A pass bet taking the point is not a settlement: read `state.point`.

`commission` beside `state` is what the action took in all: on placing a buy or lay bet, or from a roll's winners. `spot_options` allows for it in `high`.

`expected_loss_json` gives what `amount` on a spot is expected to lose each time it is decided, in millionths of a chip, commission included; `amount` is a number, and must be one the spot pays out evenly.

`roll`: `{die1, die2, total, point, seven_out}`, where `point` is the one the dice were thrown at. It is `null` for other actions.

## What `decide` returns
- `actions`: `{action, why, capped}` in the order to apply them. `capped` is the amount asked for if the table maximum cut it, else `null`.
- `capped`: `{bet, asked, amount}` for every spot the strategy wants more on than the table takes, on every roll it does, changed or not. The page shows it on the bet.
- `short`: `null`, or `{bet, needed, bankroll}`: the first bet that does not fit, the new money the whole set takes, and the bankroll. `actions` is then empty. `refill` tops up to the starting bankroll, which may still not be enough (The 111 at a high minimum).
- `stop`: `null`, or `{code, reason, bet, amount, why}`: a bet the rules refuse as things stand, with `actions` empty. The shipped strategies are tested not to give one from their own bets.

`decide` changes nothing: asking twice gives the same answer.

## Many runs
Added after `v0.3.0` ([ADR 0014](adr/0014-craps-many-runs.md)); the functions above are unchanged.

```
request = {settings:{}, rolls:200, seeds:["x-0","x-1"], curves:5}
```
All four are required. `rolls` is 1 to 10,000 throws a run, and one call takes at most 10,000 `seeds`, one run each. A seed is what `throw_json` takes. `curves` is how many of the first runs keep their bankroll curve.

A run is what "A game" above gives with that seed, ending early, before a throw, on `short` or `stop`. No refill is made. `runs` is in the order of the seeds:

`{seed, ended, rolls, start, end, high, low, total_bet, expected_loss_micro, capped, stop, curve}`

- `ended`: `rolls`, `short` (it ran short) or `stop` (the rules refused a bet; `stop` is their sentence, else `null`).
- `rolls`: throws made.
- `start`, `end`, `high`, `low`: chips, meaning the bankroll and what is on the table together.
- `total_bet`: the bets won or lost, added up. A push, a return and a move are not counted.
- `expected_loss_micro`: in **millionths of a chip**; divide by 1,000,000. Each bet in `total_bet` times its house edge. A Come or Don't come bet has one edge whether it was decided travelling or with a number. Odds have none.
- `capped`: the table maximum cut a bet at least once.
- `curve`: `null`, or chips at the start and after each throw.

**Chunks.** Ask for any number of seeds at a time, show progress between calls, stop asking to cancel, and join the `runs` lists. The joined list is what one call would give. The core does not choose seeds: keep them to repeat a batch.

`batch_summary_json` takes the joined list and returns `summary`: `runs`, `short`, `stopped`, `capped`, `ahead` (ended with more than it started with), and `end`, `total_bet` and `expected_loss_micro`, each `{min, p10, p25, median, p75, p90, max, total}`. A percentile is the nearest rank, so it is always one run's value (with an even count the median is the lower of the middle two). Divide `total` by `runs` for a mean.

**Comparing.** Call `batch_json` once per strategy with the **same request**: the same seeds are the same dice, roll for roll. `compare_json` takes the two lists and returns each one's summary (`a`, `b`; `total_bet` is the money each had at risk), `difference` (the spread of `a`'s `end` less `b`'s, seed by seed), and how many seeds each ended ahead on. It refuses lists whose seeds or starting chips differ; it cannot see the other settings or `rolls`, so those are the caller's to keep equal. A run that ran short stopped sooner, with less bet.
