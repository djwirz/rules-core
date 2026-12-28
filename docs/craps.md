# Craps in the core

What the bets do is the craps repo's [`docs/spec.md`](https://github.com/djwirz/craps/blob/main/docs/spec.md) §4 ([ADR 0011](adr/0011-craps-is-its-own-crate.md)). The code is `crates/craps`: `apply(&TableState, &Action)` and `spot_options`, pure, with no text boundary yet.

**Built (slice 1a):** Pass, Don't pass, Come, Don't come, odds taken and laid, Place, Field; several seats; the table settings those bets need. **Not built:** strategies, `observe` and `decide`, seeded dice, JSON, bindings and a release (1b); buy, lay, hardways, propositions and commission (later).

## Where that spec is silent or unclear, as built
Each of these is a choice made here, open to change.

- A Pass, Don't pass, Come, Don't come or odds bet that wins goes back to the bankroll with its winnings. A winning Place bet stays up and only the winnings are collected. The Field, as the spec says, settles every roll.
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
