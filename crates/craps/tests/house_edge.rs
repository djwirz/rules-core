//! Each bet's house edge, computed exactly by driving `apply` with all 36 dice results, to the
//! published fractions. Per bet resolved: a bet is followed until it wins or loses, so a
//! don't bet's push does not end it.
//!
//! The ratio type and the solver are crapless's (`crates/crapless/tests/house_edge.rs`).

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::*;
use craps::{
    Action, Barred, Bet, BetKind, Commission, FieldPays, Outcome, POINT_NUMBERS, Seat, Settings,
    TableState, apply,
};

const STAKE: i64 = 60; // pays out evenly on every spot

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ratio {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

impl Ratio {
    fn new(n: i128, d: i128) -> Ratio {
        assert!(d != 0, "a ratio cannot have a zero denominator");
        let g = gcd(n, d).max(1);
        let sign = if d < 0 { -1 } else { 1 };
        Ratio {
            n: sign * n / g,
            d: sign * d / g,
        }
    }

    fn int(n: i128) -> Ratio {
        Ratio { n, d: 1 }
    }

    fn is_zero(self) -> bool {
        self.n == 0
    }

    fn add(self, other: Ratio) -> Ratio {
        let n = self
            .n
            .checked_mul(other.d)
            .and_then(|a| other.n.checked_mul(self.d).and_then(|b| a.checked_add(b)));
        let d = self.d.checked_mul(other.d);
        Ratio::new(
            n.expect("i128 overflow in a ratio"),
            d.expect("i128 overflow in a ratio"),
        )
    }

    fn neg(self) -> Ratio {
        Ratio {
            n: -self.n,
            d: self.d,
        }
    }

    fn sub(self, other: Ratio) -> Ratio {
        self.add(other.neg())
    }

    fn mul(self, other: Ratio) -> Ratio {
        let n = self
            .n
            .checked_mul(other.n)
            .expect("i128 overflow in a ratio");
        let d = self
            .d
            .checked_mul(other.d)
            .expect("i128 overflow in a ratio");
        Ratio::new(n, d)
    }

    fn div(self, other: Ratio) -> Ratio {
        self.mul(Ratio::new(other.d, other.n))
    }
}

fn roomy() -> Settings {
    Settings {
        max_bet: 1000,
        starting_bankroll: 10_000,
        ..Settings::default()
    }
}

/// Level out what does not affect the bet being followed, so the states repeat.
fn ready(state: &TableState) -> TableState {
    TableState {
        seats: state
            .seats
            .iter()
            .map(|s| Seat {
                bankroll: 10_000,
                ..s.clone()
            })
            .collect(),
        roll_number: 0,
        ..state.clone()
    }
}

type Key = (Bet, Option<i64>, Vec<((String, Bet), i64)>);

fn key(state: &TableState, followed: Bet) -> Key {
    (
        followed,
        state.point,
        state.bets.iter().map(|(k, v)| (k.clone(), *v)).collect(),
    )
}

type Equations = BTreeMap<Key, (Ratio, BTreeMap<Key, Ratio>)>;

/// The expected win or loss, in chips, when the bet is first decided.
fn expected_net(start: &TableState, followed: Bet) -> Ratio {
    let start = ready(start);
    assert_ne!(start.bet(A, followed), 0, "the bet is on the table");
    let mut todo = vec![(start.clone(), followed)];
    let mut seen = BTreeSet::from([key(&start, followed)]);
    let mut equations = Equations::new();
    let one_in_36 = Ratio::new(1, 36);

    while let Some((state, spot)) = todo.pop() {
        let mut constant = Ratio::int(0);
        let mut onward: BTreeMap<Key, Ratio> = BTreeMap::new();
        for a in 1..=6 {
            for b in 1..=6 {
                let result = roll_dice(&state, a, b);
                let mine = result.settlements.iter().find(|s| s.bet == spot);
                let mut next_spot = spot;
                match mine.map(|s| (s.outcome, s)) {
                    Some((Outcome::Win | Outcome::Lose | Outcome::Returned, s)) => {
                        let lost = if s.outcome == Outcome::Lose {
                            s.amount
                        } else {
                            0
                        };
                        // With commission on placing, what a win takes is for the next decision.
                        let taken = match state.settings.commission {
                            Commission::OnBet => 0,
                            Commission::OnWin => s.commission,
                        };
                        constant = constant.add(Ratio::new(i128::from(s.paid - lost - taken), 36));
                        continue;
                    }
                    Some((Outcome::Moved, _)) => next_spot = Bet::on(spot.kind, a + b),
                    Some((Outcome::Push, _)) | None => {}
                }
                let after = ready(&result.state);
                let node = key(&after, next_spot);
                let entry = onward.entry(node.clone()).or_insert(Ratio::int(0));
                *entry = entry.add(one_in_36);
                if seen.insert(node) {
                    todo.push((after, next_spot));
                }
            }
        }
        equations.insert(key(&state, spot), (constant, onward));
    }
    solve(&equations, &key(&start, followed))
}

/// Gaussian elimination for x[i] = constant[i] + sum(p[i][j] * x[j]).
fn solve(equations: &Equations, start: &Key) -> Ratio {
    let nodes: Vec<&Key> = equations.keys().collect();
    let index: BTreeMap<&Key, usize> = nodes.iter().enumerate().map(|(i, k)| (*k, i)).collect();
    let size = nodes.len();
    let mut rows: Vec<Vec<Ratio>> = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        let (constant, onward) = &equations[*node];
        let mut row = vec![Ratio::int(0); size + 1];
        row[size] = *constant;
        row[i] = row[i].add(Ratio::int(1));
        for (other, p) in onward {
            let j = index[other];
            row[j] = row[j].sub(*p);
        }
        rows.push(row);
    }
    for column in 0..size {
        let pivot = (column..size)
            .find(|r| !rows[*r][column].is_zero())
            .expect("a pivot");
        rows.swap(column, pivot);
        let divisor = rows[column][column];
        rows[column] = rows[column].iter().map(|v| v.div(divisor)).collect();
        for r in 0..size {
            let factor = rows[r][column];
            if r != column && !factor.is_zero() {
                let pivot_row = rows[column].clone();
                rows[r] = rows[r]
                    .iter()
                    .zip(&pivot_row)
                    .map(|(a, b)| a.sub(factor.mul(*b)))
                    .collect();
            }
        }
    }
    rows[index[start]][size]
}

