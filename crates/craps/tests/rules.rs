//! Every bet against every total, on and off the come-out, and what may be put where.

mod common;

use Outcome::{Lose, Moved, Push, Returned, Win};
use common::*;
use craps::{
    Action, Barred, Bet, BetKind, Commission, FieldPays, Outcome, POINT_NUMBERS, Refusal,
    Rejection, Settings, TableState, apply, spot_options,
};

const TOTALS: std::ops::RangeInclusive<i64> = 2..=12;

/// What one roll of `total` does to `spot`: the outcome, the winnings, and what the bet holds
/// afterwards. `None` if it is left alone.
fn on(state: &TableState, spot: Bet, total: i64) -> Option<(Outcome, i64)> {
    let applied = roll(state, total);
    applied
        .settlements
        .iter()
        .find(|s| s.bet == spot)
        .map(|s| (s.outcome, s.paid))
}

fn bankroll(state: &TableState) -> i64 {
    state.seat(A).map_or(0, |s| s.bankroll)
}

/// A table with the given point, reached with no bets on it.
fn point_on(state: &TableState, point: i64) -> TableState {
    let after = roll(state, point).state;
    assert_eq!(after.point, Some(point));
    after
}

#[test]
fn pass_and_dont_pass_on_the_come_out() {
    for total in TOTALS {
        let pass = bet(&solo(), Bet::PASS, 10);
        let dont = bet(&solo(), Bet::DONT_PASS, 10);
        let expected_pass = match total {
            7 | 11 => Some((Win, 10)),
            2 | 3 | 12 => Some((Lose, 0)),
            _ => None,
        };
        let expected_dont = match total {
            2 | 3 => Some((Win, 10)),
            7 | 11 => Some((Lose, 0)),
            12 => Some((Push, 0)),
            _ => None,
        };
        assert_eq!(on(&pass, Bet::PASS, total), expected_pass, "pass {total}");
        assert_eq!(
            on(&dont, Bet::DONT_PASS, total),
            expected_dont,
            "don't {total}"
        );
    }
}

#[test]
fn a_winning_line_bet_stays_up_and_its_odds_come_down() {
    let natural = roll(&bet(&solo(), Bet::PASS, 10), 7).state;
    assert_eq!((natural.bet(A, Bet::PASS), bankroll(&natural)), (10, 1000));

    let pointed = roll(&bet(&solo(), Bet::PASS, 10), 6).state;
    let made = roll(&bet(&pointed, Bet::PASS_ODDS, 50), 6).state;
    assert_eq!(made.bet(A, Bet::PASS), 10);
    assert_eq!(made.bet(A, Bet::PASS_ODDS), 0);
    // 10 still on the line, 10 won on it, 50 odds back with 60 won.
    assert_eq!(bankroll(&made), 1060);
}

#[test]
fn line_bets_with_a_point() {
    for point in POINT_NUMBERS {
        let base = bet(&bet(&solo(), Bet::PASS, 10), Bet::DONT_PASS, 10);
        let state = roll(&base, point).state;
        for total in TOTALS {
            let pass = (total == point)
                .then_some((Win, 10))
                .or((total == 7).then_some((Lose, 0)));
            let dont = (total == 7)
                .then_some((Win, 10))
                .or((total == point).then_some((Lose, 0)));
            assert_eq!(on(&state, Bet::PASS, total), pass, "pass {point} {total}");
            assert_eq!(
                on(&state, Bet::DONT_PASS, total),
                dont,
                "don't {point} {total}"
            );
        }
    }
}

#[test]
fn a_travelling_come_and_dont_come_bet() {
    let base = point_on(&solo(), 6);
    let base = bet(&bet(&base, Bet::COME, 10), Bet::DONT_COME, 10);
    for total in TOTALS {
        let come = match total {
            7 | 11 => (Win, 10),
            2 | 3 | 12 => (Lose, 0),
            _ => (Moved, 0),
        };
        let dont = match total {
            2 | 3 => (Win, 10),
            7 | 11 => (Lose, 0),
            12 => (Push, 0),
            _ => (Moved, 0),
        };
        assert_eq!(on(&base, Bet::COME, total), Some(come), "come {total}");
        assert_eq!(
            on(&base, Bet::DONT_COME, total),
            Some(dont),
            "don't come {total}"
        );
        let after = roll(&base, total).state;
        if POINT_NUMBERS.contains(&total) {
            assert_eq!(after.bet(A, Bet::on(BetKind::Come, total)), 10);
            assert_eq!(after.bet(A, Bet::on(BetKind::DontCome, total)), 10);
            assert_eq!(after.bet(A, Bet::COME), 0);
        }
        assert_eq!(
            after.bet(A, Bet::DONT_COME),
            if total == 12 { 10 } else { 0 }
        );
    }
}

