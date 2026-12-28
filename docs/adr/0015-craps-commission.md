# 15. Craps commission on buy and lay bets

Date: 2026-12-28
Status: Accepted

## Context
Buy and lay bets pay true odds, less a commission (craps spec §4). Casinos differ on when it is paid; craps ADR 0007 makes that a setting. It is a second way for chips to leave a bankroll, and it changes the state, the settlements and the boundary, which saved runs and the page depend on.

Sources, read on 2026-12-28:

- Pennsylvania's [wagers](https://www.pacodeandbulletin.gov/secure/pacode/data/058/chapter623a/s623a.3.html) and [payouts](https://www.law.cornell.edu/regulations/pennsylvania/58-Pa-Code-SS-623a-5): true odds; up to 5%, on a buy bet's amount or a lay bet's possible win, on placing or only on a win as the house chooses; buy off and lay on at a come-out.
- [Wizard of Odds, craps](https://wizardofodds.com/games/craps/basics/) and [its edges](https://wizardofodds.com/games/craps/appendix/2/): the same, "usually non-refundable"; the edges under both ways of charging.
- [ReadyBetGo](https://readybetgo.com/craps/strategy/craps-bets-632.html): at least 1, and "an additional vig is charged every time the dice produce a decision"; but it says the commission is returned when a bet is taken down.

## Options considered
For what a winning bet does when commission is paid on placing:
1. **It stays up, and the next decision's commission comes out of the winnings.**
2. **It stays up and pays no more:** every decision after the first would cost nothing.
3. **It comes down:** no second charge to explain, but not how a buy or lay bet sits on a table.

For the boundary:
1. **A `commission` field beside `paid`**, which stays the true-odds winnings.
2. **`paid` net of commission:** the page could not say what was taken.

## Decision
Option 1 in each case.

- `settings.commission` is `"on_bet"` (default) or `"on_win"`. The rate is 5%, in whole chips, rounded down and at least 1. It is charged on a buy bet's amount and on what a lay bet would win.
- On placing: adding chips pays the commission of the new amount less that of the old, so a bet built in parts pays what it would in one. Taking chips off returns none of it.
- Every win of a buy or lay bet carries a `commission` in its settlement, under either setting. The bankroll gets `paid` and `returned` less `commission`.
- `apply_json` answers with `commission`, what that action took.
- Buy follows `place_on_come_out` and lay follows `dont_come_odds_on_come_out`, the spec's two rows.
- A bet's house edge is per chip of the bet, commission on top: 5% of a buy bet on placing. Published figures count the commission as part of the money put down (1 in 21 for buy; 1 in 41, 31 and 25 for lay on 4, 5 and 6). Because commission is rounded, the edge depends on the amount, so `expected_loss_json` takes one.
- `rules_version` stays 1: no run made before replays differently.

## Why
It is what a table does, and every chip that leaves is named in an answer.

## Consequences
- The least certain rule is the second charge on a winning bet: the regulations speak of placing only. A bet taken down straight after a win has paid for a decision that never comes.
- Houses that return commission on a take-down, or round otherwise, are not offered. Either could be a later setting.
- A state now holds `commission`, so a page that checks a run's settings field by field has to learn it.
