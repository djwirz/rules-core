// The bets no shipped strategy makes, through the built package: the numbers are the native ones
// (crates/craps/tests/boundary.rs and rules.rs).
//
//   scripts/build_wasm.sh craps && node --test bindings/craps-wasm/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import { apply_json, expected_loss_json, initSync, new_table_json } from '../pkg/craps_core.js'

initSync({ module: readFileSync(new URL('../pkg/craps_core_bg.wasm', import.meta.url)) })

function ok(text) {
  const value = JSON.parse(text)
  assert.equal(value.ok, true, text)
  return value
}

/** A solo table that takes bets and throws. */
function table(settings) {
  let { state } = ok(new_table_json(JSON.stringify(settings)))
  const apply = (action) => {
    const answer = ok(apply_json(JSON.stringify(state), JSON.stringify(action)))
    state = answer.state
    return answer
  }
  apply({ type: 'join', player: 'p' })
  return {
    bankroll: () => state.seats[0].bankroll,
    bet: (kind, number, amount) =>
      apply({
        type: 'set_bet',
        player: 'p',
        bet: { kind, number },
        amount,
        roll_number: state.roll_number,
      }),
    roll: (die1, die2) =>
      apply({ type: 'roll', player: 'p', die1, die2, roll_number: state.roll_number }),
  }
}

test('buy and lay with commission on placing', () => {
  const t = table({})
  t.roll(3, 3)
  assert.equal(t.bet('buy', 4, 40).commission, 2)
  assert.equal(t.bankroll(), 958)
  const won = t.roll(1, 3)
  assert.deepEqual([won.settlements[0].paid, won.settlements[0].commission], [80, 2])
  assert.equal(t.bankroll(), 1036)
})

test('buy and lay with commission on a win', () => {
  const t = table({ commission: 'on_win' })
  assert.equal(t.bet('lay', 4, 40).commission, 0)
  assert.equal(t.roll(3, 4).commission, 1)
  assert.equal(t.bankroll(), 960 + 20 - 1)
})

test('what buy and lay are expected to lose', () => {
  const loss = (settings, kind, amount) =>
    ok(
      expected_loss_json(JSON.stringify(settings), JSON.stringify({ kind, number: 4 }), amount),
    ).expected_loss_micro
  assert.equal(loss({}, 'buy', 20), 1_000_000)
  assert.equal(loss({ commission: 'on_win' }, 'buy', 20), 333_333)
  assert.equal(loss({ commission: 'on_win' }, 'lay', 40), 666_667)
})