/// Come and Don't come on `number`, with full odds, with the point off.
fn numbered_at_come_out(settings: Settings, number: i64) -> TableState {
    let other = if number == 6 { 8 } else { 6 };
    let state = point_on(&table(settings, &[A]), other);
    let state = bet(&bet(&state, Bet::COME, 10), Bet::DONT_COME, 10);
    let state = roll(&state, number).state;
    let state = bet(&state, Bet::on(BetKind::ComeOdds, number), 30);
    let state = bet(&state, Bet::on(BetKind::DontComeOdds, number), 60);
    // Make the point, so the next roll is a come-out.
    let state = roll(&state, other).state;
    assert_eq!(state.point, None);
    state
}

#[test]
fn numbered_come_bets_and_their_odds_on_and_off_the_come_out() {
    // Winnings on 30 taken and 60 laid.
    let true_win = |n| match n {
        4 | 10 => 60,
        5 | 9 => 45,
        _ => 36,
    };
    let lay_win = |n| match n {
        4 | 10 => 30,
        5 | 9 => 40,
        _ => 50,
    };
    for number in POINT_NUMBERS {
        for come_on in [false, true] {
            for dont_on in [false, true] {
                let settings = Settings {
                    come_odds_on_come_out: come_on,
                    dont_come_odds_on_come_out: dont_on,
                    ..Settings::default()
                };
                let come_out = numbered_at_come_out(settings, number);
                let other = if number == 6 { 8 } else { 6 };
                let pointed = roll(&come_out, other).state;
                for (state, odds_on, dont_odds_on) in
                    [(&come_out, come_on, dont_on), (&pointed, true, true)]
                {
                    for total in TOTALS {
                        let decided = |spot| on(state, spot, total);
                        let (come, odds, dont, laid) = if total == number {
                            (
                                Some((Win, 10)),
                                Some(if odds_on {
                                    (Win, true_win(number))
                                } else {
                                    (Returned, 0)
                                }),
                                Some((Lose, 0)),
                                Some(if dont_odds_on {
                                    (Lose, 0)
                                } else {
                                    (Returned, 0)
                                }),
                            )
                        } else if total == 7 {
                            (
                                Some((Lose, 0)),
                                Some(if odds_on { (Lose, 0) } else { (Returned, 0) }),
                                Some((Win, 10)),
                                Some(if dont_odds_on {
                                    (Win, lay_win(number))
                                } else {
                                    (Returned, 0)
                                }),
                            )
                        } else {
                            (None, None, None, None)
                        };
                        let at = |kind| Bet::on(kind, number);
                        let label = format!("{number} {total} {come_on} {dont_on}");
                        assert_eq!(decided(at(BetKind::Come)), come, "come {label}");
                        assert_eq!(decided(at(BetKind::ComeOdds)), odds, "odds {label}");
                        assert_eq!(decided(at(BetKind::DontCome)), dont, "don't {label}");
                        assert_eq!(decided(at(BetKind::DontComeOdds)), laid, "laid {label}");
                    }
                }
            }
        }
    }
}

#[test]
fn line_odds_pay_true_odds() {
    for (point, taken, laid) in [
        (4, 60, 30),
        (5, 45, 40),
        (6, 36, 50),
        (8, 36, 50),
        (9, 45, 40),
        (10, 60, 30),
    ] {
        let state = bet(&bet(&solo(), Bet::PASS, 10), Bet::DONT_PASS, 10);
        let state = roll(&state, point).state;
        let state = bet(&bet(&state, Bet::PASS_ODDS, 30), Bet::DONT_PASS_ODDS, 60);
        assert_eq!(on(&state, Bet::PASS_ODDS, point), Some((Win, taken)));
        assert_eq!(on(&state, Bet::PASS_ODDS, 7), Some((Lose, 0)));
        assert_eq!(on(&state, Bet::DONT_PASS_ODDS, 7), Some((Win, laid)));
        assert_eq!(on(&state, Bet::DONT_PASS_ODDS, point), Some((Lose, 0)));
    }
}

