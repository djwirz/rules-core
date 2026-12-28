// The built WebAssembly package over the craps repo's dice lists (strategies/), played as
// crates/craps/tests/strategies.rs plays them, and the same seeded dice as native.
//
//   scripts/build_wasm.sh craps && node --test bindings/craps-wasm/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

import {
  apply_json,
  decide_json,
  initSync,
  new_table_json,
  observe_json,
  rules_version,
  start_json,
  throw_json,
} from '../pkg/craps_core.js'

initSync({ module: readFileSync(new URL('../pkg/craps_core_bg.wasm', import.meta.url)) })

const read = (path) => readFileSync(new URL(`../../../strategies/${path}`, import.meta.url), 'utf8')

const CASES = [
  'arnold',
  'five-count',
  'iron-cross',
  'the-111',
  'the-111-capped',
  'the-111-short',
  'three-point-molly',
]

/** An accepted answer. */
function ok(text) {
  const value = JSON.parse(text)
  assert.equal(value.ok, true, text)
  return value
}

// The case files' name for a spot; line bets take the point as their number there.
function key({ kind, number }, point) {
  const on = number ?? (/^(dont_)?pass/.test(kind) ? point : null)
  return on === null ? kind : `${kind}_${on}`
}

const bets = (state) =>
  Object.fromEntries(state.bets.map((b) => [key(b.bet, state.point), b.amount]))

function play(name) {
  const scenario = JSON.parse(read(`tests/${name}.json`))
  const strategy = read(`${scenario.strategy}.json`)
  const { minimum, maximum, bankroll } = scenario.settings
  let state = ok(
    new_table_json(
      JSON.stringify({ min_bet: minimum, max_bet: maximum, starting_bankroll: bankroll }),
    ),
  ).state
  let memory = ok(start_json(strategy)).memory

  const apply = (action) => {
    const answer = ok(apply_json(JSON.stringify(state), JSON.stringify(action)))
    state = answer.state
    return answer
  }
  const ask = () =>
    ok(decide_json(strategy, JSON.stringify(state), 'p', JSON.stringify(memory)))
  const decide = (want, at) => {
    let answer = ask()
    if (want.short) {
      assert.deepEqual(answer.actions, [], `${at}: all or nothing`)
      const { bet, needed, bankroll } = answer.short
      assert.deepEqual({ bet: key(bet, state.point), needed, bankroll }, want.short, at)
      const before = state.seats[0].bankroll
      apply({ type: 'refill', player: 'p' })
      assert.equal(state.seats[0].bankroll - before, want.added, `${at}: added`)
      answer = ask()
    }
    assert.equal(answer.short, null, at)
    assert.equal(answer.stop, null, at)
    const capped = answer.capped.map((c) => [key(c.bet, state.point), c.asked])
    assert.deepEqual(Object.fromEntries(capped), want.capped ?? {}, `${at}: capped`)
    for (const step of answer.actions) apply(step.action)
  }

  apply({ type: 'join', player: 'p' })
  scenario.rolls.forEach((want, i) => {
    const at = `${name}, roll ${i + 1}`
    decide(want, at)
    assert.deepEqual(bets(state), want.bets, `${at}: bets`)
    assert.equal(state.seats[0].bankroll, want.bankroll_at_throw, `${at}: at the throw`)

    const [die1, die2] = want.dice
    const before = state.point
    const { settlements, roll } = apply({
      type: 'roll',
      player: 'p',
      die1,
      die2,
      roll_number: state.roll_number,
    })
    const results = Object.fromEntries(
      settlements.map((s) => {
        const result =
          s.outcome === 'win'
            ? { win: s.paid }
            : s.outcome === 'lose'
              ? { lose: s.amount }
              : s.outcome === 'moved'
                ? { move: `${s.bet.kind}_${die1 + die2}` }
                : s.outcome
        return [key(s.bet, before), result]
      }),
    )
    // The cases list a Pass bet taking a point as a move; the core only sets the point.
    if (before === null && state.point !== null && 'pass' in want.bets) {
      results.pass = { move: `pass_${state.point}` }
    }
    assert.deepEqual(results, want.results, `${at}: results`)
    assert.deepEqual(bets(state), want.left, `${at}: left`)
    assert.equal(state.seats[0].bankroll, want.bankroll, `${at}: bankroll`)
    assert.equal(state.point, want.point, `${at}: point`)

    memory = ok(observe_json(strategy, JSON.stringify(memory), JSON.stringify(roll))).memory
    if (want.counters) assert.deepEqual(memory, want.counters, `${at}: counters`)
  })

  decide(scenario.next, `${name}, after the last roll`)
  assert.deepEqual(bets(state), scenario.next.bets, `${name}: next bets`)
  assert.equal(state.seats[0].bankroll, scenario.next.bankroll_at_throw, `${name}: next`)
}

for (const name of CASES) test(name, () => play(name))

test('a seed gives the dice it gives natively', () => {
  // The pinned throws of crates/craps/tests/boundary.rs.
  const faces = [...Array(8).keys()].map((n) => {
    const { die1, die2 } = ok(throw_json('craps', n))
    return [die1, die2]
  })
  assert.deepEqual(faces, [[3, 2], [3, 2], [6, 4], [5, 4], [3, 1], [4, 1], [4, 6], [5, 6]])
  assert.equal(rules_version(), 1)
})
