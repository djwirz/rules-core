//! The craps spec's invariants (§5) over random tables, bets and dice.

mod common;

use std::collections::BTreeSet;

use common::*;
use craps::spots::{flat_of, step_of};
use craps::{
    Action, Barred, Bet, BetKind, Commission, FieldPays, OddsMultiples, Outcome, Settings,
    Settlement, TableState, apply, spot_options,
};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

const PLAYERS: [&str; 3] = ["a", "b", "c"];

#[derive(Clone, Debug)]
enum Op {
    /// `kind` picks a kind of bet something can be done with, `spot` one of its spots and
    /// `amount` one of the amounts offered.
    Bet {
        player: usize,
        kind: usize,
        spot: usize,
        amount: usize,
    },
    Roll(i64, i64),
    Refill(usize),
    Join(usize),
    Leave(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        10 => (0..3_usize, any::<usize>(), any::<usize>(), any::<usize>())
            .prop_map(|(player, kind, spot, amount)| Op::Bet { player, kind, spot, amount }),
        6 => (1..=6_i64, 1..=6_i64).prop_map(|(a, b)| Op::Roll(a, b)),
        1 => (0..3_usize).prop_map(Op::Refill),
        1 => (0..3_usize).prop_map(Op::Join),
        1 => (0..3_usize).prop_map(Op::Leave),
    ]
}

fn settings() -> impl Strategy<Value = Settings> {
    (
        (1..=10_i64, 30..=600_i64, 20..=2000_i64),
        (0..=5_i64, 0..=5_i64, 0..=10_i64, 0..=6_i64),
        any::<[bool; 7]>(),
    )
        .prop_map(|((min_bet, max_bet, starting_bankroll), odds, flags)| {
            let [pennsylvania, two, place, come, dont, on_win, hard] = flags;
            Settings {
                min_bet,
                max_bet,
                starting_bankroll,
                odds: OddsMultiples {
                    four_ten: odds.0,
                    five_nine: odds.1,
                    six_eight: odds.2,
                },
                lay_multiple: odds.3,
                field_pays: if pennsylvania {
                    FieldPays::Pennsylvania
                } else {
                    FieldPays::LasVegas
                },
                barred: if two { Barred::Two } else { Barred::Twelve },
                place_on_come_out: place,
                come_odds_on_come_out: come,
                dont_come_odds_on_come_out: dont,
                hardways_on_come_out: hard,
                commission: if on_win {
                    Commission::OnWin
                } else {
                    Commission::OnBet
                },
            }
        })
}

fn chips(state: &TableState) -> i64 {
    state.seats.iter().map(|s| s.bankroll).sum::<i64>() + state.bets.values().sum::<i64>()
}

/// §4's table, written out again: what a winner is paid.
fn pays(state: &TableState, bet: Bet, total: i64) -> (i64, i64) {
    let number = match bet.kind {
        BetKind::PassOdds | BetKind::DontPassOdds => state.point,
        _ => bet.number,
    };
    let near = number.map(|n| if n > 7 { 14 - n } else { n });
    match (bet.kind, near) {
        (BetKind::Field, _) => match total {
            2 => (2, 1),
            12 if state.settings.field_pays == FieldPays::LasVegas => (3, 1),
            12 => (2, 1),
            _ => (1, 1),
        },
        (BetKind::PassOdds | BetKind::ComeOdds, Some(4)) => (2, 1),
        (BetKind::PassOdds | BetKind::ComeOdds, Some(5)) => (3, 2),
        (BetKind::PassOdds | BetKind::ComeOdds, Some(6)) => (6, 5),
        (BetKind::DontPassOdds | BetKind::DontComeOdds, Some(4)) => (1, 2),
        (BetKind::DontPassOdds | BetKind::DontComeOdds, Some(5)) => (2, 3),
        (BetKind::DontPassOdds | BetKind::DontComeOdds, Some(6)) => (5, 6),
        (BetKind::Hardway, Some(4)) => (7, 1),
        (BetKind::Hardway, Some(6)) => (9, 1),
        (BetKind::AnySeven, _) => (4, 1),
        (BetKind::AnyCraps, _) => (7, 1),
        (BetKind::Two | BetKind::Twelve, _) => (30, 1),
        (BetKind::Three | BetKind::Eleven, _) => (15, 1),
        (BetKind::Buy, Some(4)) => (2, 1),
        (BetKind::Buy, Some(5)) => (3, 2),
        (BetKind::Buy, Some(6)) => (6, 5),
        (BetKind::Lay, Some(4)) => (1, 2),
        (BetKind::Lay, Some(5)) => (2, 3),
        (BetKind::Lay, Some(6)) => (5, 6),
        (BetKind::Place, Some(4)) => (9, 5),
        (BetKind::Place, Some(5)) => (7, 5),
        (BetKind::Place, Some(6)) => (7, 6),
        _ => (1, 1),
    }
}

