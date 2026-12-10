/**
 * Writes `features/inputs.jsonl` for the S5 part-1 driver: one
 * `{"fn":"runFeaturesScript","args":[script]}` per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`), every error path included;
 * 2. generated scripts (`generate.ts`, seed `SEED`);
 * 3. the converted test traces (`core/convert-traces.ts` output) of the test folders of the
 *    ported modules, each followed by a probe of every S5 read on its nodes;
 * 4. the fixture snapshots of `core/inputs.jsonl` (its `loadSnapshot` scripts), each followed by
 *    the same probe on its first `PROBED` nodes;
 * 5. the part-2 hand scripts and generated scripts (`part-two.ts`, seed `SEED_TWO`);
 * 6. the part-3 hand scripts and generated scripts (`part-three.ts`, seed `SEED_THREE`).
 *
 * Probes run the part-1 reads (`probe`), the part-2 reads (`probeTwo`) and the part-3 reads
 * (`probeThree`).
 *
 * Usage (Bun or node with tsx):
 *   bun rust/parity/scene-graph/features/build-inputs.ts <converted traces .jsonl>
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import * as v from 'valibot'

import { runFeaturesScript } from '../features.ts'
import { generateFeatureScripts, probe } from './generate.ts'
import { HAND_SCRIPTS } from './hand.ts'
import { generatePartThreeScripts, partThreeHandScripts, probeThree } from './part-three.ts'
import { generatePartTwoScripts, partTwoHandScripts, probeTwo } from './part-two.ts'

const SEED = 20261211
const GENERATED = 120
const SEED_TWO = 20261212
const GENERATED_TWO = 120
const SEED_THREE = 20261213
const GENERATED_THREE = 120
const PROBED = 30
/** Test folders whose traces exercise the ported modules. */
const TRACE_FOLDERS = [
  'behaviours',
  'design-memory',
  'statuses',
  'plugin-data',
  'icons',
  'figjam',
  'color',
  'shared-styles.test.ts',
  'layout',
  'connectors'
]

const here = import.meta.dirname

const lineSchema = v.object({ args: v.tuple([v.string()]) })
const traceSchema = v.object({ file: v.string(), script: v.array(v.unknown()) })
const outputSchema = v.object({ nodes: v.array(v.object({ id: v.string() })) })

function line(script: unknown[]): string {
  return JSON.stringify({ fn: 'runFeaturesScript', args: [JSON.stringify(script)] })
}

/** Node ids after `script`, from the driver's own output. */
function nodeIds(script: unknown[]): string[] {
  const parsed = v.safeParse(
    v.pipe(v.string(), v.parseJson(), outputSchema),
    runFeaturesScript(JSON.stringify(script))
  )
  return parsed.success ? parsed.output.nodes.map((node) => node.id) : []
}

/** `script` followed by the probe of its first `limit` nodes. */
function probed(script: unknown[], limit: number): unknown[] {
  const ids = nodeIds(script).slice(0, limit)
  return [...script, ...probe(ids), ...probeTwo(ids), ...probeThree(ids)]
}

function parseLines<T>(text: string, schema: v.GenericSchema<unknown, T>): T[] {
  return text
    .split('\n')
    .filter((row) => row.length > 0)
    .flatMap((row) => {
      const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), schema), row)
      return parsed.success ? [parsed.output] : []
    })
}

const tracesPath = process.argv[2]
if (tracesPath === undefined) throw new Error('usage: build-inputs.ts <converted traces .jsonl>')

const lines: string[] = []
for (const script of HAND_SCRIPTS) lines.push(line(script))
for (const script of generateFeatureScripts(SEED, GENERATED)) lines.push(line(script))

for (const trace of parseLines(readFileSync(tracesPath, 'utf8'), traceSchema)) {
  const folder = trace.file.split('/tests/')[1]?.split('/')[0] ?? ''
  if (TRACE_FOLDERS.includes(folder)) lines.push(line(probed(trace.script, PROBED)))
}

const core = readFileSync(join(here, '../core/inputs.jsonl'), 'utf8')
for (const row of parseLines(core, lineSchema)) {
  const script = v.safeParse(v.pipe(v.string(), v.parseJson(), v.array(v.unknown())), row.args[0])
  if (!script.success) continue
  const first = script.output[0]
  if (typeof first !== 'object' || first === null || Reflect.get(first, 'op') !== 'loadSnapshot')
    continue
  lines.push(line(probed([first], PROBED)))
}

for (const script of partTwoHandScripts()) lines.push(line(script))
for (const script of generatePartTwoScripts(SEED_TWO, GENERATED_TWO)) lines.push(line(script))
for (const script of partThreeHandScripts()) lines.push(line(script))
for (const script of generatePartThreeScripts(SEED_THREE, GENERATED_THREE)) lines.push(line(script))

writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
console.log(JSON.stringify({ lines: lines.length }))
