//! The boundary: text in, text out (docs/craps-boundary.md, ADR 0012). Every function answers
//! with an object that has `ok`; a refusal is `{"ok": false, "code", "reason"}`. Pure and total.

use core_common::json::{Value, parse, write};

use crate::batch;
use crate::model::{Refusal, TableState};
use crate::observe::Roll;
use crate::settings::MAX_CHIPS;
use crate::strategy::Strategy;
use crate::{Action, apply, decide, dice, edge, observe, spot_options, wire};

/// What the rules are, for a saved run (craps ADR 0006). A change to what a bet pays or when,
/// or to the dice, raises it. A new kind of bet or setting that leaves every older run replaying
/// as it did does not.
pub const RULES_VERSION: u32 = 1;

fn answer<const N: usize>(
    run: impl FnOnce() -> Result<[(&'static str, Value); N], Refusal>,
) -> String {
    let fields = run().map(|fields| {
        Value::Obj(
            fields
                .into_iter()
                .chain([("ok", Value::Bool(true))])
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    });
    write(&fields.unwrap_or_else(|refusal| {
        let (code, reason) = refusal.parts();
        Value::obj([
            ("ok", Value::Bool(false)),
            ("code", Value::str(code)),
            ("reason", Value::str(reason)),
        ])
    }))
}

fn read(text: &str) -> Result<Value, Refusal> {
    parse(text).map_err(Refusal::malformed)
}

fn strategy_from(text: &str) -> Result<Strategy, Refusal> {
    Strategy::from_value(&read(text)?)
}

/// A new, empty table. `settings` may leave any setting out: `{}` is the default table.
pub fn new_table_json(settings: &str) -> String {
    answer(|| {
        let settings = wire::settings_from_value(&read(settings)?)?;
        let table = TableState::new(settings)?;
        Ok([("state", wire::state_to_value(&table))])
    })
}

/// One action on a state. `roll` is what `observe_json` takes, or `null` if nothing was rolled.
pub fn apply_json(state: &str, action: &str) -> String {
    answer(|| {
        let before = wire::state_from_value(&read(state)?)?;
        let action = wire::action_from_value(&read(action)?)?;
        let applied = apply(&before, &action)?;
        let roll = match action {
            Action::Roll { die1, die2, .. } => wire::roll_to_value(&Roll {
                die1,
                die2,
                point: before.point,
            }),
            _ => Value::Null,
        };
        let settlements = applied.settlements.iter().map(wire::settlement_to_value);
        Ok([
            ("state", wire::state_to_value(&applied.state)),
            ("settlements", Value::Arr(settlements.collect())),
            ("roll", roll),
            ("commission", Value::int(applied.commission)),
        ])
    })
}

/// What `amount` on a spot is expected to lose each time it is decided, in millionths of a chip,
/// commission included.
pub fn expected_loss_json(settings: &str, bet: &str, amount: u32) -> String {
    answer(|| {
        let settings = wire::settings_from_value(&read(settings)?)?;
        settings.check()?;
        let bet = wire::bet_from_value(&read(bet)?)?;
        let amount = i64::from(amount);
        if !(1..=MAX_CHIPS).contains(&amount) {
            return Err(Refusal::malformed("an amount is 1 to 1000000000 chips"));
        }
        let loss = edge::expected_loss(&settings, bet, amount)?;
        // At most 10^9 chips lost in part, so the millionths fit.
        let micro = (loss * 1_000_000.0).round() as i64;
        Ok([("expected_loss_micro", Value::int(micro))])
    })
}

/// What a player may do with one spot.
pub fn spot_options_json(state: &str, player: &str, bet: &str) -> String {
    answer(|| {
        let table = wire::state_from_value(&read(state)?)?;
        let bet = wire::bet_from_value(&read(bet)?)?;
        let options = spot_options(&table, player, bet)?;
        Ok([("options", wire::spot_options_to_value(&options))])
    })
}

/// Check a strategy and give the memory it starts with.
pub fn start_json(strategy: &str) -> String {
    answer(|| {
        let strategy = strategy_from(strategy)?;
        Ok([("memory", wire::memory_to_value(&observe::start(&strategy)))])
    })
}

/// The memory after a throw.
pub fn observe_json(strategy: &str, memory: &str, roll: &str) -> String {
    answer(|| {
        let strategy = strategy_from(strategy)?;
        let memory = wire::memory_from_value(&read(memory)?, &strategy.counters)?;
        let roll = wire::roll_from_value(&read(roll)?)?;
        let after = observe::observe(&strategy, &memory, &roll)?;
        Ok([("memory", wire::memory_to_value(&after))])
    })
}

/// The actions that put on the table what the strategy wants there, or what the bankroll does
/// not cover (`short`), or a bet the rules refuse (`stop`).
pub fn decide_json(strategy: &str, state: &str, player: &str, memory: &str) -> String {
    answer(|| {
        let strategy = strategy_from(strategy)?;
        let table = wire::state_from_value(&read(state)?)?;
        let memory = wire::memory_from_value(&read(memory)?, &strategy.counters)?;
        let decision = decide::decide(&strategy, &table, player, &memory)?;
        Ok(wire::decision_to_values(&decision))
    })
}

/// The throw at `roll_number` (the first is 0) under `seed`.
pub fn throw_json(seed: &str, roll_number: u32) -> String {
    answer(|| {
        let (die1, die2) = dice::throw(seed, roll_number)?;
        Ok([("die1", Value::int(die1)), ("die2", Value::int(die2))])
    })
}

/// One run of a strategy for each seed, in order. Chunks join: the runs of two calls are the
/// runs of one call with both lists of seeds.
pub fn batch_json(strategy: &str, request: &str) -> String {
    answer(|| {
        let strategy = strategy_from(strategy)?;
        let request = wire::request_from_value(&read(request)?)?;
        let runs = batch::batch(&strategy, &request)?;
        let runs = runs.iter().map(wire::run_to_value);
        Ok([("runs", Value::Arr(runs.collect()))])
    })
}

/// What a list of runs comes to. `runs` is the list `batch_json` gave, or several joined.
pub fn batch_summary_json(runs: &str) -> String {
    answer(|| {
        let summary = batch::summarize(&wire::runs_from_value(&read(runs)?)?)?;
        Ok([("summary", wire::summary_to_value(&summary))])
    })
}

/// Two lists of runs over the same seeds, so the same dice: what each comes to, and how they
/// differ seed by seed. The caller gives both the same settings and rolls.
pub fn compare_json(a: &str, b: &str) -> String {
    answer(|| {
        let a = wire::runs_from_value(&read(a)?)?;
        let b = wire::runs_from_value(&read(b)?)?;
        Ok(wire::comparison_to_values(&batch::compare(&a, &b)?))
    })
}