/// §4's commission, written out again: 5% of a Buy bet or of a Lay bet's possible win, rounded
/// down and at least 1.
fn fee(bet: Bet, amount: i64) -> i64 {
    let base = match bet.kind {
        BetKind::Buy => amount,
        BetKind::Lay => match bet.number {
            Some(4 | 10) => amount / 2,
            Some(5 | 9) => amount * 2 / 3,
            _ => amount * 5 / 6,
        },
        _ => return 0,
    };
    if amount == 0 { 0 } else { (base / 20).max(1) }
}

/// Whether a bet that won or lost on these dice had any business to.
fn check_decision(s: &Settlement, die1: i64, die2: i64) {
    let total = die1 + die2;
    let won = s.outcome == Outcome::Win;
    let one_roll = match s.bet.kind {
        BetKind::AnySeven => Some(total == 7),
        BetKind::AnyCraps => Some([2, 3, 12].contains(&total)),
        BetKind::Two => Some(total == 2),
        BetKind::Three => Some(total == 3),
        BetKind::Eleven => Some(total == 11),
        BetKind::Twelve => Some(total == 12),
        BetKind::Hardway => {
            let number = s.bet.number.expect("a hardway has a number");
            assert!(total == 7 || total == number, "{s:?} on {die1}+{die2}");
            Some(total == number && die1 == die2)
        }
        _ => None,
    };
    if let Some(wins) = one_roll {
        assert_eq!(won, wins, "{s:?} on {die1}+{die2}");
    }
}

fn check_roll(before: &TableState, after: &TableState, settlements: &[Settlement], total: i64) {
    let mut seen = BTreeSet::new();
    let (mut paid, mut lost, mut taken) = (0, 0, 0);
    for s in settlements {
        assert!(
            seen.insert((s.player.clone(), s.bet)),
            "settled twice: {s:?}"
        );
        assert_eq!(s.amount, before.bet(&s.player, s.bet), "{s:?}");
        assert!(s.amount > 0);
        paid += s.paid;
        taken += s.commission;
        let due = if s.outcome == Outcome::Win {
            fee(s.bet, s.amount)
        } else {
            0
        };
        assert_eq!(s.commission, due, "{s:?}");
        assert!(s.commission <= s.paid, "{s:?}");
        match s.outcome {
            Outcome::Win => {
                let (top, bottom) = pays(before, s.bet, total);
                assert_eq!(s.paid * bottom, s.amount * top, "{s:?} on {total}");
                // A winning Place, Buy, Lay, hardway or line bet stays up (craps spec §4 "After a decision").
                let back = if matches!(
                    s.bet.kind,
                    BetKind::Place
                        | BetKind::Buy
                        | BetKind::Lay
                        | BetKind::Hardway
                        | BetKind::Pass
                        | BetKind::DontPass
                ) {
                    0
                } else {
                    s.amount
                };
                assert_eq!(s.returned, back, "{s:?}");
            }
            Outcome::Lose => {
                lost += s.amount;
                assert_eq!((s.paid, s.returned), (0, 0), "{s:?}");
            }
            Outcome::Returned => assert_eq!((s.paid, s.returned), (0, s.amount), "{s:?}"),
            Outcome::Push | Outcome::Moved => assert_eq!((s.paid, s.returned), (0, 0), "{s:?}"),
        }
    }
    assert_eq!(
        chips(after),
        chips(before) + paid - lost - taken,
        "chips add up"
    );
    // Whatever was not settled is where it was.
    for ((player, bet), amount) in &before.bets {
        if !seen.contains(&(player.clone(), *bet)) {
            assert_eq!(after.bet(player, *bet), *amount);
        }
    }
}