#[test]
fn place_bets_on_and_off_the_come_out() {
    for (number, win) in [(4, 54), (5, 42), (6, 35), (8, 35), (9, 42), (10, 54)] {
        let stake = 30;
        let spot = Bet::on(BetKind::Place, number);
        for place_on in [false, true] {
            let settings = Settings {
                place_on_come_out: place_on,
                ..Settings::default()
            };
            let come_out = bet(&table(settings, &[A]), spot, stake);
            let pointed = point_on(&come_out, if number == 6 { 8 } else { 6 });
            for (state, live) in [(&come_out, place_on), (&pointed, true)] {
                for total in TOTALS {
                    let expected = (live && total == number)
                        .then_some((Win, win))
                        .or((live && total == 7).then_some((Lose, 0)));
                    assert_eq!(on(state, spot, total), expected, "{number} {total} {live}");
                }
            }
        }
        // A winner stays up and only the winnings come back.
        let state = point_on(&solo(), if number == 6 { 8 } else { 6 });
        let state = bet(&state, spot, stake);
        let after = roll(&state, number).state;
        assert_eq!(after.bet(A, spot), stake);
        assert_eq!(after.seat(A).map(|s| s.bankroll), Some(1000 - stake + win));
    }
}

#[test]
fn the_field_on_every_total_on_both_settings() {
    for (field_pays, twelve) in [(FieldPays::LasVegas, 30), (FieldPays::Pennsylvania, 20)] {
        let settings = Settings {
            field_pays,
            ..Settings::default()
        };
        let come_out = bet(&table(settings, &[A]), Bet::FIELD, 10);
        let pointed = point_on(&come_out, 6);
        let pointed = bet(&pointed, Bet::FIELD, 10);
        for state in [&come_out, &pointed] {
            for total in TOTALS {
                let expected = match total {
                    2 => (Win, 20),
                    12 => (Win, twelve),
                    3 | 4 | 9 | 10 | 11 => (Win, 10),
                    _ => (Lose, 0),
                };
                assert_eq!(on(state, Bet::FIELD, total), Some(expected), "{total}");
                assert_eq!(roll(state, total).state.bet(A, Bet::FIELD), 0);
            }
        }
    }
}

#[test]
fn barring_the_two_swaps_it_with_the_twelve() {
    let settings = Settings {
        barred: Barred::Two,
        ..Settings::default()
    };
    let state = bet(&table(settings, &[A]), Bet::DONT_PASS, 10);
    assert_eq!(on(&state, Bet::DONT_PASS, 2), Some((Push, 0)));
    assert_eq!(on(&state, Bet::DONT_PASS, 12), Some((Win, 10)));
}

#[test]
fn what_may_be_bet_when() {
    let come_out = solo();
    for spot in [
        Bet::COME,
        Bet::DONT_COME,
        Bet::PASS_ODDS,
        Bet::DONT_PASS_ODDS,
    ] {
        assert_eq!(refused(&come_out, spot, 10), Rejection::NotNow);
    }
    assert_eq!(
        refused(&come_out, Bet::on(BetKind::Come, 6), 10),
        Rejection::NotNow
    );
    assert_eq!(
        refused(&come_out, Bet::on(BetKind::ComeOdds, 6), 10),
        Rejection::NoFlatBet
    );
    let pointed = point_on(&come_out, 6);
    for spot in [Bet::PASS, Bet::DONT_PASS] {
        assert_eq!(refused(&pointed, spot, 10), Rejection::NotNow);
    }
    assert_eq!(refused(&pointed, Bet::PASS_ODDS, 10), Rejection::NoFlatBet);
    assert_eq!(
        refused(&pointed, Bet::on(BetKind::Place, 7), 10),
        Rejection::NoSuchBet
    );
    assert_eq!(
        refused(&pointed, Bet::on(BetKind::Field, 6), 10),
        Rejection::NoSuchBet
    );
    assert_eq!(refused(&pointed, Bet::FIELD, -1), Rejection::BadAmount);
}

