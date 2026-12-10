/**
 * Writes `history/inputs.jsonl` for the S7 driver: one `{"fn":"runHistoryScript","args":[script]}`
 * per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`);
 * 2. generated undo scripts (`hand.ts`, seed `SEED`);
 * 3. the converted test traces of the S7 test files (`traces.jsonl`: the `core/traces.jsonl`
 *    graphs of `tests/undo/`, `tests/transfer/` and `mutation-impact.test.ts`), then every k-th S1
 *    script of `core/inputs.jsonl`; each behind an undo manager with marks and a mutation-impact
 *    recorder, and followed by the recorder's readings and the manager's state.
 *
 * A script whose driver output passes `MAX_OUTPUT` is left out, so the recording stays small.
 * The output is a pure function of the inputs: two runs write the same bytes.
 *
 * Usage (Bun): bun rust/parity/scene-graph/history/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { isRecord } from '../core/codec.ts'
import { runHistoryScript } from '../history.ts'
import { generateHistoryScripts, HISTORY_SCRIPTS } from './hand.ts'

const SEED = 20261221
const GENERATED = 150
const GENERATED_LENGTH = 40
const S1_EVERY = 3
const MAX_OUTPUT = 3_000_000

const here = import.meta.dirname

function line(script: string): string {
  return JSON.stringify({ fn: 'runHistoryScript', args: [script] })
}

const PREFIX = [
  { op: 'undoCreate', marks: true },
  { op: 'impactStart', name: 'i' }
]
const SUFFIX = [
  { op: 'impactRead', name: 'i' },
  { op: 'impactLayoutScope', name: 'i' },
  { op: 'undoState' }
]

function scriptOf(row: unknown): unknown[] | undefined {
  if (!isRecord(row)) return undefined
  if (Array.isArray(row.script)) return row.script
  const script = Array.isArray(row.args) ? row.args[0] : undefined
  if (typeof script !== 'string') return undefined
  try {
    const ops: unknown = JSON.parse(script)
    return Array.isArray(ops) ? ops : undefined
  } catch {
    return undefined
  }
}

function rows(file: string): unknown[] {
  return readFileSync(file, 'utf8')
    .split('\n')
    .filter((text) => text !== '')
    .map((text): unknown => JSON.parse(text))
}

const out: string[] = []
for (const script of HISTORY_SCRIPTS) out.push(line(JSON.stringify(script.ops)))
const handCount = out.length
for (const ops of generateHistoryScripts(SEED, GENERATED, GENERATED_LENGTH)) out.push(line(JSON.stringify(ops)))
const generatedCount = out.length - handCount

let traces = 0
for (const row of rows(join(here, 'traces.jsonl'))) {
  const ops = scriptOf(row)
  if (!ops) continue
  out.push(line(JSON.stringify([...PREFIX, ...ops, ...SUFFIX])))
  traces += 1
}
let s1 = 0
rows(join(here, '../core/inputs.jsonl')).forEach((row, index) => {
  const ops = scriptOf(row)
  if (!ops || index % S1_EVERY !== 0) return
  out.push(line(JSON.stringify([...PREFIX, ...ops, ...SUFFIX])))
  s1 += 1
})

const small = out.filter((text) => {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : ''
  return typeof script === 'string' && runHistoryScript(script).length <= MAX_OUTPUT
})
const text = `${small.join('\n')}\n`
writeFileSync(join(here, 'inputs.jsonl'), text)
console.log(
  JSON.stringify({
    lines: small.length,
    leftOutForOutputSize: out.length - small.length,
    bytes: text.length,
    hand: handCount,
    generated: generatedCount,
    traces,
    s1
  })
)
