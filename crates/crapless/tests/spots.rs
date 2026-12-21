//! `spot_options` and `smallest_bet`: what a caller may do with a spot (oracle `spots.py`).
//! The cases are crapless's `tests/test_bets.py` rebuilt on this API, plus the property of
//! `tests/test_properties.py` that what is offered is what `apply` accepts, walked over the
//! golden scenarios.

mod common;

use std::fs;
use std::path::PathBuf;

use common::*;
use crapless::actions::Action;
use crapless::json::{Value, parse, write};
use crapless::model::{Bet, POINT_NUMBERS, Rejection};
use crapless::spots::{smallest_bet, spot_options};
use crapless::{new_game_json, smallest_bet_json, spot_options_json, wire};

/// number: smallest Place bet, as usual and in pedantic mode.
const SMALLEST: [(i64, (i64, i64)); 10] = [
    (2, (6, 4)),
    (3, (8, 4)),
    (4, (5, 5)),
    (5, (5, 5)),
    (6, (6, 6)),
    (8, (6, 6)),
    (9, (5, 5)),
    (10, (5, 5)),
    (11, (8, 4)),
    (12, (6, 4)),
];

fn low(state: &crapless::model::TableState, player: &str, spot: &Bet) -> Option<i64> {
    spot_options(state, player, spot)
        .expect("a seated player")
        .low
}

#[test]
fn pedantic_mode_lowers_the_smallest_place_bet() {
    for (number, (usual, lowest)) in SMALLEST {
        for (state, least) in [(table(), usual), (pedantic(&table(), true, OTHER), lowest)] {
            let spot = Bet::place(number);
            assert_eq!(low(&state, OTHER, &spot), Some(least), "place {number}");
            assert_eq!(bet(&state, &spot, least).bet(OTHER, &spot), least);
        }
    }
}

#[test]
fn pedantic_bets_still_go_in_even_multiples() {
    let state = pedantic(&table(), true, OTHER);
    for number in [2, 3, 11, 12] {
        let spot = Bet::place(number);
        let step = pays()[&number].1;
        assert_eq!(refused(&state, &spot, 5, OTHER), Rejection::UnevenAmount);
        assert_eq!(bet(&state, &spot, 4 + step).bet(OTHER, &spot), 4 + step);
    }
}

#[test]
fn pedantic_mode_leaves_pass_come_and_other_players_alone() {
    let state = pedantic(&table(), true, OTHER);
    assert_eq!(low(&state, SHOOTER, &Bet::place(3)), Some(8));
    assert_eq!(
        refused(&state, &Bet::place(3), 4, SHOOTER),
        Rejection::BelowMinimum
    );
    assert_eq!(low(&state, OTHER, &Bet::pass()), Some(5));
    assert_eq!(
        refused(&state, &Bet::pass(), 4, OTHER),
        Rejection::BelowMinimum
    );
    let with_a_point = with_point(&state, 6);
    assert_eq!(
        refused(
            &with_a_point,
            &Bet {
                kind: crapless::model::BetKind::Come,
                number: None
            },
            4,
            OTHER
        ),
        Rejection::BelowMinimum
    );
}

#[test]
fn a_small_bet_stays_and_pays_after_pedantic_mode_is_off() {
    let three = Bet::place(3);
    let state = pedantic(
        &bet(&pedantic(&table(), true, OTHER), &three, 4),
        false,
        OTHER,
    );
    assert_eq!(state.bet(OTHER, &three), 4);

    let options = spot_options(&state, OTHER, &three).unwrap();
    assert_eq!(
        (options.amount, options.low, options.removable),
        (4, Some(8), true)
    );
    assert_eq!(
        bet(&state, &three, 4),
        state,
        "saying the same again changes nothing"
    );
    assert_eq!(bet(&state, &three, 8).bet(OTHER, &three), 8);
    assert_eq!(bet(&state, &three, 0).bet(OTHER, &three), 0);

    let result = roll(&with_point(&state, 6), 3);
    let paid: Vec<i64> = result
        .settlements
        .iter()
        .filter(|s| s.bet == three)
        .map(|s| s.paid)
        .collect();
    assert_eq!(paid, [11]);
    assert_eq!(result.state.bet(OTHER, &three), 4);
}

#[test]
fn a_bigger_bet_cannot_be_lowered_below_the_usual_minimum_once_off() {
    let eleven = Bet::place(11);
    let state = pedantic(
        &bet(&pedantic(&table(), true, OTHER), &eleven, 12),
        false,
        OTHER,
    );
    assert_eq!(refused(&state, &eleven, 4, OTHER), Rejection::BelowMinimum);
}

#[test]
fn smallest_bet_is_the_table_minimum_or_the_pedantic_one() {
    let state = table();
    assert_eq!(smallest_bet(&state, OTHER), 5);
    assert_eq!(smallest_bet(&pedantic(&state, true, OTHER), OTHER), 4);
    assert_eq!(
        smallest_bet(&state, "nobody"),
        5,
        "no seat: the table minimum, as in Python"
    );
}