#[test]
fn limits_and_whole_chips() {
    let state = solo();
    assert_eq!(refused(&state, Bet::FIELD, 4), Rejection::BelowMinimum);
    assert_eq!(refused(&state, Bet::PASS, 501), Rejection::AboveMaximum);
    assert_eq!(
        refused(&state, Bet::on(BetKind::Place, 6), 5),
        Rejection::UnevenAmount
    );
    assert_eq!(
        refused(&state, Bet::on(BetKind::Place, 5), 11),
        Rejection::UnevenAmount
    );
    // 3-4-5x taken, 6x laid, in the steps that pay whole chips.
    for (point, most, taken_step, lay_step) in [(4, 30, 1, 2), (5, 40, 2, 3), (6, 50, 5, 6)] {
        let state = bet(&bet(&solo(), Bet::PASS, 10), Bet::DONT_PASS, 10);
        let state = roll(&state, point).state;
        let taken = spot_options(&state, A, Bet::PASS_ODDS).expect("options");
        assert_eq!(
            (taken.step, taken.low, taken.high),
            (taken_step, Some(taken_step), Some(most))
        );
        let laid = spot_options(&state, A, Bet::DONT_PASS_ODDS).expect("options");
        assert_eq!((laid.step, laid.high), (lay_step, Some(60)));
        assert_eq!(
            refused(&state, Bet::PASS_ODDS, most + taken_step),
            Rejection::AboveMaximum
        );
    }
    let poor = table(
        Settings {
            starting_bankroll: 7,
            ..Settings::default()
        },
        &[A],
    );
    assert_eq!(refused(&poor, Bet::FIELD, 8), Rejection::NotEnoughChips);
}

#[test]
fn contract_bets_stay_and_dont_bets_only_come_down() {
    let state = bet(&bet(&solo(), Bet::PASS, 10), Bet::DONT_PASS, 20);
    let state = roll(&state, 6).state;
    for amount in [0, 5, 15] {
        assert_eq!(refused(&state, Bet::PASS, amount), Rejection::Locked);
    }
    assert_eq!(refused(&state, Bet::DONT_PASS, 25), Rejection::NotNow);
    assert_eq!(refused(&state, Bet::DONT_PASS, 4), Rejection::BelowMinimum);
    let state = bet(&state, Bet::DONT_PASS_ODDS, 60);
    // 6x of the flat bet must still cover the 60 laid.
    assert_eq!(refused(&state, Bet::DONT_PASS, 9), Rejection::BelowMinimum);
    let reduced = bet(&state, Bet::DONT_PASS, 10);
    assert_eq!(
        reduced.seat(A).map(|s| s.bankroll),
        Some(1000 - 10 - 10 - 60)
    );
    // Taking it down takes its odds with it.
    let gone = bet(&reduced, Bet::DONT_PASS, 0);
    assert_eq!(gone.bet(A, Bet::DONT_PASS_ODDS), 0);
    assert_eq!(gone.seat(A).map(|s| s.bankroll), Some(990));
    assert_eq!(refused(&gone, Bet::DONT_PASS, 10), Rejection::NotNow);

    // A waiting Don't come bet changes freely; a numbered one only comes down.
    let waiting = bet(&gone, Bet::DONT_COME, 10);
    let waiting = bet(&bet(&waiting, Bet::DONT_COME, 20), Bet::DONT_COME, 10);
    let numbered = roll(&waiting, 4).state;
    let spot = Bet::on(BetKind::DontCome, 4);
    assert_eq!(refused(&numbered, spot, 15), Rejection::NotNow);
    assert_eq!(bet(&numbered, spot, 0).bet(A, spot), 0);
}