fn check_table(state: &TableState) {
    for seat in &state.seats {
        assert!(seat.bankroll >= 0);
    }
    for ((player, bet), &amount) in &state.bets {
        assert!(amount > 0 && bet.exists(), "{bet:?} {amount}");
        assert!(state.seat(player).is_some());
        assert_eq!(
            amount % step_of(state, *bet),
            0,
            "{bet:?} would not pay whole chips"
        );
        if let Some(flat) = flat_of(*bet) {
            let multiple = match bet.kind {
                BetKind::DontPassOdds | BetKind::DontComeOdds => state.settings.lay_multiple,
                _ => {
                    let number = bet.number.or(state.point).expect("odds have a number");
                    state
                        .settings
                        .odds_multiple(number)
                        .expect("a point number")
                }
            };
            let behind = state.bet(player, flat);
            assert!(behind > 0, "{bet:?} stands alone");
            assert!(
                amount <= multiple * behind,
                "{bet:?} {amount} over {behind}"
            );
        }
    }
}

/// Every offered amount is accepted, and the next one outside the offer is not.
fn check_offers(state: &TableState) {
    for seat in &state.seats {
        for spot in spots() {
            let options = spot_options(state, &seat.player, spot).expect("options");
            if options.removable {
                assert!(set(state, &seat.player, spot, 0).is_ok(), "remove {spot:?}");
            }
            let (Some(low), Some(high)) = (options.low, options.high) else {
                continue;
            };
            assert!(low <= high);
            let middle = low + (high - low) / options.step / 2 * options.step;
            for amount in [low, middle, high] {
                let taken = set(state, &seat.player, spot, amount);
                assert!(taken.is_ok(), "{spot:?} {amount} of {options:?}: {taken:?}");
            }
            for amount in [low - options.step, high + options.step] {
                if amount > 0 && amount != options.amount {
                    let taken = set(state, &seat.player, spot, amount);
                    assert!(taken.is_err(), "{spot:?} {amount} outside {options:?}");
                }
            }
        }
    }
}

