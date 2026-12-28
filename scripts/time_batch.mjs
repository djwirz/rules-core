// Times many runs in the WebAssembly package (docs/performance.md), in chunks as a worker would
// ask for them. Build first: scripts/build_wasm.sh craps
//
//   node scripts/time_batch.mjs [runs] [rolls] [chunk]
import { readFileSync } from 'node:fs'

import { batch_json, batch_summary_json, initSync } from '../bindings/craps-wasm/pkg/craps_core.js'

const at = (path) => new URL(`../${path}`, import.meta.url)
initSync({ module: readFileSync(at('bindings/craps-wasm/pkg/craps_core_bg.wasm')) })

const [count = 1000, rolls = 200, chunk = 100] = process.argv.slice(2).map(Number)
const seeds = Array.from({ length: count }, (_, i) => `time-${i}`)

for (const name of ['arnold', 'five-count', 'iron-cross', 'the-111', 'three-point-molly']) {
  const strategy = readFileSync(at(`strategies/${name}.json`), 'utf8')
  const runs = []
  let slowest = 0
  const start = performance.now()
  for (let i = 0; i < count; i += chunk) {
    const before = performance.now()
    const request = { settings: {}, rolls, seeds: seeds.slice(i, i + chunk), curves: i ? 0 : 5 }
    const answer = JSON.parse(batch_json(strategy, JSON.stringify(request)))
    if (!answer.ok) throw new Error(answer.reason)
    runs.push(...answer.runs)
    slowest = Math.max(slowest, performance.now() - before)
  }
  const played = performance.now()
  const summed = JSON.parse(batch_summary_json(JSON.stringify(runs)))
  if (!summed.ok) throw new Error(summed.reason)
  const made = runs.reduce((sum, run) => sum + run.rolls, 0)
  console.log(
    `${name}: ${count} runs, ${made} throws, ${((played - start) / 1000).toFixed(2)} s, ` +
      `slowest chunk ${slowest.toFixed(0)} ms, summary ${(performance.now() - played).toFixed(0)} ms`,
  )
}
