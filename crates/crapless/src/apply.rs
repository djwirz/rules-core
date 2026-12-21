//! Apply one action to a table: validate it, then return the new state (oracle `apply.py`).

use std::collections::{BTreeMap, BTreeSet};

use crate::actions::{Action, Loose};
use crate::model::{Bet, BetKind, Refusal, Rejection, Seat, Settlement, TableState, add, sub};
use crate::settings::true_odds;
use crate::settle::settle_roll;
use crate::spots::{check_amount, check_open, is_locked};

/// What an accepted action gives back: the new table and what a roll settled.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub state: TableState,
    pub settlements: Vec<Settlement>,
}

fn only(state: TableState) -> Result<Applied, Refusal> {
    Ok(Applied {
        state,
        settlements: Vec::new(),
    })
}

pub fn apply(state: &TableState, action: &Action) -> Result<Applied, Refusal> {
    match action {
        Action::Join { player } => only(join(state, player)?),
        Action::Leave { player } => only(leave(state, player)?),
        Action::Refill { player } => only(refill(state, player)?),
        Action::SetPedantic { player, on } => only(set_pedantic(state, player, *on)?),
        Action::SetBet {
            player,
            bet,
            amount,
            roll_number,
        } => only(set_bet(state, player, bet, *amount, *roll_number)?),
        Action::SetWorking {
            player,
            number,
            working,
            roll_number,
        } => only(set_working(state, player, *number, *working, *roll_number)?),
        Action::PassDice {
            player,
            roll_number,
        } => only(pass_dice(state, player, *roll_number)?),
        Action::Roll {
            player,
            die1,
            die2,
            roll_number,
        } => roll(state, player, *die1, *die2, *roll_number),
    }
}

fn seated<'a>(state: &'a TableState, player: &str) -> Result<&'a Seat, Refusal> {
    state
        .seat(player)
        .ok_or_else(|| Refusal::rule(Rejection::NotSeated, "You are not at this table."))
}

fn current(state: &TableState, roll_number: i64) -> Result<(), Refusal> {
    if roll_number != state.roll_number {
        return Err(Refusal::rule(
            Rejection::StaleRoll,
            "The dice have already been rolled.",
        ));
    }
    Ok(())
}

fn with_bankroll(seats: &[Seat], player: &str, bankroll: i64) -> Vec<Seat> {
    seats
        .iter()
        .map(|s| {
            if s.player == player {
                Seat {
                    bankroll,
                    ..s.clone()
                }
            } else {
                s.clone()
            }
        })
        .collect()
}

/// The next player in seat order, wrapping round.
pub fn left_of(seats: &[Seat], player: &str) -> Result<String, Refusal> {
    let index = seats
        .iter()
        .position(|s| s.player == player)
        .ok_or_else(|| Refusal::malformed("a player is not at the table"))?;
    let next = index.checked_add(1).map_or(0, |n| n % seats.len().max(1));
    seats
        .get(next)
        .map(|s| s.player.clone())
        .ok_or_else(|| Refusal::malformed("no one is at the table"))
}

fn join(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    if state.seat(player).is_some() {
        return Err(Refusal::rule(
            Rejection::AlreadySeated,
            "You already have a seat.",
        ));
    }
    let mut seats = state.seats.clone();
    seats.push(Seat {
        player: player.to_owned(),
        bankroll: state.settings.starting_bankroll,
        pedantic: false,
    });
    // Python's `state.shooter or player`: an empty id counts as no shooter.
    let shooter = match &state.shooter {
        Some(s) if !s.is_empty() => Some(s.clone()),
        _ => Some(player.to_owned()),
    };
    Ok(TableState {
        seats,
        shooter,
        ..state.clone()
    })
}

fn leave(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    seated(state, player)?;
    let locked = state
        .bets
        .keys()
        .any(|(owner, bet)| owner == player && is_locked(state, bet));
    if locked {
        return Err(Refusal::rule(
            Rejection::Locked,
            "Your Pass or Come bet has to be decided first.",
        ));
    }

    // Bets that can be removed leave with the player, as their bankroll does.
    let seats: Vec<Seat> = state
        .seats
        .iter()
        .filter(|s| s.player != player)
        .cloned()
        .collect();
    let mut shooter = state.shooter.clone();
    if shooter.as_deref() == Some(player) {
        shooter = if seats.is_empty() {
            None
        } else {
            Some(left_of(&state.seats, player)?)
        };
    }
    Ok(TableState {
        point: if seats.is_empty() { None } else { state.point },
        seats,
        shooter,
        bets: state
            .bets
            .iter()
            .filter(|((p, _), _)| p != player)
            .map(|(k, v)| (k.clone(), *v))
            .collect(),
        working: state
            .working
            .iter()
            .filter(|(p, _)| p != player)
            .cloned()
            .collect(),
        ..state.clone()
    })
}

fn refill(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    let seat = seated(state, player)?;
    let bankroll = seat.bankroll.max(state.settings.starting_bankroll);
    Ok(TableState {
        seats: with_bankroll(&state.seats, player, bankroll),
        ..state.clone()
    })
}

fn set_pedantic(state: &TableState, player: &str, on: bool) -> Result<TableState, Refusal> {
    // Bets already up are left alone. Only later changes are held to the new minimum.
    seated(state, player)?;
    let seats = state
        .seats
        .iter()
        .map(|s| {
            if s.player == player {
                Seat {
                    pedantic: on,
                    ..s.clone()
                }
            } else {
                s.clone()
            }
        })
        .collect();
    Ok(TableState {
        seats,
        ..state.clone()
    })
}