fn edge(state: &TableState, spot: Bet) -> Ratio {
    expected_net(state, spot)
        .neg()
        .div(Ratio::int(i128::from(state.bet(A, spot))))
}

fn come_out(settings: Settings) -> TableState {
    table(settings, &[A])
}

fn pointed(settings: Settings, point: i64) -> TableState {
    roll(&come_out(settings), point).state
}

// Craps spec §4, as exact fractions.
fn pass_edge() -> Ratio {
    Ratio::new(7, 495)
}

fn dont_edge() -> Ratio {
    Ratio::new(27, 1925)
}

#[test]
fn pass_and_dont_pass() {
    for barred in [Barred::Two, Barred::Twelve] {
        let settings = Settings { barred, ..roomy() };
        let state = bet(&come_out(settings.clone()), Bet::PASS, STAKE);
        assert_eq!(edge(&state, Bet::PASS), pass_edge());
        let state = bet(&come_out(settings), Bet::DONT_PASS, STAKE);
        assert_eq!(edge(&state, Bet::DONT_PASS), dont_edge());
    }
}

#[test]
fn come_and_dont_come() {
    for point in POINT_NUMBERS {
        let state = bet(&pointed(roomy(), point), Bet::COME, STAKE);
        assert_eq!(edge(&state, Bet::COME), pass_edge(), "point {point}");
        let state = bet(&pointed(roomy(), point), Bet::DONT_COME, STAKE);
        assert_eq!(edge(&state, Bet::DONT_COME), dont_edge(), "point {point}");
    }
}

