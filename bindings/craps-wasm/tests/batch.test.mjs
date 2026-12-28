// Many runs in the built package: each is what playing it call by call gives, and the numbers are
// the native ones.
//
//   scripts/build_wasm.sh craps && node --test bindings/craps-wasm/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import {
  apply_json,
  batch_json,
  batch_summary_json,
  compare_json,
  decide_json,
  initSync,
  new_table_json,
  observe_json,
  start_json,
  throw_json,
} from '../pkg/craps_core.js'

initSync({ module: readFileSync(new URL('../pkg/craps_core_bg.wasm', import.meta.url)) })

const strategy = (name) =>
  readFileSync(new URL(`../../../strategies/${name}.json`, import.meta.url), 'utf8')

function ok(text) {
  const value = JSON.parse(text)
  assert.equal(value.ok, true, text)
  return value
}

const batch = (name, request) => ok(batch_json(strategy(name), JSON.stringify(request))).runs

/** One run's bankroll curve, one boundary call at a time. */
function byHand(name, settings, seed, rolls) {
  const json = strategy(name)
  let { state } = ok(new_table_json(JSON.stringify(settings)))
  const apply = (action) => {
    const answer = ok(apply_json(JSON.stringify(state), JSON.stringify(action)))
    state = answer.state
    return answer
  }
  apply({ type: 'join', player: 'p' })
  let { memory } = ok(start_json(json))
  const held = () => state.bets.reduce((sum, b) => sum + b.amount, state.seats[0].bankroll)
  const curve = [held()]
  for (let n = 0; n < rolls; n++) {
    const decision = ok(decide_json(json, JSON.stringify(state), 'p', JSON.stringify(memory)))
    if (decision.short) return { curve, ended: 'short' }
    for (const step of decision.actions) apply(step.action)
    const { die1, die2 } = ok(throw_json(seed, n))
    const { roll } = apply({ type: 'roll', player: 'p', die1, die2, roll_number: n })
    memory = ok(observe_json(json, JSON.stringify(memory), JSON.stringify(roll))).memory
    curve.push(held())
  }
  return { curve, ended: 'rolls' }
}

test('a batch gives what playing each run by hand gives', () => {
  const seeds = ['seed-0', 'seed-1', 'seed-2']
  const settings = { starting_bankroll: 150, max_bet: 12 }
  for (const name of ['arnold', 'five-count', 'iron-cross', 'the-111', 'three-point-molly']) {
    const runs = batch(name, { settings, rolls: 200, seeds, curves: seeds.length })
    runs.forEach((run, i) => {
      const { curve, ended } = byHand(name, settings, seeds[i], 200)
      assert.deepEqual(run.curve, curve, `${name} ${seeds[i]}`)
      assert.equal(run.ended, ended, `${name} ${seeds[i]}`)
    })
  }
})

test('the numbers are the native ones', () => {
  const runs = batch('three-point-molly', {
    settings: {},
    rolls: 200,
    seeds: ['seed-0', 'seed-1', 'seed-2'],
    curves: 0,
  })
  // The literals of crates/craps/tests/batch.rs.
  assert.deepEqual(
    runs.map((r) => [r.end, r.total_bet, r.expected_loss_micro]),
    [
      [830, 2850, 11454545],
      [1055, 2400, 9262626],
      [1480, 2325, 8979798],
    ],
  )
})

test('chunks sum up and compare on the same dice', () => {
  const request = { settings: {}, rolls: 50, seeds: ['a', 'b', 'c', 'd'], curves: 0 }
  const part = (name, seeds) => batch(name, { ...request, seeds })
  const molly = [...part('three-point-molly', ['a', 'b']), ...part('three-point-molly', ['c', 'd'])]
  assert.deepEqual(molly, batch('three-point-molly', request))
  const cross = batch('iron-cross', request)

  const { summary } = ok(batch_summary_json(JSON.stringify(molly)))
  assert.equal(summary.runs, 4)
  const compared = ok(compare_json(JSON.stringify(molly), JSON.stringify(cross)))
  assert.deepEqual(compared.a, summary)
  assert.equal(compared.a_ahead + compared.b_ahead + compared.level, 4)
  assert.equal(compared.difference.total, summary.end.total - compared.b.end.total)
})
