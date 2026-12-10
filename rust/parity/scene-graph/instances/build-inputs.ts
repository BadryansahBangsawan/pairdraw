/**
 * Writes `instances/inputs.jsonl` for the S4 driver: one
 * `{"fn":"runInstancesScript","args":[script]}` per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`): instances, components and slots, variables, syncing
 *    and swapping, then the property, slot and override writers; then the S6 variation and
 *    scaling scripts (`variation-scripts.ts`);
 * 2. generated scripts (`generate.ts`): instance scripts (seed `SEED`), then sync scripts (seed
 *    `SYNC_SEED`), then variation scripts (`variation-scripts.ts`, seed `VARIATION_SEED`);
 * 3. every fixture snapshot script of `core/inputs.jsonl` (a `loadSnapshot` first), followed by
 *    the instance, component and slot readers, detaching and new instances on the components,
 *    frames and instances the snapshot holds, then the duplicate slot content repair;
 * 4. every k-th other S1 script of `core/inputs.jsonl`, behind a component `k:1` with two layers
 *    made with `createNodeWithId` (so the S1 ids do not move) and followed by instance operations
 *    on it and on the S1 layers;
 * 5. the converted test traces: `traces.jsonl`, written by `convert-traces.ts`, or the file given
 *    as the argument.
 *
 * A script whose driver output passes `MAX_OUTPUT` is left out, so the recording stays small.
 * The output is a pure function of the inputs: two runs write the same bytes.
 *
 * Usage (Bun): bun rust/parity/scene-graph/instances/build-inputs.ts [converted traces .jsonl]
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { isRecord } from '../core/codec.ts'
import { runInstancesScript } from '../instances.ts'
import { generateInstanceScripts, generateSyncScripts } from './generate.ts'
import { COMPONENT_SCRIPTS, HAND_SCRIPTS, SYNC_SCRIPTS, VARIABLE_SCRIPTS, WRITER_SCRIPTS } from './hand.ts'
import { generateVariationScripts, VARIATION_SCRIPTS } from './variation-scripts.ts'

const SEED = 20261212
const GENERATED = 150
const GENERATED_LENGTH = 30
const SYNC_SEED = 20261213
const SYNC_GENERATED = 100
const SYNC_LENGTH = 40
const VARIATION_SEED = 20261220
const VARIATION_GENERATED = 80
const VARIATION_LENGTH = 25
const S1_EVERY = 3
const MAX_OUTPUT = 3_000_000
const MAX_TRACE_BYTES = 10_000_000

type Op = Record<string, unknown>

const here = import.meta.dirname
const traceFile = process.argv[2] ?? join(here, 'traces.jsonl')

function line(script: string): string {
  return JSON.stringify({ fn: 'runInstancesScript', args: [script] })
}

const READERS = [
  'getMainComponent',
  'instanceMainComponent',
  'owningInstance',
  'takesOwnSize',
  'assignmentOverrideOwner',
  'takeAssignmentOverrideState',
  'replacedComponentLayerId',
  'isReplacedLayer',
  'showsReplacedLayer',
  'isInShownReplacedLayer',
  'walkInstanceSources'
]

const COMPONENT_READERS = [
  'componentPropertyOwners',
  'componentPropertyDefinitions',
  'exposedInstances',
  'instanceExposureIssue',
  'variantSetsAround',
  'instanceSlotFrames'
]
const SLOT_READERS = ['propertyOwner', 'slotPropertyId', 'ownsSlotContent', 'slotOwner', 'canCreateSlot', 'slotScope', 'snapshotSlotClaim']

const readers = (id: string): Op[] => READERS.map((op) => ({ op, id }))

/** Operations on the components and instances a snapshot holds. */
function snapshotSuffix(nodes: unknown[]): Op[] {
  const of = (type: string) =>
    nodes.flatMap((node) =>
      isRecord(node) && node.type === type && typeof node.id === 'string' ? [node.id] : []
    )
  const childrenOf = (id: string) => {
    const node = nodes.find((item) => isRecord(item) && item.id === id)
    return isRecord(node) && Array.isArray(node.childIds) ? node.childIds.filter((c) => typeof c === 'string') : []
  }
  const page = of('CANVAS')[0] ?? ''
  const ops: Op[] = []
  for (const id of of('INSTANCE').slice(0, 6)) {
    ops.push(...readers(id))
    for (const child of childrenOf(id).slice(0, 2)) ops.push(...readers(child))
    ops.push({ op: 'walkInstanceSources', id, strict: true })
    ops.push(...COMPONENT_READERS.map((op) => ({ op, id })))
    const node = nodes.find((item) => isRecord(item) && item.id === id)
    const definitions = isRecord(node) && Array.isArray(node.componentPropertyDefinitions) ? node.componentPropertyDefinitions : []
    for (const definition of definitions.slice(0, 3))
      if (isRecord(definition)) ops.push({ op: 'findComponentPropertyTargets', id, propertyId: definition.id })
  }
  for (const id of [...of('COMPONENT'), ...of('FRAME')].slice(0, 8)) {
    ops.push(...SLOT_READERS.map((op) => ({ op, id })))
  }
  for (const id of of('COMPONENT').slice(0, 4)) {
    ops.push({ op: 'getInstances', componentId: id })
    ops.push({ op: 'canCreateInstance', componentId: id, parent: page })
    ops.push({ op: 'copyInstanceComponentProps', id })
    ops.push({ op: 'createInstance', componentId: id, parent: page })
  }
  for (const id of of('INSTANCE').slice(0, 3)) ops.push({ op: 'detachInstance', id })
  ops.push({ op: 'dropDuplicateSlotContentAssignments' })
  return ops
}

