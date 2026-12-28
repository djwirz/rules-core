# Craps in the core

What the bets do is the craps repo's [`docs/spec.md`](https://github.com/djwirz/craps/blob/main/docs/spec.md) §4 ([ADR 0011](adr/0011-craps-is-its-own-crate.md)). The code is `crates/craps`, pure: `apply` and `spot_options`, strategies (`observe` and `decide`), seeded dice ([ADR 0013](adr/0013-craps-dice-chacha20.md)), many runs and comparing ([ADR 0014](adr/0014-craps-many-runs.md)), and the text boundary the page calls ([craps-boundary.md](craps-boundary.md)).

**Built (slices 1a, 1b and 5):** Pass, Don't pass, Come, Don't come, odds taken and laid, Place, Field, Buy, Lay, hardways, any seven, any craps, 2, 3, 11, 12; several seats; the table settings those bets need; the five strategies' dice lists (`strategies/`), played natively and in the WebAssembly package. The core part of the craps spec's slice 4 (many runs and comparing) is built and not yet released. **Not built:** horn, C&E and hop bets, which the spec does not list.

## Where that spec is silent or unclear, as built
Each of these is a choice made here, open to change.

- A barred total pushes a don't bet: it stays up, and the roll reports a `push`.
- "Can be taken down or reduced, but not added to" applies once a don't bet has a number. A Don't pass on the come-out, and a Don't come still travelling, can be changed freely.
- Taking a don't bet down returns its laid odds with it. Reducing it is refused if what stays could not carry the odds already laid, or is under the table minimum.
- Don't pass is made only on the come-out, and Don't come only when there is a point.
- The Field takes the table minimum and maximum.
- "Place bets on a come-out: off" is a table setting. A player has no switch to turn one bet on, as crapless has.
- Come odds that are off on a come-out can still be changed then.
- No shooter line bet is needed to roll (the spec says so for solo play; shared tables will need it).
- A seven-out passes the dice to the next seat. There is no action to pass them by choice.
- Refill tops a bankroll up to the starting bankroll and never lowers it.
- Buy and lay take 4, 5, 6, 8, 9 and 10, and the table minimum and maximum on the bet itself (not on what a lay would win).
- A winning buy or lay bet stays up, like a Place bet. Commission: [ADR 0015](adr/0015-craps-commission.md).
- Hardways and one-roll bets: [ADR 0016](adr/0016-craps-middle-bets.md).
- No shipped strategy makes a buy, lay, hardway or one-roll bet, and the strategy format has no word for them.

## Many runs
- A run in a batch gets no refill: it ends when it runs short (spec §5). A bankroll line as a stop rule is not in the batch; the number of throws is.
- "Money bet" is what was won or lost, so a bet still up at the end is not in it, though its chips are in `end`.
- How long batches take: [performance.md](performance.md).

## Strategies
- What a bet does after a decision, the table maximum and a short bankroll are the spec's §4 and §5.
- A flat or Place amount is rounded up to a payable one and to the minimum first, then cut to the largest payable amount under the maximum if it passes it. "Asked" is the amount before rounding. The Field is treated the same way.
- Odds given as `units` or `chips` are rounded down, to the limit at most. Odds too small to pay in whole chips are left alone. `full` with a limit of 0 means none.
- `chips` scale by the table minimum divided by `base_minimum`, rounded up.
- `short.needed` is net: what the whole set takes, less what its take-downs give back.
- `odds` `each` is the line's Pass bet and every numbered Come bet, never the don'ts.
- A hand bet on a spot the strategy names is changed to what the strategy wants. A spot it does not name is left alone.

## How often the five run short
3000 seeded sessions of 200 rolls each, a minimum of 5, 1000 chips, the default table, no refills (`how_often_the_five_run_short` in `crates/craps/tests/boundary.rs`). The 111 could not cover a bet in about a quarter of them, Three Point Molly in about one in two hundred, and the other three in none. No strategy asked for a bet the rules refuse. This says how much each puts at risk, not how well it does: the house edge of each bet is the same under all of them.

The whole run, through the text boundary on one Intel laptop, took about a quarter of an hour, so very roughly a twentieth of a second a session. Nothing has been timed in a browser.