#[test]
fn seats_and_the_shooter() {
    let state = table(Settings::default(), &[A, B]);
    assert_eq!(state.shooter.as_deref(), Some(A));
    let code = |result: Result<_, Refusal>| match result {
        Err(Refusal::Rule(rejected)) => rejected.code,
        other => panic!("not refused: {other:?}"),
    };
    let rolls = |state: &TableState, player: &str, die1, roll_number| {
        apply(
            state,
            &Action::Roll {
                player: player.to_owned(),
                die1,
                die2: 3,
                roll_number,
            },
        )
    };
    assert_eq!(code(rolls(&state, B, 3, 0)), Rejection::NotShooter);
    assert_eq!(code(rolls(&state, A, 7, 0)), Rejection::BadDice);
    assert_eq!(code(rolls(&state, A, 3, 1)), Rejection::StaleRoll);
    assert_eq!(code(rolls(&state, "c", 3, 0)), Rejection::NotSeated);
    // Both bet; each is settled on their own seat; a seven-out passes the dice.
    let state = set(&bet(&state, Bet::PASS, 10), B, Bet::DONT_PASS, 10).expect("b bets");
    let state = roll(&state, 6).state;
    let applied = roll(&state, 7);
    assert_eq!(applied.state.shooter.as_deref(), Some(B));
    assert_eq!(applied.state.seat(A).map(|s| s.bankroll), Some(990));
    // B's winning Don't pass stays on the line; only the winnings are paid.
    assert_eq!(applied.state.seat(B).map(|s| s.bankroll), Some(1000));
    assert_eq!(applied.state.bet(B, Bet::DONT_PASS), 10);
    // Leaving: a locked bet holds you; others leave with you.
    let leave = |state: &TableState, player: &str| {
        apply(
            state,
            &Action::Leave {
                player: player.to_owned(),
            },
        )
    };
    assert_eq!(code(leave(&state, A)), Rejection::Locked);
    let left = leave(&state, B).expect("b leaves").state;
    assert_eq!(left.seats.len(), 1);
    assert_eq!(left.bet(B, Bet::DONT_PASS), 0);
}

#[test]
fn settings_that_cannot_be_used_are_refused() {
    let bad = [
        Settings {
            min_bet: 0,
            ..Settings::default()
        },
        Settings {
            max_bet: 4,
            ..Settings::default()
        },
        Settings {
            max_bet: 5,
            ..Settings::default()
        },
        Settings {
            lay_multiple: -1,
            ..Settings::default()
        },
        Settings {
            starting_bankroll: i64::MAX,
            ..Settings::default()
        },
    ];
    for settings in bad {
        assert!(matches!(
            TableState::new(settings),
            Err(Refusal::BadSettings(_))
        ));
    }
}

/// The table and the commission taken for making the chips on `spot` total `amount`.
fn placing(state: &TableState, spot: Bet, amount: i64) -> (TableState, i64) {
    let action = Action::SetBet {
        player: A.to_owned(),
        bet: spot,
        amount,
        roll_number: state.roll_number,
    };
    let applied = apply(state, &action).expect("the bet is accepted");
    (applied.state, applied.commission)
}

fn on_win() -> TableState {
    let settings = Settings {
        commission: Commission::OnWin,
        ..Settings::default()
    };
    table(settings, &[A])
}

#[test]
fn buy_and_lay_on_and_off_the_come_out() {
    // (number, buy amount, buy pays, lay amount, lay pays)
    for (number, bought, buys, laid, lays) in [
        (4, 20, 40, 40, 20),
        (5, 20, 30, 30, 20),
        (6, 25, 30, 30, 25),
        (8, 25, 30, 30, 25),
        (9, 20, 30, 30, 20),
        (10, 20, 40, 40, 20),
    ] {
        let buy = Bet::on(BetKind::Buy, number);
        let lay = Bet::on(BetKind::Lay, number);
        let (state, _) = placing(&solo(), buy, bought);
        let (state, _) = placing(&state, lay, laid);
        // Off on the come-out: a buy bet. On: a lay bet.
        let pointed = point_on(&solo(), if number == 6 { 8 } else { 6 });
        let (on_point, _) = placing(&pointed, buy, bought);
        let (on_point, _) = placing(&on_point, lay, laid);
        for total in TOTALS {
            let lay_call = match total {
                7 => Some((Win, lays)),
                t if t == number => Some((Lose, 0)),
                _ => None,
            };
            let buy_call = match total {
                t if t == number => Some((Win, buys)),
                7 => Some((Lose, 0)),
                _ => None,
            };
            assert_eq!(on(&on_point, buy, total), buy_call, "buy {number}, {total}");
            assert_eq!(on(&on_point, lay, total), lay_call, "lay {number}, {total}");
            assert_eq!(on(&state, buy, total), None, "buy {number} off, {total}");
            assert_eq!(on(&state, lay, total), lay_call, "lay {number}, {total}");
        }
    }
}