#[test]
fn a_locked_bet_has_no_range_and_cannot_be_removed() {
    let state = with_point(&bet(&table(), &Bet::pass(), 10), 6);
    let options = spot_options(&state, OTHER, &Bet::pass()).unwrap();
    assert_eq!(
        (options.amount, options.low, options.high, options.removable),
        (10, None, None, false)
    );
}

#[test]
fn an_unseated_player_is_refused() {
    let err = spot_options(&table(), "nobody", &Bet::pass()).unwrap_err();
    match err {
        crapless::model::Refusal::Rule(rejected) => assert_eq!(rejected.code, Rejection::NotSeated),
        other => panic!("expected a rule refusal, got {other:?}"),
    }
}

#[test]
fn the_json_boundary_answers_as_the_reference_core_does() {
    let settings = write(&wire::settings_to_value(&standard()));
    let state = new_game_json(&settings);
    let Value::Obj(f) = parse(&crapless::apply_json(
        &state,
        r#"{"player":"ana","type":"join"}"#,
    ))
    .unwrap() else {
        panic!("not an object")
    };
    let state = write(&f["state"]);

    let pass = r#"{"kind":"pass","number":null}"#;
    assert_eq!(
        spot_options_json(&state, "ana", pass),
        r#"{"ok":true,"options":{"amount":0,"high":500,"low":5,"removable":false,"step":1}}"#
    );
    assert_eq!(
        spot_options_json(&state, "nobody", pass),
        r#"{"code":"not_seated","ok":false,"reason":"You are not at this table."}"#
    );
    assert_eq!(smallest_bet_json(&state, "ana"), "5");
    assert_eq!(smallest_bet_json(&state, "nobody"), "5");
    for (state, bet) in [
        ("", pass),
        (state.as_str(), ""),
        (state.as_str(), r#"{"kind":"pass","number":6}"#),
        ("{}", pass),
    ] {
        let out = spot_options_json(state, "ana", bet);
        assert!(out.contains(r#""code":"malformed""#), "{out}");
    }
    assert!(smallest_bet_json("{", "ana").contains(r#""code":"malformed""#));
}

fn scenario_names() -> Vec<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/scenarios");
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// What is offered is what `apply` accepts: at both ends of each range and just outside it,
/// after every accepted step of every golden scenario.
#[test]
fn offered_amounts_are_the_accepted_ones() {
    let mut checked = 0;
    for name in scenario_names() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/scenarios")
            .join(format!("{name}.json"));
        let scenario = parse(&fs::read_to_string(path).unwrap()).unwrap();
        let Value::Obj(scenario) = scenario else {
            panic!("not an object")
        };
        let mut state = crapless::model::TableState::new(
            wire::settings_from_value(&scenario["settings"]).unwrap(),
        );
        let Value::Arr(actions) = &scenario["actions"] else {
            panic!("no actions")
        };
        for raw in actions {
            let action: Action = wire::action_from_value(raw).unwrap();
            let Ok(applied) = try_act(&state, action) else {
                continue;
            };
            state = applied.state;
            checked += check_offers(&state);
        }
    }
    assert!(checked > 1000, "the walk visited {checked} spots");
}

fn check_offers(state: &crapless::model::TableState) -> usize {
    let mut visited = 0;
    for seat in &state.seats {
        let player = seat.player.as_str();
        let mut spots = vec![
            Bet::pass(),
            Bet {
                kind: crapless::model::BetKind::PassOdds,
                number: None,
            },
            Bet {
                kind: crapless::model::BetKind::Come,
                number: None,
            },
            Bet::place(2),
            Bet::place(3),
            Bet::place(6),
            Bet::come(8),
            Bet {
                kind: crapless::model::BetKind::ComeOdds,
                number: Some(8),
            },
        ];
        spots.extend(
            state
                .bets
                .keys()
                .filter(|(p, _)| p == player)
                .map(|(_, b)| b.clone()),
        );
        spots.sort();
        spots.dedup();
        for spot in spots {
            visited += 1;
            let options = spot_options(state, player, &spot).unwrap();
            let accepted = |amount: i64| {
                try_act(state, set_bet(player, &spot, amount, state.roll_number)).is_ok()
            };
            let step = options.step;
            if options.amount != 0 {
                assert_eq!(
                    accepted(0),
                    options.removable,
                    "{player} {spot:?}: removing"
                );
            }
            let (Some(low), Some(high)) = (options.low, options.high) else {
                for amount in [step, step * 5, 600] {
                    assert!(
                        amount == options.amount || !accepted(amount),
                        "{player} {spot:?}: {amount} has no range"
                    );
                }
                continue;
            };
            assert!(
                accepted(low) && accepted(high),
                "{player} {spot:?}: the ends of {low}..{high}"
            );
            for outside in [low - step, high + step] {
                assert!(
                    outside <= 0 || outside == options.amount || !accepted(outside),
                    "{player} {spot:?}: {outside} is outside {low}..{high}"
                );
            }
            if step > 1 {
                assert!(
                    low + 1 == options.amount || !accepted(low + 1),
                    "{player} {spot:?}: not a multiple"
                );
            }
        }
    }
    visited
}

#[test]
fn every_point_number_has_a_smallest_place_bet_above_zero() {
    for number in POINT_NUMBERS {
        assert!(low(&table(), OTHER, &Bet::place(number)).unwrap() > 0);
    }
}
