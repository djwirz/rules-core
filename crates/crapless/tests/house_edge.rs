//! Each bet's house edge, computed exactly by driving `apply` with all 36 dice results.
//! A port of crapless's `tests/test_house_edge.py`, to the same fractions.
//!
//! A bet is followed from the moment it is made until it is first decided. The rolls that
//! leave it undecided lead to other table states, which gives a small system of linear
//! equations, solved with exact ratios. The ratio type is two `i128`s with checked arithmetic:
//! the systems are small, and an overflow would fail the test loudly, never wrap.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::*;
use crapless::actions::{Action, Loose};
use crapless::model::{Bet, BetKind, Outcome, POINT_NUMBERS, Seat, TableState};
use crapless::settings::Settings;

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

fn seated(
    place_pays: Option<BTreeMap<i64, (i64, i64)>>,
    come_odds_on_come_out: bool,
) -> TableState {
    let settings = Settings::new(
        5,
        4,
        1000,
        3,
        place_pays.unwrap_or_else(pays),
        come_odds_on_come_out,
        10_000,
    )
    .expect("valid settings");
    table_with(settings, &[SHOOTER, OTHER])
}

/// Level out what does not affect the bet being followed, so the states repeat.
fn ready(state: &TableState) -> TableState {
    let mut state = TableState {
        seats: state
            .seats
            .iter()
            .map(|s| Seat {
                bankroll: 10_000,
                ..s.clone()
            })
            .collect(),
        shooter: Some(SHOOTER.to_owned()),
        roll_number: 0,
        ..state.clone()
    };
    if state.point.is_none() && state.bet(SHOOTER, &Bet::pass()) == 0 {
        state = act(&state, set_bet(SHOOTER, &Bet::pass(), STAKE, 0));
    }
    state
}

type Key = (
    Bet,
    Option<i64>,
    Vec<((String, Bet), i64)>,
    Vec<(String, i64)>,
);

fn key(state: &TableState, followed: &Bet) -> Key {
    (
        followed.clone(),
        state.point,
        state.bets.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        state.working.iter().cloned().collect(),
    )
}

type Equations = BTreeMap<Key, (Ratio, BTreeMap<Key, Ratio>)>;