#[test]
fn odds_have_no_edge() {
    for number in POINT_NUMBERS {
        for on_come_out in [false, true] {
            let settings = Settings {
                come_odds_on_come_out: on_come_out,
                dont_come_odds_on_come_out: on_come_out,
                ..roomy()
            };
            // Line odds, on a point of `number`.
            for (flat, odds) in [
                (Bet::PASS, Bet::PASS_ODDS),
                (Bet::DONT_PASS, Bet::DONT_PASS_ODDS),
            ] {
                let state = bet(&come_out(settings.clone()), flat, STAKE);
                let state = bet(&roll(&state, number).state, odds, STAKE);
                assert_eq!(edge(&state, odds), Ratio::int(0), "{odds:?} {number}");
            }
            // Come odds, on a bet that has travelled to `number`.
            for (flat, odds) in [
                (BetKind::Come, BetKind::ComeOdds),
                (BetKind::DontCome, BetKind::DontComeOdds),
            ] {
                let other = if number == 6 { 8 } else { 6 };
                let waiting = Bet {
                    kind: flat,
                    number: None,
                };
                let state = bet(&pointed(settings.clone(), other), waiting, STAKE);
                let spot = Bet::on(odds, number);
                let state = bet(&roll(&state, number).state, spot, STAKE);
                assert_eq!(edge(&state, spot), Ratio::int(0), "{spot:?}");
            }
        }
    }
}

#[test]
fn place() {
    for (number, expected) in [
        (4, Ratio::new(1, 15)),
        (5, Ratio::new(1, 25)),
        (6, Ratio::new(1, 66)),
        (8, Ratio::new(1, 66)),
        (9, Ratio::new(1, 25)),
        (10, Ratio::new(1, 15)),
    ] {
        for place_on_come_out in [false, true] {
            let settings = Settings {
                place_on_come_out,
                ..roomy()
            };
            let spot = Bet::on(BetKind::Place, number);
            let state = bet(&come_out(settings), spot, STAKE);
            assert_eq!(edge(&state, spot), expected, "place {number}");
        }
    }
}

#[test]
fn field_on_both_settings() {
    for (field_pays, expected) in [
        (FieldPays::LasVegas, Ratio::new(1, 36)),
        (FieldPays::Pennsylvania, Ratio::new(1, 18)),
    ] {
        let settings = Settings {
            field_pays,
            ..roomy()
        };
        let state = bet(&come_out(settings), Bet::FIELD, STAKE);
        assert_eq!(edge(&state, Bet::FIELD), expected);
    }
}

/// A Buy or Lay bet and the commission paid to place it, as a fraction of the bet.
fn commissioned_at(settings: Settings, spot: Bet, amount: i64) -> (Ratio, TableState) {
    let before = come_out(settings);
    let action = Action::SetBet {
        player: A.to_owned(),
        bet: spot,
        amount,
        roll_number: before.roll_number,
    };
    let placed = apply(&before, &action).expect("the bet is accepted");
    let commission = Ratio::new(i128::from(placed.commission), i128::from(amount));
    (commission, placed.state)
}

