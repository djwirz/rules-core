//! Helpers shared by the integration tests, mirroring crapless's `tests/helpers.py`. Tests may
//! unwrap: a refusal where the test expects an acceptance is a failure with a clear message.
#![allow(dead_code)]

use std::collections::BTreeMap;

use crapless::actions::{Action, Loose};
use crapless::apply::{Applied, apply};
use crapless::model::{Bet, Refusal, Rejection, TableState};
use crapless::settings::{DEFAULT_PLACE_PAYS, Settings};

pub const SHOOTER: &str = "ana";
pub const OTHER: &str = "bo";

pub fn pays() -> BTreeMap<i64, (i64, i64)> {
    DEFAULT_PLACE_PAYS.into_iter().collect()
}

/// The oracle's default settings.
pub fn standard() -> Settings {
    Settings::new(5, 4, 500, 3, pays(), false, 1000).expect("valid settings")
}

pub fn table_with(settings: Settings, players: &[&str]) -> TableState {
    let mut state = TableState::new(settings);
    for player in players {
        state = act(
            &state,
            Action::Join {
                player: (*player).to_owned(),
            },
        );
    }
    state
}

pub fn table() -> TableState {
    table_with(standard(), &[SHOOTER, OTHER])
}

pub fn try_act(state: &TableState, action: Action) -> Result<Applied, Refusal> {
    apply(state, &action)
}

pub fn act(state: &TableState, action: Action) -> TableState {
    try_act(state, action.clone())
        .unwrap_or_else(|e| panic!("{action:?} was refused: {e:?}"))
        .state
}

pub fn set_bet(player: &str, spot: &Bet, amount: i64, roll_number: i64) -> Action {
    Action::SetBet {
        player: player.to_owned(),
        bet: spot.clone(),
        amount: Loose::Int(amount),
        roll_number,
    }
}

pub fn bet_for(state: &TableState, spot: &Bet, amount: i64, player: &str) -> TableState {
    act(state, set_bet(player, spot, amount, state.roll_number))
}

pub fn bet(state: &TableState, spot: &Bet, amount: i64) -> TableState {
    bet_for(state, spot, amount, OTHER)
}

pub fn dice(total: i64) -> (i64, i64) {
    (total / 2, total - total / 2)
}

pub fn roll_dice(state: &TableState, die1: i64, die2: i64) -> Result<Applied, Refusal> {
    let shooter = state.shooter.clone().expect("a shooter");
    try_act(
        state,
        Action::Roll {
            player: shooter,
            die1: Loose::Int(die1),
            die2: Loose::Int(die2),
            roll_number: state.roll_number,
        },
    )
}

pub fn roll(state: &TableState, total: i64) -> Applied {
    let (a, b) = dice(total);
    roll_dice(state, a, b).expect("the roll was accepted")
}

/// Make sure the shooter has the Pass bet they need, then roll.
pub fn come_out(state: &TableState, total: i64) -> Applied {
    let shooter = state.shooter.clone().expect("a shooter");
    let state = if state.bet(&shooter, &Bet::pass()) == 0 {
        bet_for(state, &Bet::pass(), 30, &shooter)
    } else {
        state.clone()
    };
    roll(&state, total)
}

pub fn with_point(state: &TableState, point: i64) -> TableState {
    come_out(state, point).state
}

pub fn pedantic(state: &TableState, on: bool, player: &str) -> TableState {
    act(
        state,
        Action::SetPedantic {
            player: player.to_owned(),
            on,
        },
    )
}

pub fn refused(state: &TableState, spot: &Bet, amount: i64, player: &str) -> Rejection {
    match try_act(state, set_bet(player, spot, amount, state.roll_number)) {
        Err(Refusal::Rule(rejected)) => rejected.code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}