/// The follower's expected win or loss, in chips, when the bet is first decided.
fn expected_net(start: &TableState, followed: &Bet) -> Ratio {
    let start = ready(start);
    let mut todo = vec![(start.clone(), followed.clone())];
    let mut seen = BTreeSet::from([key(&start, followed)]);
    let mut equations = Equations::new();
    let one_in_36 = Ratio::new(1, 36);

    while let Some((state, spot)) = todo.pop() {
        let mut constant = Ratio::int(0);
        let mut onward: BTreeMap<Key, Ratio> = BTreeMap::new();
        for a in 1..=6 {
            for b in 1..=6 {
                let result = try_act(
                    &state,
                    Action::Roll {
                        player: SHOOTER.to_owned(),
                        die1: Loose::Int(a),
                        die2: Loose::Int(b),
                        roll_number: 0,
                    },
                )
                .expect("the roll was accepted");
                let mine = result
                    .settlements
                    .iter()
                    .find(|s| s.player == OTHER && s.bet == spot);
                let mut next_spot = spot.clone();
                if let Some(s) = mine {
                    if s.outcome != Outcome::Moved {
                        let collected = if s.outcome == Outcome::Lose {
                            s.amount
                        } else {
                            0
                        };
                        constant = constant.add(Ratio::new(i128::from(s.paid - collected), 36));
                        continue;
                    }
                    next_spot = Bet::come(a + b);
                }
                let after = ready(&result.state);
                let node = key(&after, &next_spot);
                let entry = onward.entry(node.clone()).or_insert(Ratio::int(0));
                *entry = entry.add(one_in_36);
                if seen.insert(node) {
                    todo.push((after, next_spot));
                }
            }
        }
        equations.insert(key(&state, &spot), (constant, onward));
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

fn edge(state: &TableState, spot: &Bet, amount: i64) -> Ratio {
    expected_net(state, spot)
        .neg()
        .div(Ratio::int(i128::from(amount)))
}

// Spec §4, as exact fractions.
fn place_edge(number: i64) -> Ratio {
    let near = if number > 7 { 14 - number } else { number };
    match near {
        2 => Ratio::new(1, 14),
        3 => Ratio::new(1, 16),
        4 => Ratio::new(1, 15),
        5 => Ratio::new(1, 25),
        6 => Ratio::new(1, 66),
        other => panic!("no place edge for {other}"),
    }
}

fn pass_edge() -> Ratio {
    Ratio::new(373, 6930)
}

fn pass_odds() -> Bet {
    Bet {
        kind: BetKind::PassOdds,
        number: None,
    }
}

fn come_bet() -> Bet {
    Bet {
        kind: BetKind::Come,
        number: None,
    }
}

fn come_odds(number: i64) -> Bet {
    Bet {
        kind: BetKind::ComeOdds,
        number: Some(number),
    }
}

#[test]
fn pass() {
    let state = bet(&seated(None, false), &Bet::pass(), STAKE);
    assert_eq!(edge(&state, &Bet::pass(), STAKE), pass_edge());
    // About 5.4 percent, as spec §4 says.
    let percent = pass_edge().n as f64 / pass_edge().d as f64;
    assert!((percent - 0.054).abs() < 0.0005);
}

#[test]
fn come_is_the_same_math_as_pass() {
    for point in POINT_NUMBERS {
        let state = bet(&with_point(&seated(None, false), point), &come_bet(), STAKE);
        assert_eq!(
            edge(&state, &come_bet(), STAKE),
            pass_edge(),
            "come with the point {point}"
        );
    }
}

#[test]
fn place() {
    for number in POINT_NUMBERS {
        for turned_on in [false, true] {
            let spot = Bet::place(number);
            let mut state = bet(&seated(None, false), &spot, STAKE);
            if turned_on {
                state = act(
                    &state,
                    Action::SetWorking {
                        player: OTHER.to_owned(),
                        number,
                        working: true,
                        roll_number: 0,
                    },
                );
            }
            assert_eq!(
                edge(&state, &spot, STAKE),
                place_edge(number),
                "place {number}, working {turned_on}"
            );
        }
    }
}

#[test]
fn pass_odds_have_no_edge() {
    for point in POINT_NUMBERS {
        let state = with_point(&bet(&seated(None, false), &Bet::pass(), STAKE), point);
        let state = bet(&state, &pass_odds(), STAKE);
        assert_eq!(
            edge(&state, &pass_odds(), STAKE),
            Ratio::int(0),
            "pass odds on {point}"
        );
    }
}

#[test]
fn come_odds_have_no_edge() {
    for working in [false, true] {
        for number in POINT_NUMBERS {
            let point = if number == 6 { 8 } else { 6 };
            let state = with_point(&seated(None, working), point);
            let state = bet(&state, &come_bet(), STAKE);
            let (a, b) = dice(number);
            let state = act(
                &state,
                Action::Roll {
                    player: SHOOTER.to_owned(),
                    die1: Loose::Int(a),
                    die2: Loose::Int(b),
                    roll_number: 1,
                },
            );
            let state = bet(&state, &come_odds(number), STAKE);
            assert_eq!(
                edge(&state, &come_odds(number), STAKE),
                Ratio::int(0),
                "come odds on {number}, working on the come-out {working}"
            );
        }
    }
}

#[test]
fn the_smallest_pedantic_bet_has_the_same_edge() {
    for number in [2, 3, 11, 12] {
        let state = pedantic(&seated(None, false), true, OTHER);
        let spot = Bet::place(number);
        assert_eq!(
            edge(&bet(&state, &spot, 4), &spot, 4),
            place_edge(number),
            "place {number}"
        );
    }
}

#[test]
fn the_method_notices_a_wrong_payout() {
    let mut wrong = pays();
    wrong.insert(6, (6, 5));
    let state = bet(&seated(Some(wrong), false), &Bet::place(6), STAKE);
    assert_ne!(edge(&state, &Bet::place(6), STAKE), place_edge(6));
}