/// The action an op stands for on this table, if there is one.
fn action(state: &TableState, op: &Op) -> Option<Action> {
    let name = |i: usize| PLAYERS.get(i).map(|p| (*p).to_owned());
    Some(match *op {
        Op::Roll(die1, die2) => Action::Roll {
            player: state.shooter.clone()?,
            die1,
            die2,
            roll_number: state.roll_number,
        },
        Op::Refill(i) => Action::Refill { player: name(i)? },
        Op::Join(i) => Action::Join { player: name(i)? },
        // One seat stays, so the table keeps its point.
        Op::Leave(i) if state.seats.len() > 1 => Action::Leave { player: name(i)? },
        Op::Leave(_) => return None,
        Op::Bet {
            player,
            kind,
            spot,
            amount,
        } => {
            let player = name(player)?;
            state.seat(&player)?;
            let open: Vec<_> = spots()
                .into_iter()
                .filter_map(|b| Some((b, spot_options(state, &player, b).ok()?)))
                .filter(|(_, o)| o.low.is_some() || o.removable)
                .collect();
            // By kind first, or the six Place spots would crowd out the odds.
            let mut kinds: Vec<BetKind> = open.iter().map(|(b, _)| b.kind).collect();
            kinds.dedup();
            let chosen = *kinds.get(kind % kinds.len().max(1))?;
            let of_kind: Vec<_> = open.iter().filter(|(b, _)| b.kind == chosen).collect();
            let (bet, options) = **of_kind.get(spot % of_kind.len().max(1))?;
            let amount = match (options.low, options.high) {
                (Some(low), Some(high)) if !(options.removable && amount % 5 == 0) => {
                    let steps = usize::try_from((high - low) / options.step + 1).ok()?;
                    low + i64::try_from(amount % steps).ok()? * options.step
                }
                _ => 0,
            };
            Action::SetBet {
                player,
                bet,
                amount,
                roll_number: state.roll_number,
            }
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        // The default looks for a lib.rs above the file, which an integration test has not got.
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/properties.proptest-regressions"
        )))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn the_invariants_hold(settings in settings(), ops in prop::collection::vec(op(), 1..120)) {
        let mut state = table(settings.clone(), &[PLAYERS[0], PLAYERS[1]]);
        for (i, op) in ops.iter().enumerate() {
            let Some(action) = action(&state, op) else { continue };
            let result = apply(&state, &action);
            // Same inputs, same result.
            prop_assert_eq!(&result, &apply(&state, &action));
            let Ok(applied) = result else { continue };
            let after = applied.state;
            match &action {
                Action::SetBet { player, bet, amount, .. } => {
                    let due = if settings.commission == Commission::OnBet {
                        (fee(*bet, *amount) - fee(*bet, state.bet(player, *bet))).max(0)
                    } else {
                        0
                    };
                    prop_assert_eq!(applied.commission, due);
                    prop_assert_eq!(chips(&after), chips(&state) - due);
                }
                Action::Roll { die1, die2, .. } => {
                    check_roll(&state, &after, &applied.settlements, die1 + die2);
                    for s in &applied.settlements {
                        check_decision(s, *die1, *die2);
                    }
                    let taken: i64 = applied.settlements.iter().map(|s| s.commission).sum();
                    prop_assert_eq!(applied.commission, taken);
                }
                Action::Join { .. } => {
                    prop_assert_eq!(chips(&after), chips(&state) + settings.starting_bankroll);
                }
                Action::Refill { player } => {
                    let held = state.seat(player).map_or(0, |s| s.bankroll);
                    let topped = (settings.starting_bankroll - held).max(0);
                    prop_assert_eq!(chips(&after), chips(&state) + topped);
                }
                Action::Leave { player } => {
                    let mine: i64 = state
                        .bets
                        .iter()
                        .filter(|((p, _), _)| p == player)
                        .map(|(_, amount)| amount)
                        .sum();
                    let held = state.seat(player).map_or(0, |s| s.bankroll);
                    prop_assert_eq!(chips(&after), chips(&state) - held - mine);
                }
            }
            state = after;
            check_table(&state);
            // The offers are many; a sample of the tables is enough.
            if i % 7 == 0 {
                check_offers(&state);
            }
        }
    }

    /// The dice do not listen: the point and the shooter depend on the dice alone.
    #[test]
    fn bets_do_not_move_the_point(ops in prop::collection::vec(op(), 1..150)) {
        let mut busy = table(Settings::default(), &[PLAYERS[0], PLAYERS[1]]);
        let mut bare = busy.clone();
        for op in &ops {
            if matches!(op, Op::Join(_) | Op::Leave(_)) {
                continue;
            }
            let Some(action) = action(&busy, op) else { continue };
            let Ok(applied) = apply(&busy, &action) else { continue };
            busy = applied.state;
            if matches!(action, Action::Roll { .. }) {
                bare = apply(&bare, &action).expect("the roll is accepted").state;
            }
            prop_assert_eq!(busy.point, bare.point);
            prop_assert_eq!(&busy.shooter, &bare.shooter);
            prop_assert_eq!(busy.roll_number, bare.roll_number);
        }
    }
}