fn set_bet(
    state: &TableState,
    player: &str,
    bet: &Bet,
    amount: Loose,
    roll_number: i64,
) -> Result<TableState, Refusal> {
    let seat = seated(state, player)?;
    current(state, roll_number)?;
    let amount = match amount {
        Loose::Int(n) if n >= 0 => n,
        _ => {
            return Err(Refusal::rule(
                Rejection::BadAmount,
                "A bet is a whole number of chips.",
            ));
        }
    };

    let held = state.bet(player, bet);
    if amount == held {
        return Ok(state.clone());
    }
    if held != 0 && is_locked(state, bet) {
        return Err(Refusal::rule(
            Rejection::Locked,
            "That bet cannot be changed once it has a point.",
        ));
    }
    if amount > 0 {
        check_open(state, player, bet)?;
        check_amount(state, player, bet, amount)?;
    }
    if sub(amount, held)? > seat.bankroll {
        return Err(Refusal::rule(
            Rejection::NotEnoughChips,
            "You do not have that many chips.",
        ));
    }

    let mut bets = state.bets.clone();
    let mut working = state.working.clone();
    let key = (player.to_owned(), bet.clone());
    if amount > 0 {
        bets.insert(key, amount);
    } else {
        bets.remove(&key);
        if let (BetKind::Place, Some(number)) = (bet.kind, bet.number) {
            working.remove(&(player.to_owned(), number));
        }
    }
    let bankroll = sub(seat.bankroll, sub(amount, held)?)?;
    Ok(TableState {
        seats: with_bankroll(&state.seats, player, bankroll),
        bets,
        working,
        ..state.clone()
    })
}

fn set_working(
    state: &TableState,
    player: &str,
    number: i64,
    on: bool,
    roll_number: i64,
) -> Result<TableState, Refusal> {
    seated(state, player)?;
    current(state, roll_number)?;
    if true_odds(number).is_none() || state.bet(player, &Bet::place(number)) == 0 {
        return Err(Refusal::rule(
            Rejection::NoFlatBet,
            "You have no Place bet on that number.",
        ));
    }
    let mut working = state.working.clone();
    let entry = (player.to_owned(), number);
    if on {
        working.insert(entry);
    } else {
        working.remove(&entry);
    }
    Ok(TableState {
        working,
        ..state.clone()
    })
}

fn pass_dice(state: &TableState, player: &str, roll_number: i64) -> Result<TableState, Refusal> {
    seated(state, player)?;
    current(state, roll_number)?;
    if state.shooter.as_deref() != Some(player) {
        return Err(Refusal::rule(
            Rejection::NotShooter,
            "You do not have the dice.",
        ));
    }
    if state.seats.len() < 2 {
        return Err(Refusal::rule(
            Rejection::NoOneToPassTo,
            "There is no one to pass the dice to.",
        ));
    }
    Ok(TableState {
        shooter: Some(left_of(&state.seats, player)?),
        ..state.clone()
    })
}

fn roll(
    state: &TableState,
    player: &str,
    die1: Loose,
    die2: Loose,
    roll_number: i64,
) -> Result<Applied, Refusal> {
    seated(state, player)?;
    current(state, roll_number)?;
    if state.shooter.as_deref() != Some(player) {
        return Err(Refusal::rule(
            Rejection::NotShooter,
            "Only the shooter rolls.",
        ));
    }
    let (Loose::Int(a), Loose::Int(b)) = (die1, die2) else {
        return Err(Refusal::rule(Rejection::BadDice, "Each die shows 1 to 6."));
    };
    if !(1..=6).contains(&a) || !(1..=6).contains(&b) {
        return Err(Refusal::rule(Rejection::BadDice, "Each die shows 1 to 6."));
    }
    if state.point.is_none() && state.bet(player, &Bet::pass()) == 0 {
        return Err(Refusal::rule(
            Rejection::ShooterNeedsPassBet,
            "Make a Pass bet to come out.",
        ));
    }

    let total = a + b;
    let settled = settle_roll(state, total)?;

    let mut returns: BTreeMap<&str, i64> = BTreeMap::new();
    for s in &settled.settlements {
        let entry = returns.entry(s.player.as_str()).or_insert(0);
        *entry = add(*entry, add(s.paid, s.returned)?)?;
    }
    let mut seats = Vec::with_capacity(state.seats.len());
    for seat in &state.seats {
        let back = returns.get(seat.player.as_str()).copied().unwrap_or(0);
        seats.push(Seat {
            bankroll: add(seat.bankroll, back)?,
            ..seat.clone()
        });
    }

    let seven_out = state.point.is_some() && total == 7;
    let point = match state.point {
        None => {
            if total == 7 {
                None
            } else {
                Some(total)
            }
        }
        Some(p) => {
            if total == 7 || total == p {
                None
            } else {
                Some(p)
            }
        }
    };
    let shooter = if seven_out {
        Some(left_of(&state.seats, player)?)
    } else {
        state.shooter.clone()
    };
    let still_up: BTreeSet<(String, i64)> = state
        .working
        .iter()
        .filter(|(p, n)| settled.bets.contains_key(&(p.clone(), Bet::place(*n))))
        .cloned()
        .collect();

    Ok(Applied {
        state: TableState {
            seats,
            shooter,
            point,
            roll_number: add(state.roll_number, 1)?,
            bets: settled.bets,
            working: still_up,
            ..state.clone()
        },
        settlements: settled.settlements,
    })
}
