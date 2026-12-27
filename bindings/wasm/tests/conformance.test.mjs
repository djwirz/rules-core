// The built WebAssembly package over the shared conformance files (docs/slice-8-replay.md §7):
// every golden trace byte for byte, and every malformed case by code, compared as the Rust
// runners compare them (crates/crapless/tests/golden.rs and malformed.rs).
//
//   scripts/build_wasm.sh && node --test bindings/wasm/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

import {
  apply_json,
  initSync,
  new_game_json,
  smallest_bet_json,
  spot_options_json,
} from '../pkg/crapless_core.js'

initSync({ module: readFileSync(new URL('../pkg/crapless_core_bg.wasm', import.meta.url)) })

const conformance = new URL('../../../conformance/', import.meta.url)
const read = (path) => readFileSync(new URL(path, conformance), 'utf8').trim()

// Parsing and re-serialising would not be byte for byte (JavaScript moves keys like "10" ahead
// of "2"), so these cut a JSON object or list into the raw text of its parts.
function parts(json) {
  const out = []
  let depth = 0
  let quoted = false
  let start = 1
  for (let i = 1; i < json.length - 1; i++) {
    const c = json[i]
    if (quoted) {
      if (c === '\\') i++
      else if (c === '"') quoted = false
    } else if (c === '"') quoted = true
    else if (c === '{' || c === '[') depth++
    else if (c === '}' || c === ']') depth--
    else if (c === ',' && depth === 0) {
      out.push(json.slice(start, i))
      start = i + 1
    }
  }
  const last = json.slice(start, -1)
  if (last.trim() !== '') out.push(last)
  return out.map((part) => part.trim())
}

/** An object's members, key to raw value text, in the order written. */
function members(json) {
  assert.equal(json[0], '{', `expected an object: ${json.slice(0, 80)}`)
  return new Map(
    parts(json).map((part) => {
      const [, key, value] = /^("(?:[^"\\]|\\.)*")\s*:\s*([\s\S]*)$/.exec(part)
      return [JSON.parse(key), value]
    }),
  )
}

const object = (map) => `{${[...map].map(([k, v]) => `${JSON.stringify(k)}:${v}`).join(',')}}`

/** The trace's `state` is the table without its settings. */
function withoutSettings(state) {
  const map = members(state)
  assert.ok(map.delete('settings'), 'a state carries its settings')
  return object(map)
}

test('every golden trace, byte for byte', async (t) => {
  const names = readdirSync(new URL('traces/', conformance)).filter((n) => n.endsWith('.json'))
  assert.equal(names.length, 13, 'the set is 13 scenarios')

  for (const name of names.sort()) {
    await t.test(name, () => {
      const trace = members(read(`traces/${name}`))
      const steps = parts(trace.get('steps'))
      assert.ok(steps.length > 0)
      let state = new_game_json(trace.get('settings'))

      steps.forEach((text, index) => {
        const step = members(text)
        const at = `${name} step ${index}`
        const answer = apply_json(state, step.get('action'))
        const out = members(answer)

        if (out.get('ok') === 'true') {
          assert.equal(step.get('result'), '"accepted"', `${at}: result`)
          assert.equal(step.get('code'), 'null', `${at}: code`)
          assert.equal(out.get('events'), step.get('events'), `${at}: events`)
          assert.equal(withoutSettings(out.get('state')), step.get('state'), `${at}: state`)
          // Nothing in the answer goes unchecked: these three members are all of it.
          assert.equal(answer, object(out), `${at}: no stray text`)
          assert.deepEqual([...out.keys()], ['events', 'ok', 'state'], `${at}: members`)
          state = out.get('state')
        } else {
          assert.equal(step.get('result'), '"rejected"', `${at}: result`)
          assert.equal(out.get('code'), step.get('code'), `${at}: code`)
          assert.equal(step.get('events'), '[]', `${at}: a refusal has no events`)
          assert.equal(withoutSettings(state), step.get('state'), `${at}: state is unchanged`)
        }
      })
    })
  }
})

test('every malformed case, by code', async (t) => {
  const file = members(read('malformed.json'))
  const settings = file.get('settings')
  const emptyTable = new_game_json(settings)
  const joined = members(apply_json(emptyTable, '{"player":"ana","type":"join"}'))
  const bases = { settings, empty_table: emptyTable, one_seat: joined.get('state') }

  const build = (spec, name) => {
    if (spec.text !== undefined) return spec.text
    let built = bases[spec.base]
    assert.ok(built !== undefined, `${name}: no base ${spec.base}`)
    for (const [from, to] of spec.edits) {
      const pieces = built.split(from)
      assert.equal(pieces.length, 2, `${name}: ${from} must occur exactly once`)
      built = pieces.join(to)
    }
    return built
  }

  const cases = parts(file.get('cases')).map((text) => JSON.parse(text))
  assert.ok(cases.length >= 60, 'the list has its cases')
  for (const c of cases) {
    await t.test(c.name, () => {
      let answer
      if (c.call === 'new_game_json') answer = new_game_json(build(c.settings, c.name))
      else if (c.call === 'apply_json') {
        answer = apply_json(build(c.state, c.name), build(c.action, c.name))
      } else assert.fail(`no call ${c.call}`)
      const out = JSON.parse(answer)
      assert.equal(out.ok, false, answer)
      assert.equal(out.code, c.code, answer)
      assert.ok(out.reason, 'a reason')
    })
  }
})

// The traces never call these two, so this only shows that they are exported and wired up.
test('the two spot functions', () => {
  const settings = members(read('traces/shooter-turn.json')).get('settings')
  const state = members(
    apply_json(new_game_json(settings), '{"player":"ana","type":"join"}'),
  ).get('state')
  const pass = '{"kind":"pass","number":null}'
  const min = JSON.parse(settings).min_bet

  assert.equal(smallest_bet_json(state, 'ana'), String(min))
  const options = JSON.parse(spot_options_json(state, 'ana', pass))
  assert.equal(options.ok, true)
  assert.equal(options.options.low, min)
  assert.equal(JSON.parse(spot_options_json(state, 'nobody', pass)).code, 'not_seated')
})

// JavaScript strings are UTF-16 and the core takes UTF-8, so a seat id outside ASCII (and one
// outside the Basic Multilingual Plane) has to survive the crossing (spec §8).
test('a non-ASCII seat id crosses unchanged', () => {
  const settings = members(read('traces/shooter-turn.json')).get('settings')
  const out = members(
    apply_json(new_game_json(settings), '{"player":"é🎲","type":"join"}'),
  )
  assert.equal(out.get('ok'), 'true')
  assert.ok(out.get('state').includes('"shooter":"\\u00e9\\ud83c\\udfb2"'), out.get('state'))
})