#[test]
fn the_come_out_settings_move_buy_and_lay() {
    let settings = Settings {
        place_on_come_out: true,
        dont_come_odds_on_come_out: false,
        ..Settings::default()
    };
    let (state, _) = placing(&table(settings, &[A]), Bet::on(BetKind::Buy, 4), 20);
    let (state, _) = placing(&state, Bet::on(BetKind::Lay, 4), 40);
    assert_eq!(on(&state, Bet::on(BetKind::Buy, 4), 4), Some((Win, 40)));
    assert_eq!(on(&state, Bet::on(BetKind::Lay, 4), 7), None);
}

#[test]
fn commission_on_placing_is_paid_once_a_decision() {
    let buy = Bet::on(BetKind::Buy, 4);
    let pointed = point_on(&solo(), 6);
    let (state, taken) = placing(&pointed, buy, 40);
    assert_eq!((taken, bankroll(&state)), (2, 958));

    // A win stays up, and the next decision's commission comes out of it.
    let won = roll(&state, 4);
    assert_eq!(won.commission, 2);
    assert_eq!(won.settlements[0].paid, 80);
    assert_eq!(bankroll(&won.state), 958 + 80 - 2);
    assert_eq!(won.state.bet(A, buy), 40);

    // A loss takes the bet; the commission was paid when it was made.
    let lost = roll(&state, 7);
    assert_eq!((lost.commission, bankroll(&lost.state)), (0, 958));

    // More chips pay the difference, so parts cost what the whole does; fewer get nothing back.
    let (more, taken) = placing(&state, buy, 100);
    assert_eq!((taken, bankroll(&more)), (3, 958 - 63));
    let (less, taken) = placing(&more, buy, 20);
    assert_eq!((taken, bankroll(&less)), (0, 958 - 63 + 80));
    let (down, taken) = placing(&less, buy, 0);
    assert_eq!((taken, bankroll(&down)), (0, 995));
}

#[test]
fn commission_on_a_win_is_paid_only_then() {
    let buy = Bet::on(BetKind::Buy, 4);
    let (state, taken) = placing(&point_on(&on_win(), 6), buy, 40);
    assert_eq!((taken, bankroll(&state)), (0, 960));
    let won = roll(&state, 4);
    assert_eq!((won.commission, bankroll(&won.state)), (2, 960 + 78));
    let lost = roll(&state, 7);
    assert_eq!((lost.commission, bankroll(&lost.state)), (0, 960));
}

#[test]
fn commission_is_whole_chips_rounded_down_and_at_least_one() {
    for (amount, fee) in [
        (5, 1),
        (19, 1),
        (39, 1),
        (40, 2),
        (59, 2),
        (100, 5),
        (500, 25),
    ] {
        assert_eq!(
            placing(&solo(), Bet::on(BetKind::Buy, 4), amount).1,
            fee,
            "{amount}"
        );
    }
    // A lay is charged on what it can win: half, two thirds or five sixths of it.
    for (number, amount, fee) in [(4, 78, 1), (4, 80, 2), (5, 60, 2), (6, 48, 2), (6, 498, 20)] {
        assert_eq!(
            placing(&solo(), Bet::on(BetKind::Lay, number), amount).1,
            fee,
            "{amount}"
        );
    }
}

#[test]
fn what_buy_and_lay_take() {
    for (number, buy_step, lay_step) in [(4, 1, 2), (5, 2, 3), (6, 5, 6), (8, 5, 6), (10, 1, 2)] {
        for (kind, step) in [(BetKind::Buy, buy_step), (BetKind::Lay, lay_step)] {
            let spot = Bet::on(kind, number);
            let options = spot_options(&solo(), A, spot).expect("options");
            assert_eq!(options.step, step, "{spot:?}");
            if step > 1 {
                assert_eq!(
                    refused(&solo(), spot, step * 7 + 1),
                    Rejection::UnevenAmount
                );
            }
        }
    }
    assert_eq!(
        refused(&solo(), Bet::on(BetKind::Buy, 4), 4),
        Rejection::BelowMinimum
    );
    assert_eq!(
        refused(&solo(), Bet::on(BetKind::Lay, 4), 502),
        Rejection::AboveMaximum
    );

    // The most offered leaves room for the commission: 40 and its 2 fit in 42.
    let settings = Settings {
        starting_bankroll: 42,
        ..Settings::default()
    };
    let state = table(settings, &[A]);
    let spot = Bet::on(BetKind::Buy, 4);
    assert_eq!(
        spot_options(&state, A, spot).expect("options").high,
        Some(40)
    );
    assert_eq!(refused(&state, spot, 41), Rejection::NotEnoughChips);
    assert_eq!(placing(&state, spot, 40).1, 2);
}