/// At 600 chips the 5% is whole on every number. Per chip of the bet; published figures for
/// commission on placing count it as part of the money put down, `fee / (1 + fee)`, which for
/// buy is 1 in 21 and for lay 1 in 41, 31 and 25 (ADR 0015).
#[test]
fn buy_and_lay_on_both_commissions() {
    for (number, p_buy, p_lay, wins) in [
        (4, (1, 3), (2, 3), (1, 2)),
        (5, (2, 5), (3, 5), (2, 3)),
        (6, (5, 11), (6, 11), (5, 6)),
        (8, (5, 11), (6, 11), (5, 6)),
        (9, (2, 5), (3, 5), (2, 3)),
        (10, (1, 3), (2, 3), (1, 2)),
    ] {
        for (kind, p, base) in [(BetKind::Buy, p_buy, (1, 1)), (BetKind::Lay, p_lay, wins)] {
            let spot = Bet::on(kind, number);
            // 5% of the chips bought, or of the chips a lay wins.
            let fee = Ratio::new(1, 20).mul(Ratio::new(base.0, base.1));
            for working in [false, true] {
                let settings = Settings {
                    place_on_come_out: working,
                    dont_come_odds_on_come_out: working,
                    max_bet: 1200,
                    ..roomy()
                };
                // On placing: true odds, so the commission is all the bet loses.
                let amount = 600;
                let (paid, state) = commissioned_at(settings.clone(), spot, amount);
                assert_eq!(paid, fee, "{spot:?}");
                assert_eq!(edge(&state, spot).add(paid), fee, "{spot:?}");
                // On a win: the same 5%, only as often as the bet wins.
                let on_win = Settings {
                    commission: Commission::OnWin,
                    ..settings
                };
                let (paid, state) = commissioned_at(on_win, spot, amount);
                assert_eq!(paid, Ratio::int(0));
                assert_eq!(
                    edge(&state, spot),
                    fee.mul(Ratio::new(p.0, p.1)),
                    "{spot:?}"
                );
            }
        }
    }
}

#[test]
fn hardways() {
    for (number, expected) in [
        (4, Ratio::new(1, 9)),
        (6, Ratio::new(1, 11)),
        (8, Ratio::new(1, 11)),
        (10, Ratio::new(1, 9)),
    ] {
        for hardways_on_come_out in [false, true] {
            let settings = Settings {
                hardways_on_come_out,
                ..roomy()
            };
            let spot = Bet::on(BetKind::Hardway, number);
            let state = bet(&come_out(settings), spot, STAKE);
            assert_eq!(edge(&state, spot), expected, "hard {number}");
        }
    }
}

#[test]
fn one_roll_bets() {
    for (kind, expected) in [
        (BetKind::AnySeven, Ratio::new(1, 6)),
        (BetKind::AnyCraps, Ratio::new(1, 9)),
        (BetKind::Two, Ratio::new(5, 36)),
        (BetKind::Three, Ratio::new(1, 9)),
        (BetKind::Eleven, Ratio::new(1, 9)),
        (BetKind::Twelve, Ratio::new(5, 36)),
    ] {
        let spot = Bet { kind, number: None };
        let state = bet(&come_out(roomy()), spot, STAKE);
        assert_eq!(edge(&state, spot), expected, "{kind:?}");
    }
}

/// `expected_loss_json` answers from the core's own solver, not this one.
#[test]
fn the_core_gives_the_same_edges() {
    let mut spots = vec![
        (Bet::on(BetKind::Buy, 4), 0.05),
        (Bet::on(BetKind::Lay, 10), 0.025),
        (Bet::on(BetKind::Hardway, 4), 1.0 / 9.0),
        (Bet::on(BetKind::Hardway, 8), 1.0 / 11.0),
    ];
    for (kind, edge) in [
        (BetKind::AnySeven, 1.0 / 6.0),
        (BetKind::AnyCraps, 1.0 / 9.0),
        (BetKind::Two, 5.0 / 36.0),
        (BetKind::Three, 1.0 / 9.0),
        (BetKind::Eleven, 1.0 / 9.0),
        (BetKind::Twelve, 5.0 / 36.0),
    ] {
        spots.push((Bet { kind, number: None }, edge));
    }
    for (spot, edge) in spots {
        let found = craps::edge::house_edge(&Settings::default(), spot).expect("an edge");
        assert!((found - edge).abs() < 1e-12, "{spot:?}: {found} not {edge}");
    }
}
