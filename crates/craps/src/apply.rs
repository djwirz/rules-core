//! Apply one action to a table: validate it, then return the new table.

use std::collections::BTreeMap;

use crate::model::{Bet, Refusal, Rejection, Seat, Settlement, TableState, add, sub};
use crate::settings::charge;
use crate::settle::{point_after, settle_roll};
use crate::spots::{check_change, is_locked, odds_of};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Join {
        player: String,
    },
    Leave {
        player: String,
    },
    /// Top the bankroll back up to the starting bankroll.
    Refill {
        player: String,
    },
    /// Make the chips on one spot total `amount`. 0 takes the bet down.
    SetBet {
        player: String,
        bet: Bet,
        amount: i64,
        roll_number: i64,
    },
    Roll {
        player: String,
        die1: i64,
        die2: i64,
        roll_number: i64,
    },
}

/// What an accepted action gives back: the new table and what a roll settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub state: TableState,
    pub settlements: Vec<Settlement>,
    /// The commission this action took from bankrolls, all players together.
    pub commission: i64,
}

pub fn apply(state: &TableState, action: &Action) -> Result<Applied, Refusal> {
    let only = |state| Applied {
        state,
        settlements: Vec::new(),
        commission: 0,
    };
    match action {
        Action::Join { player } => join(state, player).map(only),
        Action::Leave { player } => leave(state, player).map(only),
        Action::Refill { player } => refill(state, player).map(only),
        Action::SetBet {
            player,
            bet,
            amount,
            roll_number,
        } => {
            set_bet(state, player, *bet, *amount, *roll_number).map(|(state, commission)| Applied {
                commission,
                ..only(state)
            })
        }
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
    if roll_number == state.roll_number {
        Ok(())
    } else {
        Err(Refusal::rule(
            Rejection::StaleRoll,
            "The dice have already been rolled.",
        ))
    }
}

fn with_bankroll(seats: &[Seat], player: &str, bankroll: i64) -> Vec<Seat> {
    seats
        .iter()
        .map(|s| Seat {
            player: s.player.clone(),
            bankroll: if s.player == player {
                bankroll
            } else {
                s.bankroll
            },
        })
        .collect()
}

fn left_of(seats: &[Seat], player: &str) -> Option<String> {
    let index = seats.iter().position(|s| s.player == player)?;
    seats
        .iter()
        .cycle()
        .nth(index.checked_add(1)?)
        .map(|s| s.player.clone())
}

fn join(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    if state.seat(player).is_some() {
        return Err(Refusal::rule(
            Rejection::AlreadySeated,
            "You already have a seat.",
        ));
    }
    let mut next = state.clone();
    next.seats.push(Seat {
        player: player.to_owned(),
        bankroll: state.settings.starting_bankroll,
    });
    next.shooter.get_or_insert_with(|| player.to_owned());
    Ok(next)
}

/// Bets that can be taken down leave with the player, as their bankroll does.
fn leave(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    seated(state, player)?;
    if state
        .bets
        .keys()
        .any(|(owner, bet)| owner == player && is_locked(state, *bet))
    {
        return Err(Refusal::rule(
            Rejection::Locked,
            "Your Pass or Come bet has to be decided first.",
        ));
    }
    let mut next = state.clone();
    next.seats.retain(|s| s.player != player);
    next.bets.retain(|(owner, _), _| owner != player);
    if next.shooter.as_deref() == Some(player) {
        next.shooter = left_of(&state.seats, player).filter(|_| !next.seats.is_empty());
    }
    if next.seats.is_empty() {
        next.point = None;
    }
    Ok(next)
}

fn refill(state: &TableState, player: &str) -> Result<TableState, Refusal> {
    let seat = seated(state, player)?;
    let bankroll = seat.bankroll.max(state.settings.starting_bankroll);
    Ok(TableState {
        seats: with_bankroll(&state.seats, player, bankroll),
        ..state.clone()
    })
}

fn set_bet(
    state: &TableState,
    player: &str,
    bet: Bet,
    amount: i64,
    roll_number: i64,
) -> Result<(TableState, i64), Refusal> {
    let seat = seated(state, player)?;
    current(state, roll_number)?;
    if !bet.exists() {
        return Err(Refusal::rule(Rejection::NoSuchBet, "There is no such bet."));
    }
    if amount < 0 {
        return Err(Refusal::rule(
            Rejection::BadAmount,
            "A bet is a whole number of chips.",
        ));
    }
    let held = state.bet(player, bet);
    if amount == held {
        return Ok((state.clone(), 0));
    }
    if held != 0 && is_locked(state, bet) {
        return Err(Refusal::rule(
            Rejection::Locked,
            "That bet cannot be changed once it has a number.",
        ));
    }
    if amount > 0 {
        check_change(state, player, bet, amount)?;
    }
    let charged = charge(&state.settings, bet, held, amount);
    let mut cost = add(sub(amount, held)?, charged)?;
    if cost > seat.bankroll {
        return Err(Refusal::rule(
            Rejection::NotEnoughChips,
            "You do not have that many chips.",
        ));
    }

    let mut bets = state.bets.clone();
    if amount > 0 {
        bets.insert((player.to_owned(), bet), amount);
    } else {
        bets.remove(&(player.to_owned(), bet));
        // Odds cannot stand alone: they come down with their bet.
        if let Some(odds) = odds_of(bet)
            && let Some(laid) = bets.remove(&(player.to_owned(), odds))
        {
            cost = sub(cost, laid)?;
        }
    }
    let bankroll = sub(seat.bankroll, cost)?;
    let next = TableState {
        seats: with_bankroll(&state.seats, player, bankroll),
        bets,
        ..state.clone()
    };
    Ok((next, charged))
}

fn roll(
    state: &TableState,
    player: &str,
    die1: i64,
    die2: i64,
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
    if !(1..=6).contains(&die1) || !(1..=6).contains(&die2) {
        return Err(Refusal::rule(Rejection::BadDice, "Each die shows 1 to 6."));
    }
    let total = die1 + die2;
    let settled = settle_roll(state, die1, die2)?;

    let mut returns: BTreeMap<&str, i64> = BTreeMap::new();
    for s in &settled.settlements {
        let entry = returns.entry(s.player.as_str()).or_insert(0);
        *entry = add(*entry, sub(add(s.paid, s.returned)?, s.commission)?)?;
    }
    let charged = settled
        .settlements
        .iter()
        .try_fold(0, |sum, s| add(sum, s.commission))?;
    let mut seats = Vec::with_capacity(state.seats.len());
    for seat in &state.seats {
        let back = returns.get(seat.player.as_str()).copied().unwrap_or(0);
        seats.push(Seat {
            player: seat.player.clone(),
            bankroll: add(seat.bankroll, back)?,
        });
    }

    let point = point_after(state.point, total);
    // A seven-out passes the dice to the left.
    let shooter = if state.point.is_some() && total == 7 {
        left_of(&state.seats, player)
    } else {
        state.shooter.clone()
    };
    Ok(Applied {
        state: TableState {
            settings: state.settings.clone(),
            seats,
            shooter,
            point,
            roll_number: add(state.roll_number, 1)?,
            bets: settled.bets,
        },
        settlements: settled.settlements,
        commission: charged,
    })
}