const PREFIX: Op[] = [
  { op: 'createNodeWithId', id: 'k:1', type: 'COMPONENT', parent: '0:2', overrides: { name: 'K', width: 60, height: 30 } },
  { op: 'createNodeWithId', id: 'k:2', type: 'RECTANGLE', parent: 'k:1', overrides: { name: 'k bg', width: 60, height: 30 } },
  { op: 'createNodeWithId', id: 'k:3', type: 'FRAME', parent: 'k:1', overrides: { name: 'k box', x: 5 } }
]

const SUFFIX: Op[] = [
  { op: 'reparentNode', id: '0:3', parent: 'k:3' },
  { op: 'reparentNode', id: '0:4', parent: 'k:1' },
  { op: 'createNodeWithId', id: 'k:9', type: 'INSTANCE', parent: '0:2', overrides: { componentId: 'k:1' } },
  { op: 'populateInstanceChildren', id: 'k:9', componentId: 'k:1' },
  { op: 'createInstance', componentId: 'k:1', parent: '0:2' },
  { op: 'createInstance', componentId: 'k:1', parent: '0:5' },
  { op: 'getInstances', componentId: 'k:1' },
  ...readers('k:9'),
  ...readers('0:3'),
  { op: 'createsComponentCycle', id: 'k:1', parent: '0:3' },
  { op: 'cycleSafeParent', parent: '0:3', ids: ['k:1'] },
  { op: 'detachInstance', id: 'k:9' }
]

function scriptOf(text: string): Op[] | null {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : undefined
  if (typeof script !== 'string') return null
  let ops: unknown
  try {
    ops = JSON.parse(script)
  } catch {
    return null // The S1 inputs hold malformed scripts on purpose; they test S1 alone.
  }
  return Array.isArray(ops) && ops.every(isRecord) ? ops : null
}

const out: string[] = []
for (const script of [...HAND_SCRIPTS, ...COMPONENT_SCRIPTS, ...VARIABLE_SCRIPTS, ...SYNC_SCRIPTS, ...WRITER_SCRIPTS, ...VARIATION_SCRIPTS]) out.push(line(JSON.stringify(script.ops)))
const handCount = out.length

for (const ops of generateInstanceScripts(SEED, GENERATED, GENERATED_LENGTH)) out.push(line(JSON.stringify(ops)))
for (const ops of generateSyncScripts(SYNC_SEED, SYNC_GENERATED, SYNC_LENGTH)) out.push(line(JSON.stringify(ops)))
for (const ops of generateVariationScripts(VARIATION_SEED, VARIATION_GENERATED, VARIATION_LENGTH)) out.push(line(JSON.stringify(ops)))
const generatedCount = out.length - handCount

let snapshots = 0
let s1 = 0
let index = 0
for (const text of readFileSync(join(here, '../core/inputs.jsonl'), 'utf8').split('\n')) {
  if (text === '') continue
  const ops = scriptOf(text)
  if (!ops) continue
  const first = ops[0]
  if (first?.op === 'loadSnapshot' && Array.isArray(first.nodes)) {
    out.push(line(JSON.stringify([...ops, ...snapshotSuffix(first.nodes)])))
    snapshots += 1
    continue
  }
  index += 1
  if (index % S1_EVERY !== 0) continue
  out.push(line(JSON.stringify([...PREFIX, ...ops, ...SUFFIX])))
  s1 += 1
}

let traces = 0
let traceBytes = 0
for (const text of readFileSync(traceFile, 'utf8').split('\n')) {
  if (text === '') continue
  const row: unknown = JSON.parse(text)
  if (!isRecord(row) || !Array.isArray(row.script)) continue
  const converted = line(JSON.stringify(row.script))
  if (traceBytes + converted.length > MAX_TRACE_BYTES) continue
  traceBytes += converted.length
  out.push(converted)
  traces += 1
}

const small = out.filter((text) => {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : ''
  return typeof script === 'string' && runInstancesScript(script).length <= MAX_OUTPUT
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
    snapshots,
    s1,
    traces
  })
)