/// Every way the two dice can fall.
fn throws() -> impl Iterator<Item = (i64, i64)> {
    (1..=6).flat_map(|a| (1..=6).map(move |b| (a, b)))
}

fn on_dice(state: &TableState, spot: Bet, (die1, die2): (i64, i64)) -> Option<(Outcome, i64, i64)> {
    roll_dice(state, die1, die2)
        .settlements
        .iter()
        .find(|s| s.bet == spot)
        .map(|s| (s.outcome, s.paid, s.returned))
}

#[test]
fn hardways_on_every_throw_on_and_off_the_come_out() {
    for (number, pays) in [(4, 70), (6, 90), (8, 90), (10, 70)] {
        let spot = Bet::on(BetKind::Hardway, number);
        for hardways_on_come_out in [false, true] {
            let settings = Settings {
                hardways_on_come_out,
                ..Settings::default()
            };
            let come_out = bet(&table(settings, &[A]), spot, 10);
            let other = if number == 6 { 8 } else { 6 };
            let pointed = point_on(&bet(&come_out, spot, 0), other);
            let pointed = bet(&pointed, spot, 10);
            for (die1, die2) in throws() {
                let total = die1 + die2;
                let call = if total == number && die1 == die2 {
                    Some((Win, pays, 0))
                } else if total == number || total == 7 {
                    Some((Lose, 0, 0))
                } else {
                    None
                };
                let at = format!("hard {number}, {die1}+{die2}");
                assert_eq!(on_dice(&pointed, spot, (die1, die2)), call, "{at}");
                let off = if hardways_on_come_out { call } else { None };
                assert_eq!(
                    on_dice(&come_out, spot, (die1, die2)),
                    off,
                    "{at}, come-out"
                );
            }
        }
    }
}

#[test]
fn one_roll_bets_on_every_throw_come_down_either_way() {
    let cases: [(BetKind, &[i64], i64); 6] = [
        (BetKind::AnySeven, &[7], 40),
        (BetKind::AnyCraps, &[2, 3, 12], 70),
        (BetKind::Two, &[2], 300),
        (BetKind::Three, &[3], 150),
        (BetKind::Eleven, &[11], 150),
        (BetKind::Twelve, &[12], 300),
    ];
    for (kind, wins, pays) in cases {
        let spot = Bet { kind, number: None };
        let come_out = bet(&solo(), spot, 10);
        let pointed = bet(&point_on(&solo(), 6), spot, 10);
        for state in [come_out, pointed] {
            for dice in throws() {
                let call = if wins.contains(&(dice.0 + dice.1)) {
                    (Win, pays, 10)
                } else {
                    (Lose, 0, 0)
                };
                assert_eq!(on_dice(&state, spot, dice), Some(call), "{kind:?} {dice:?}");
                assert_eq!(roll_dice(&state, dice.0, dice.1).state.bet(A, spot), 0);
            }
        }
    }
}

#[test]
fn what_the_middle_bets_take() {
    let hard = Bet::on(BetKind::Hardway, 4);
    let two = Bet {
        kind: BetKind::Two,
        number: None,
    };
    for spot in [hard, two] {
        let options = spot_options(&solo(), A, spot).expect("options");
        assert_eq!(
            (options.step, options.low, options.high),
            (1, Some(5), Some(500))
        );
        assert_eq!(refused(&solo(), spot, 4), Rejection::BelowMinimum);
        // Free to change and to take down.
        let state = bet(&bet(&solo(), spot, 20), spot, 7);
        assert_eq!(bet(&state, spot, 0).bet(A, spot), 0);
    }
    for number in [5, 9] {
        let spot = Bet::on(BetKind::Hardway, number);
        assert_eq!(refused(&solo(), spot, 10), Rejection::NoSuchBet);
    }
}
