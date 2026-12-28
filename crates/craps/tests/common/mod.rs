//! Helpers the craps tests share. Not every test uses every one.
#![allow(dead_code)]

use craps::{
    Action, Applied, Bet, BetKind, POINT_NUMBERS, Refusal, Rejection, Settings, TableState, apply,
};

pub const A: &str = "a";
pub const B: &str = "b";

pub fn table(settings: Settings, players: &[&str]) -> TableState {
    let mut state = TableState::new(settings).expect("valid settings");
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

pub fn solo() -> TableState {
    table(Settings::default(), &[A])
}

pub fn act(state: &TableState, action: Action) -> TableState {
    apply(state, &action).expect("the action is accepted").state
}

pub fn set(state: &TableState, player: &str, bet: Bet, amount: i64) -> Result<TableState, Refusal> {
    apply(
        state,
        &Action::SetBet {
            player: player.to_owned(),
            bet,
            amount,
            roll_number: state.roll_number,
        },
    )
    .map(|a| a.state)
}

pub fn bet(state: &TableState, bet: Bet, amount: i64) -> TableState {
    set(state, A, bet, amount).expect("the bet is accepted")
}

/// The code a bet is refused with.
pub fn refused(state: &TableState, bet: Bet, amount: i64) -> Rejection {
    match set(state, A, bet, amount) {
        Err(Refusal::Rule(rejected)) => rejected.code,
        other => panic!("{bet:?} {amount} was not refused: {other:?}"),
    }
}

/// Two dice that make a total.
pub fn dice(total: i64) -> (i64, i64) {
    let first = (total - 6).max(1);
    (first, total - first)
}

pub fn roll_dice(state: &TableState, die1: i64, die2: i64) -> Applied {
    apply(
        state,
        &Action::Roll {
            player: state.shooter.clone().expect("a shooter"),
            die1,
            die2,
            roll_number: state.roll_number,
        },
    )
    .expect("the roll is accepted")
}

pub fn roll(state: &TableState, total: i64) -> Applied {
    let (a, b) = dice(total);
    roll_dice(state, a, b)
}

/// Every spot on the layout.
pub fn spots() -> Vec<Bet> {
    let mut all = Vec::new();
    for kind in BetKind::ALL {
        let numbers = POINT_NUMBERS.map(Some).into_iter().chain([None]);
        all.extend(
            numbers
                .map(|number| Bet { kind, number })
                .filter(|bet| bet.exists()),
        );
    }
    all
}
