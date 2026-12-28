# 16. Craps hardways and one-roll bets

Date: 2026-12-28
Status: Accepted

## Context
The craps spec §4 lists hardways, any seven, any craps, 2 or 12 and 3 or 11 with their pays. It leaves open what a winner does, the limits, and how the spots are named; its sources disagree on hardways at a come-out. Sources, read on 2026-12-28:

- Pennsylvania's [wagers](https://www.pacodeandbulletin.gov/secure/pacode/data/058/chapter623a/s623a.3.html) and [payouts](https://www.law.cornell.edu/regulations/pennsylvania/58-Pa-Code-SS-623a-5): hardways 7 to 1 and 9 to 1, any seven 4 to 1, any craps 7 to 1, 2 and 12 at 30 to 1, 3 and 11 at 15 to 1; wagers off at a come-out unless called on.
- [Wizard of Odds](https://wizardofodds.com/games/craps/basics/): the same pays; hardways "ON in Las Vegas and OFF in Atlantic City".
- The Art of Craps, [hardways](https://www.artofcraps.com/craps-bets/hardways-bets/) and [propositions](https://www.artofcraps.com/craps-bets/proposition-bets/): hardways stay up until they win or lose and are typically off at a come-out; propositions often take less than the table minimum.

## Options considered
For a winning one-roll bet:
1. **It comes down, as the Field does here:** stake and winnings come back.
2. **It stays up:** what many tables do until told otherwise, and a second behaviour for a bet decided every throw.

For their limits: the table minimum and maximum, or a lower minimum of their own.

## Decision
- A winning one-roll bet comes down. A winning hardway stays up.
- Hardways work on a come-out by default, as the craps spec says; `hardways_on_come_out` turns that off.
- Each is its own spot. `hardway` takes a `number` of 4, 6, 8 or 10; `any_seven`, `any_craps`, `two`, `three`, `eleven` and `twelve` take none. 2 and 12, and 3 and 11, are separate bets.
- The table minimum and maximum apply.
- Settlement reads both dice. No horn, C&E or hop bets.

## Why
One rule for every one-roll bet, and no setting that the spec does not ask for.

## Consequences
- Regulations and one of the two guides have hardways off at a come-out by default, against the spec's default. It is a setting either way.
- Real tables often take 1 chip on these bets. A minimum of their own would be a new setting.
- `rules_version` stays 1: no earlier run replays differently. A state now also holds `hardways_on_come_out`.
