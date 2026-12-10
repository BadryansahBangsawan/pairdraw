/**
 * Writes `variables/inputs.jsonl` for the S3 driver: one `{"fn":"runVariablesScript","args":[script]}`
 * per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`);
 * 2. generated scripts (`generate.ts`, seed `SEED`), then generated formula scripts
 *    (`formulas.ts`, seed `SEED + 1`), token-source scripts (`token-sources.ts`, `SEED + 2`) and
 *    shader uniform binding scripts (`uniforms.ts`, `SEED + 3`);
 * 3. every S1 script of `core/inputs.jsonl` (hand, generated, fixture snapshots and converted
 *    traces) up to `MAX_BYTES`, behind a variable prefix (a collection with two modes and a color
 *    and a number variable) and followed by bindings on the first layers, a mode switch, a
 *    rebinding refresh and `variablesState`.
 *
 * A script whose driver output passes `MAX_OUTPUT` is left out, so the recording stays small.
 * The output is a pure function of the inputs: two runs write the same bytes.
 *
 * Usage (Bun or Node with tsx): bun rust/parity/scene-graph/variables/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { isRecord } from '../core/codec.ts'
import { runVariablesScript } from '../variables.ts'
import { prng } from '../core/generate.ts'
import { generateFormulaScripts } from './formulas.ts'
import { generateVariableScripts } from './generate.ts'
import { generateTokenSourceScripts } from './token-sources.ts'
import { generateUniformScripts } from './uniforms.ts'
import { HAND_SCRIPTS } from './hand.ts'

const SEED = 20261211
const GENERATED = 120
const GENERATED_LENGTH = 25
const FORMULA_SCRIPTS = 80
const FORMULA_LENGTH = 30
const TOKEN_SOURCE_SCRIPTS = 40
const UNIFORM_GENERATED = 60
const UNIFORM_LENGTH = 20
const MAX_BYTES = 30_000_000
const MAX_OUTPUT = 3_000_000

const here = import.meta.dirname

function line(script: string): string {
  return JSON.stringify({ fn: 'runVariablesScript', args: [script] })
}

const PREFIX = [
  { op: 'createCollection', name: 'Theme' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  { op: 'createVariable', name: 'accent', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 0, b: 0, a: 1 } },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: '0:3', value: 8 },
  { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: { r: 0, g: 0, b: 1, a: 1 } }
]

function suffix(): unknown[] {
  const ops: unknown[] = []
  for (const id of ['0:8', '0:9', '0:10', '0:11']) {
    ops.push({ op: 'bindVariable', nodeId: id, field: 'fills/0/color', variableId: '0:6' })
    ops.push({ op: 'bindVariable', nodeId: id, field: 'strokes/0/color', variableId: '0:6' })
    ops.push({ op: 'bindVariable', nodeId: id, field: 'itemSpacing', variableId: '0:7' })
  }
  ops.push({ op: 'updateNode', id: '0:9', changes: { variableModes: { '0:3': '0:5' } } })
  ops.push({ op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' })
  ops.push({ op: 'refreshBoundPaintsIn', id: '0:1' })
  ops.push({ op: 'applyBoundPaintColorsIn', id: '0:1' })
  ops.push({ op: 'variablesState' })
  return ops
}

const out: string[] = []
for (const script of HAND_SCRIPTS) out.push(line(JSON.stringify(script.ops)))
const handCount = out.length

for (const ops of generateVariableScripts(SEED, GENERATED, GENERATED_LENGTH)) out.push(line(JSON.stringify(ops)))
for (const ops of generateFormulaScripts(SEED + 1, FORMULA_SCRIPTS, FORMULA_LENGTH, prng))
  out.push(line(JSON.stringify(ops)))
for (const ops of generateTokenSourceScripts(SEED + 2, TOKEN_SOURCE_SCRIPTS, prng))
  out.push(line(JSON.stringify(ops)))
for (const ops of generateUniformScripts(SEED + 3, UNIFORM_GENERATED, UNIFORM_LENGTH, prng))
  out.push(line(JSON.stringify(ops)))
const generatedCount = out.length - handCount

let used = out.reduce((sum, text) => sum + text.length + 1, 0)
let s1 = 0
let s1Total = 0
for (const text of readFileSync(join(here, '../core/inputs.jsonl'), 'utf8').split('\n')) {
  if (text === '') continue
  s1Total += 1
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : undefined
  if (typeof script !== 'string') continue
  let ops: unknown
  try {
    ops = JSON.parse(script)
  } catch {
    continue
  }
  if (!Array.isArray(ops)) continue
  const wrapped = line(JSON.stringify([...PREFIX, ...ops, ...suffix()]))
  if (used + wrapped.length + 1 > MAX_BYTES) continue
  used += wrapped.length + 1
  out.push(wrapped)
  s1 += 1
}

const small = out.filter((text) => {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : ''
  return typeof script === 'string' && runVariablesScript(script).length <= MAX_OUTPUT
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
    s1: `${s1} of ${s1Total}`
  })
)
