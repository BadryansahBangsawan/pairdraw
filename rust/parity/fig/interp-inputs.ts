/**
 * Inputs for the occurrence interpreter ops of `graph.ts` (`interpretOccurrence`,
 * `resolveOccurrencePath`, `materializeComponentClosure`; lane F4): real records of the five
 * fixtures, hand-built documents that reach every branch and thrown error of
 * `instance-overrides/interpret.ts` and its modules, and seeded random documents.
 *
 * A document is a list of Kiwi records (`guid`, `parentIndex`, `type`, ...). Fresh graph ids:
 * `0:0` root, `0:1` page, `0:2` internal page, so the first created node is `0:3`.
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { parseFigBuffer } from '../../../packages/fig/src/archive.ts'
import { encode } from '../scene-graph/core/codec.ts'

type Marked = Record<string, unknown>
type Rng = () => number
type Guid = { sessionID: number; localID: number }

const ROOT = resolve(import.meta.dirname, '../../..')
const UNSET = { sessionID: 4294967295, localID: 4294967295 }
const UNDEF = { $undefined: true }
const NAN = { $num: 'NaN' }

function mulberry32(seed: number): Rng {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const pick = <T>(r: Rng, list: readonly T[]): T => list[Math.floor(r() * list.length)]
const chance = (r: Rng, p: number): boolean => r() < p
const int = (r: Rng, lo: number, hi: number): number => lo + Math.floor(r() * (hi - lo + 1))
const g = (sessionID: number, localID: number): Guid => ({ sessionID, localID })
const gs = (guid: Guid): string => `${guid.sessionID}:${guid.localID}`
const same = (a: Guid, b: Guid): boolean => a.sessionID === b.sessionID && a.localID === b.localID

// =============================================================================================
// A document builder
// =============================================================================================

interface Doc {
  records: Marked[]
  byId: Map<string, Marked>
}

class Builder {
  records: Marked[] = []
  byId = new Map<string, Marked>()
  local = 10
  guid(): Guid {
    return g(1, this.local++)
  }
  add(type: string, parent: Guid, position: string, extra: Marked = {}, guid: Guid = this.guid()): Marked {
    const record: Marked = { guid, parentIndex: { guid: parent, position }, type, name: `${type[0]}${guid.localID}`, ...extra }
    this.records.push(record)
    this.byId.set(gs(guid), record)
    return record
  }
  children(parent: Guid): Marked[] {
    return this.records
      .filter((rec) => same((rec.parentIndex as { guid: Guid }).guid, parent))
      .sort((a, b) => String((a.parentIndex as Marked).position).localeCompare(String((b.parentIndex as Marked).position)))
  }
  doc(): Doc {
    return { records: this.records, byId: this.byId }
  }
}

const POS = 'abcdefghijklmnopqrstuvwxyz'
const pos = (i: number): string => POS[i % 26].repeat(1 + Math.floor(i / 26))

const SIZES = [{ x: 100, y: 40 }, { x: 24, y: 24 }, { x: 320, y: 180 }, { x: 8, y: 8 }, { x: 0, y: 12 }]
const XFORMS = [
  { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 },
  { m00: 1, m01: 0, m02: 12, m10: 0, m11: 1, m12: 8 },
  { m00: 1, m01: 0, m02: 4.5, m10: 0, m11: 1, m12: 30 }
]
const CONSTRAINTS = ['MIN', 'MAX', 'CENTER', 'STRETCH', 'SCALE']
const solid = (a = 1) => ({ type: 'SOLID', color: { r: 1, g: 0.5, b: 0.25, a }, opacity: 1, visible: true })
const shadow = (extra: Marked = {}) => ({ type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 1, y: 2 }, radius: 4, spread: 1, visible: true, blendMode: 'NORMAL', showShadowBehindNode: false, ...extra })
const alias = (s: number, l: number) => ({ value: { alias: { guid: g(s, l) } }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' })
const consume = (field: unknown, data: unknown) => ({ variableField: field, variableData: data })
const lit = (n: number) => ({ value: { floatValue: n }, dataType: 'FLOAT', resolvedDataType: 'FLOAT' })
const mulExpr = (n: number) => ({ value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [alias(1, 5), lit(n)] } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' })

/** Fields a layer of a component may carry, by seed. */
function layerFields(r: Rng, type: string): Marked {
  const f: Marked = {}
  if (chance(r, 0.8)) f.size = pick(r, SIZES)
  if (chance(r, 0.7)) f.transform = pick(r, XFORMS)
  if (chance(r, 0.2)) f.visible = chance(r, 0.7)
  if (chance(r, 0.3)) f.opacity = pick(r, [1, 0.5])
  if (chance(r, 0.3)) f.horizontalConstraint = pick(r, CONSTRAINTS)
  if (chance(r, 0.3)) f.verticalConstraint = pick(r, CONSTRAINTS)
  if (chance(r, 0.15)) f.stackPositioning = 'ABSOLUTE'
  if (chance(r, 0.15)) f.stackChildAlignSelf = 'STRETCH'
  if (chance(r, 0.15)) f.stackChildPrimaryGrow = 1
  if (chance(r, 0.3)) f.fillPaints = [solid()]
  if (chance(r, 0.15)) f.styleIdForFill = { guid: g(1, 3) }
  if (chance(r, 0.2)) f.strokePaints = [solid(0.5)]
  if (chance(r, 0.2)) f.strokeWeight = pick(r, [1, 2, 0.5])
  if (chance(r, 0.15)) f.cornerRadius = pick(r, [2, 4, 8])
  if (chance(r, 0.1)) f.rectangleTopLeftCornerRadius = 3
  if (chance(r, 0.15)) f.dashPattern = [2, 3]
  if (chance(r, 0.25))
    f.effects = [shadow(), shadow({ offset: undefined as unknown }), { type: 'LAYER_BLUR', radius: 6, visible: true }, { type: 'DROP_SHADOW', offset: { x: 2, y: 2 } }].slice(0, int(r, 1, 4)).map((e) => JSON.parse(encode(e)))
  if (chance(r, 0.15)) f.overrideKey = g(77, int(r, 1, 6))
  if (chance(r, 0.1)) f.pluginData = [{ pluginID: 'pairdraw', key: 'primaryAxisAlign', value: 'SPACE_AROUND' }, { pluginID: 'other', key: 'k', value: 'v' }]
  if (type === 'FRAME' || type === 'SYMBOL') {
    if (chance(r, 0.6)) f.stackMode = pick(r, ['HORIZONTAL', 'VERTICAL', 'NONE'])
    if (chance(r, 0.4)) f.stackSpacing = pick(r, [4, 8])
    if (chance(r, 0.3)) f.stackPadding = pick(r, [2, 6])
    if (chance(r, 0.3)) f.stackHorizontalPadding = 5
    if (chance(r, 0.3)) f.stackVerticalPadding = 7
    if (chance(r, 0.2)) f.stackPrimaryAlignItems = pick(r, ['MIN', 'CENTER', 'SPACE_BETWEEN'])
    if (chance(r, 0.2)) f.stackCounterSpacing = 3
    if (chance(r, 0.15)) f.stackPaddingRight = 2
    if (chance(r, 0.15)) f.stackPaddingBottom = 2
  }
  if (type === 'TEXT') {
    f.fontSize = pick(r, [12, 14, 16])
    if (chance(r, 0.6)) f.lineHeight = pick(r, [{ value: 20, units: 'PIXELS' }, { value: 120, units: 'PERCENT' }])
    if (chance(r, 0.5)) f.letterSpacing = pick(r, [{ value: 1, units: 'PIXELS' }, { value: 2, units: 'PERCENT' }])
    f.textData = { characters: pick(r, ['Hello', 'World', '']), ...(chance(r, 0.4) ? { styleOverrideTable: [{ styleID: 1, fontSize: 18, lineHeight: { value: 24, units: 'PIXELS' }, derivedTextData: { layoutSize: { x: 4, y: 5 } } }, { styleID: 2 }] } : {}) }
    if (chance(r, 0.5))
      f.derivedTextData = {
        layoutSize: { x: 50, y: 20 },
        ...(chance(r, 0.4) ? { truncatedHeight: 18 } : {}),
        glyphs: [{ position: { x: 1, y: 2 }, fontSize: 14, firstCharacter: 0 }],
        baselines: [{ position: { x: 0, y: 12 }, width: 40, lineHeight: 20, lineAscent: 12, ...(chance(r, 0.5) ? { lineY: 3 } : {}) }]
      }
    if (chance(r, 0.3)) f.styleIdForText = { guid: g(1, 4) }
    if (chance(r, 0.3)) f.textAutoResize = pick(r, ['HEIGHT', 'WIDTH_AND_HEIGHT'])
    if (chance(r, 0.3)) f.fontName = { family: 'Inter', style: 'Regular', postscript: 'Inter-Regular' }
  }
  if (type === 'VECTOR') {
    f.fillGeometry = [{ windingRule: 'NONZERO', commandsBlob: 0 }]
    if (chance(r, 0.3)) f.strokeGeometry = [{ windingRule: 'NONZERO', commandsBlob: 0 }]
    if (chance(r, 0.3)) f.vectorData = { vectorNetworkBlob: 0, normalizedSize: { x: 10, y: 10 } }
  }
  if (chance(r, 0.1)) f.variableConsumptionMap = { entries: [consume('OPACITY', alias(1, 5)), consume('STACK_SPACING', mulExpr(2))] }
  return f
}

interface Plan {
  b: Builder
  r: Rng
  components: Array<{ guid: Guid; defs: Marked[] }>
  pages: Guid[]
}

/** The guid paths an instance of `component` can address: each descendant, through nested instances. */
function paths(plan: Plan, guid: Guid, depth = 0): Guid[][] {
  const out: Guid[][] = []
  if (depth > 3) return out
  const walk = (parent: Guid, prefix: Guid[]): void => {
    for (const child of plan.b.children(parent)) {
      const own = child.guid as Guid
      const key = child.overrideKey as Guid | undefined
      const segment = key && chance(plan.r, 0.5) ? key : own
      out.push([...prefix, segment])
      const symbol = (child.symbolData as { symbolID?: Guid } | undefined)?.symbolID
      if (symbol && child.type === 'INSTANCE') {
        for (const inner of paths(plan, symbol, depth + 1)) out.push([...prefix, segment, ...inner])
      } else walk(own, [...prefix, segment])
    }
  }
  walk(guid, [])
  return out
}

const PROP_POOL: Array<(r: Rng) => [string, unknown]> = [
  () => ['name', 'Renamed'],
  (r) => ['opacity', pick(r, [0.4, 1])],
  (r) => ['fontSize', pick(r, [10, 20])],
  (r) => ['visible', chance(r, 0.5)],
  () => ['fillPaints', [solid()]],
  () => ['strokePaints', [solid(0.5)]],
  () => ['size', { x: 33, y: 44 }],
  () => ['stackSpacing', 6],
  () => ['cornerRadius', 5],
  () => ['strokeWeight', 3],
  () => ['effects', [shadow()]],
  () => ['textData', { characters: 'Claimed' }],
  () => ['textData', { characters: 'Other', styleOverrideTable: [{ styleID: 1, fontSize: 5 }] }],
  () => ['styleIdForText', { guid: g(1, 4) }],
  () => ['styleIdForFill', { guid: UNSET }],
  () => ['styleIdForEffect', { guid: UNSET }],
  () => ['styleIdForText', { guid: UNSET }],
  () => ['lineHeight', { value: 30, units: 'PIXELS' }],
  () => ['letterSpacing', { value: 2, units: 'PIXELS' }],
  () => ['textDecoration', 'UNDERLINE'],
  () => ['textCase', 'UPPER'],
  () => ['fontName', { family: 'Roboto', style: 'Bold', postscript: 'Roboto-Bold' }],
  () => ['stackPrimaryAlignItems', 'CENTER'],
  () => ['stackJustify', 'MIN'],
  () => ['pluginData', [{ pluginID: 'pairdraw', key: 'x', value: 'y' }]],
  () => ['variableConsumptionMap', { entries: [consume('OPACITY', alias(1, 5)), consume('FONT_SIZE', alias(1, 6))] }],
  () => ['parameterConsumptionMap', { entries: [consume('LINE_HEIGHT', alias(1, 7)), consume('STACK_SPACING', mulExpr(3))] }],
  () => ['variableModeBySetMap', { entries: [{ variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 7) }] }],
  () => ['derivedTextData', { layoutSize: { x: 9, y: 9 } }],
  () => ['stackChildPrimaryGrow', 1],
  () => ['textAutoResize', 'HEIGHT'],
  () => ['dashPattern', [1, 2]],
  () => ['cornerSmoothing', 0.6],
  () => ['locked', true]
]

function overrideProps(r: Rng): Marked {
  const out: Marked = {}
  for (let k = int(r, 1, 3); k > 0; k--) {
    const [key, value] = pick(r, PROP_POOL)(r)
    out[key] = value
  }
  return out
}

function assignmentFor(plan: Plan, r: Rng, def: Marked, valid = true): Marked {
  const id = valid ? def.id : g(1, 9999)
  const type = def.type as string
  const alt = pick(r, plan.components)
  const shape = pick(r, [0, 1, 2])
  if (type === 'BOOL') return { defID: id, ...(shape === 0 ? { value: { boolValue: chance(r, 0.5) } } : { varValue: { value: { boolValue: chance(r, 0.5) } } }) }
  if (type === 'TEXT') return { defID: id, ...(shape === 0 ? { value: { textValue: 'Assigned' } } : shape === 1 ? { value: { textDataValue: { characters: 'Data' } } } : { varValue: { value: { textValue: 'Var' } } }) }
  if (type === 'INSTANCE_SWAP') return { defID: id, ...(shape === 0 ? { value: { guidValue: alt.guid } } : { varValue: { value: { symbolIdValue: { guid: alt.guid } } } }) }
  const content = plan.b.records.filter((rec) => rec.type === 'FRAME' && (rec.parentIndex as { guid: Guid }).guid.sessionID === 2)
  const frame = content.length ? pick(r, content) : undefined
  return { defID: id, varValue: { value: { slotContentIdValue: { guid: frame ? frame.guid : chance(r, 0.5) ? UNSET : g(1, 8888) } } } }
}

/** One component with a random layer tree, property definitions and bound layers. */
function component(plan: Plan, parent: Guid, index: number): void {
  const { b, r } = plan
  const defs: Marked[] = []
  const symbol = b.add('SYMBOL', parent, pos(index), { size: pick(r, SIZES), ...layerFields(r, 'SYMBOL') })
  const guid = symbol.guid as Guid
  const types = ['BOOL', 'TEXT', 'INSTANCE_SWAP', 'SLOT']
  for (let k = int(r, 0, 3); k > 0; k--) {
    const type = pick(r, types)
    const def: Marked = { id: b.guid(), name: `p${k}`, type }
    if (type === 'BOOL') def.initialValue = { boolValue: chance(r, 0.5) }
    if (type === 'TEXT') def.initialValue = chance(r, 0.5) ? { textValue: 'Default' } : { textValue: { characters: 'Chars' } }
    if (type === 'INSTANCE_SWAP') {
      if (plan.components.length && chance(r, 0.7)) def.initialValue = { guidValue: pick(r, plan.components).guid }
      else def.varValue = { value: { symbolIdValue: { guid: g(1, 123456) } } }
      if (chance(r, 0.5)) def.preferredValues = { instanceSwapValues: [{ key: pick(r, ['kA', 'kB', 'kMissing', 'kAmb']), version: pick(r, ['1', undefined as unknown]) }, { key: '' }] }
    }
    if (type === 'SLOT') {
      def.initialValue = { slotContentIdValue: { guid: UNSET } }
      if (chance(r, 0.5)) def.preferredValues = { instanceSwapValues: [{ key: 'kA' }] }
    }
    if (chance(r, 0.15)) def.initialValue = undefined
    defs.push(JSON.parse(encode(def)))
  }
  if (defs.length) symbol.componentPropDefs = defs
  plan.components.push({ guid, defs })
  const fill = (parentGuid: Guid, depth: number): void => {
    const n = int(r, 1, depth === 0 ? 4 : 2)
    for (let i = 0; i < n; i++) {
      const kind = pick(r, ['FRAME', 'FRAME', 'TEXT', 'TEXT', 'ROUNDED_RECTANGLE', 'ELLIPSE', 'VECTOR', 'INSTANCE', 'INSTANCE'])
      if (kind === 'INSTANCE') {
        const others = plan.components.filter((c) => !same(c.guid, guid))
        if (others.length === 0 && !chance(r, 0.05)) continue
        const target = others.length === 0 || chance(r, 0.03) ? plan.components[plan.components.length - 1] : pick(r, others)
        const inst = b.add('INSTANCE', parentGuid, pos(i), { symbolData: { symbolID: target.guid }, ...layerFields(r, 'INSTANCE') })
        placed(plan, inst, target.guid)
        continue
      }
      const node = b.add(kind, parentGuid, pos(i), layerFields(r, kind))
      if (defs.length && chance(r, 0.5)) {
        const def = pick(r, defs)
        const field = { BOOL: 'VISIBLE', TEXT: 'TEXT_DATA', INSTANCE_SWAP: 'OVERRIDDEN_SYMBOL_ID', SLOT: 'SLOT_CONTENT_ID' }[def.type as string]
        node.componentPropRefs = [{ defID: def.id, componentPropNodeField: field, ...(chance(r, 0.1) ? { isDeleted: true } : {}) }]
        if (def.type === 'TEXT' && kind !== 'TEXT') node.type = 'TEXT'
      }
      if (kind === 'FRAME' && depth < 2 && chance(r, 0.5)) fill(node.guid as Guid, depth + 1)
    }
  }
  fill(guid, 0)
}

/** An instance's own saved state: overrides, swaps, assignments, scale, size, derived records. */
function placed(plan: Plan, inst: Marked, target: Guid): void {
  const { r } = plan
  const symbolData = inst.symbolData as Marked
  const all = paths(plan, target)
  const overrides: Marked[] = []
  const comp = plan.components.find((c) => same(c.guid, target))
  const pickPath = (): Guid[] => {
    if (all.length === 0 || chance(r, 0.08)) return [g(1, pick(r, [9000, 9001]))]
    const path = pick(r, all)
    return chance(r, 0.1) ? [target, ...path] : path
  }
  for (let k = int(r, 0, 3); k > 0; k--) {
    const entry: Marked = { guidPath: { guids: pickPath() } }
    const kind = pick(r, ['props', 'props', 'props', 'swap', 'assign'])
    if (kind === 'props') Object.assign(entry, overrideProps(r))
    if (kind === 'swap' && plan.components.length) entry.overriddenSymbolID = pick(r, plan.components).guid
    if (kind === 'assign' && comp && comp.defs.length) entry.componentPropAssignments = [assignmentFor(plan, r, pick(r, comp.defs), chance(r, 0.9))]
    if (chance(r, 0.05)) entry.guidPath = { guids: [] }
    overrides.push(entry)
  }
  if (chance(r, 0.1)) overrides.push({ guidPath: { guids: [target] }, ...overrideProps(r) })
  if (chance(r, 0.08)) overrides.push({ guidPath: { guids: [target] }, overriddenSymbolID: pick(r, plan.components).guid })
  if (overrides.length) symbolData.symbolOverrides = overrides
  if (chance(r, 0.3)) symbolData.uniformScaleFactor = pick(r, [2, 0.5, 1, 1.5, 0, -1, NAN])
  if (comp && comp.defs.length && chance(r, 0.5)) inst.componentPropAssignments = [assignmentFor(plan, r, pick(r, comp.defs))]
  if (chance(r, 0.4)) inst.size = pick(r, SIZES)
  if (chance(r, 0.15)) inst.variableModeBySetMap = { entries: [{ variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 7) }] }
  if (chance(r, 0.3)) {
    inst.derivedSymbolData = [1, 2].map(() => ({
      guidPath: { guids: pickPath() },
      ...(chance(r, 0.6) ? { size: pick(r, SIZES) } : {}),
      ...(chance(r, 0.5) ? { transform: pick(r, XFORMS) } : {}),
      ...(chance(r, 0.3) ? { fontSize: 11, lineHeight: { value: 15, units: 'PIXELS' }, letterSpacing: { value: 1, units: 'PIXELS' } } : {}),
      ...(chance(r, 0.3) ? { derivedTextData: { layoutSize: { x: 3, y: 3 }, glyphs: [], baselines: [] } } : {}),
      ...(chance(r, 0.2) ? { fillGeometry: [{ commandsBlob: 0 }] } : {}),
      ...(chance(r, 0.2) ? { strokeGeometry: [{ commandsBlob: 0 }] } : {}),
      ...(chance(r, 0.2) ? { vectorData: { vectorNetworkBlob: 0 } } : {})
    }))
  }
  if (chance(r, 0.1)) inst.overrideKey = g(77, int(r, 1, 6))
}

/** A random document: components (some in a state group), instances, resources, a text style. */
function randomDoc(seed: number): { doc: Doc; instances: Guid[]; components: Guid[]; page: Guid } {
  const r = mulberry32(seed)
  const b = new Builder()
  const plan: Plan = { b, r, components: [], pages: [] }
  b.add('DOCUMENT', g(0, 0), 'a', {}, g(0, 0))
  const page = g(0, 1)
  b.add('CANVAS', g(0, 0), 'a', {}, page)
  b.add('CANVAS', g(0, 0), 'b', { internalOnly: true }, g(2, 0))
  b.add('TEXT', page, 'z', { type: 'TEXT', styleType: 'TEXT', fontSize: 12, key: 'ts', version: '1' }, g(1, 4))
  b.records[b.records.length - 1].type = 'TEXT'
  b.add('VARIABLE_SET', g(0, 0), 'c', {}, g(1, 6))
  // Slot content frames live on the internal canvas.
  for (let i = 0; i < int(r, 0, 2); i++) {
    const frame = b.add('FRAME', g(2, 0), pos(i), layerFields(r, 'FRAME'), g(2, 100 + i))
    b.add('TEXT', frame.guid as Guid, 'a', layerFields(r, 'TEXT'))
  }
  const count = int(r, 1, 4)
  let state: Guid | null = null
  for (let i = 0; i < count; i++) {
    if (!state && chance(r, 0.25)) state = b.add('FRAME', page, pos(i + 3), { isStateGroup: true, name: 'Group' }).guid as Guid
    const parent = state && chance(r, 0.7) ? state : page
    component(plan, parent, i)
  }
  const instances: Guid[] = []
  for (let i = 0; i < int(r, 1, 4); i++) {
    const target = pick(r, plan.components)
    const inst = b.add('INSTANCE', page, pos(10 + i), { symbolData: { symbolID: target.guid }, ...layerFields(r, 'INSTANCE') })
    placed(plan, inst, target.guid)
    instances.push(inst.guid as Guid)
  }
  // Library resources preferred values name: one unique, one ambiguous.
  if (chance(r, 0.7)) b.add('SYMBOL', page, 'y', { key: 'kA', version: '1' })
  if (chance(r, 0.4)) b.add('SYMBOL', page, 'x', { key: 'kB' })
  if (chance(r, 0.15)) b.add('SYMBOL', page, 'w', { key: 'kAmb', version: '1' }), b.add('SYMBOL', page, 'v', { key: 'kAmb' })
  if (chance(r, 0.05)) b.add('SYMBOL', page, 'u', { key: 'kA', version: '1' })
  if (chance(r, 0.1)) b.records.push({ ...b.records[b.records.length - 1], guid: g(1, 5000), phase: 'REMOVED' })
  if (chance(r, 0.05)) b.records.push({ type: 'FRAME', name: 'no guid' })
  return { doc: b.doc(), instances, components: plan.components.map((c) => c.guid), page }
}

// =============================================================================================
// Ops
// =============================================================================================

const FLAGS = ['derivedBounds', 'onUnresolvedProperty', 'onUnresolvedAssignment', 'onMissingComponent', 'onMissingSlotContent'] as const

function flagsFor(r: Rng, p = 0.5): Marked {
  const out: Marked = {}
  for (const flag of FLAGS) if (chance(r, p)) out[flag] = true
  return out
}

const blobList = [{ $bytes: [1, 2, 3, 4] }]

function wire(records: Marked[]): Marked[] {
  return JSON.parse(encode(JSON.parse(JSON.stringify(records))))
}

export function interpScripts(): unknown[][] {
  const scripts: unknown[][] = []

  // -- seeded random documents ------------------------------------------------------------------
  for (let seed = 1; seed <= 55; seed++) {
    const r = mulberry32(seed * 7919)
    const { doc, instances, components, page } = randomDoc(seed * 104729)
    const records = wire(doc.records)
    const big = records.length > 25
    const ops: unknown[] = []
    ops.push({ op: 'interpretOccurrence', kind: 'instance', id: gs(pick(r, instances)), records, digest: big, ...flagsFor(r, 0.6) })
    ops.push({ op: 'interpretOccurrence', kind: pick(r, ['component', 'component', 'page']), id: gs(pick(r, [...components, page])), records, digest: big, ...flagsFor(r, 0.4) })
    ops.push({ op: 'materializeComponentClosure', parentId: '0:1', id: gs(pick(r, instances)), records, blobs: blobList, digest: big, ...flagsFor(r, 0.8) })
    for (let k = 0; k < 3; k++) ops.push({ op: 'getNode', id: `0:${3 + k}` })
    scripts.push(ops)
  }

  // -- hand-built documents ----------------------------------------------------------------------
  scripts.push(...handBuilt())

  // -- real fixtures ----------------------------------------------------------------------------
  scripts.push(...fixtureScripts())
  return scripts
}

// ---------------------------------------------------------------------------------------------
// Hand-built documents: each reaches one branch or thrown error (see lane-F4.md for the list).
// ---------------------------------------------------------------------------------------------

function rec(local: number, type: string, parent: number | null, extra: Marked = {}, session = 1): Marked {
  return {
    guid: g(session, local),
    ...(parent === null ? {} : { parentIndex: { guid: g(session, parent), position: pos(local) } }),
    type,
    name: `${type[0]}${local}`,
    ...extra
  }
}
const inst = (local: number, parent: number, symbol: number, extra: Marked = {}, symbolData: Marked = {}): Marked =>
  rec(local, 'INSTANCE', parent, { symbolData: { symbolID: g(1, symbol), ...symbolData }, ...extra })

function handBuilt(): unknown[][] {
  const out: unknown[][] = []
  const base = [rec(1, 'CANVAS', null)]
  const frame = (local: number, parent: number, extra: Marked = {}) => rec(local, 'FRAME', parent, { size: { x: 100, y: 50 }, ...extra })
  const text = (local: number, parent: number, extra: Marked = {}) => rec(local, 'TEXT', parent, { size: { x: 40, y: 10 }, fontSize: 12, textData: { characters: 'T' }, ...extra })
  const sym = (local: number, extra: Marked = {}) => rec(local, 'SYMBOL', 1, { size: { x: 100, y: 50 }, ...extra })
  const run = (records: Marked[], id: number | string, kind = 'instance', flags: Marked = {}, closure = false): unknown[] => {
    const ops: unknown[] = [{ op: 'interpretOccurrence', kind, id: typeof id === 'string' ? id : `1:${id}`, records: wire(records), ...flags }]
    if (closure) ops.push({ op: 'materializeComponentClosure', parentId: '0:1', id: `1:${id}`, records: wire(records), blobs: blobList, ...flags }, { op: 'getNode', id: '0:3' }, { op: 'getNode', id: '0:4' })
    return ops
  }
  const all = { derivedBounds: true, onUnresolvedProperty: true, onUnresolvedAssignment: true, onMissingComponent: true, onMissingSlotContent: true }
  const guidPath = (...guids: Array<[number, number]>) => ({ guids: guids.map(([s, l]) => g(s, l)) })

  // expansion basics: a component, an instance, nested content
  const simple = [...base, sym(2, { stackMode: 'HORIZONTAL' }), frame(3, 2), text(4, 3), text(5, 2, { overrideKey: g(77, 1) }), inst(10, 1, 2)]
  out.push([...run(simple, 10, 'instance', {}, true), ...run(simple, 2, 'component'), ...run(simple, 1, 'page'), ...run(simple, 3, 'instance'), ...run(simple, '1:99', 'instance'), ...run(simple, 10, 'bad')])
  out.push([...run(simple, 10, 'component'), ...run(simple, 2, 'instance'), ...run(simple, 1, 'component'), ...run(simple, 10, 'page')])
  // duplicate source ids, removed records, records without ids
  out.push([...run([...simple, rec(4, 'TEXT', 3)], 10), ...run([...simple, { ...rec(4, 'TEXT', 3), phase: 'REMOVED' }], 10), ...run([...simple, { type: 'FRAME' }, { guid: null, type: 'FRAME' }], 10)])

  // property claims
  const claimDoc = (props: Marked, path: Array<[number, number]> = [[1, 4]]) => [...base, sym(2), frame(3, 2), text(4, 3, { styleIdForText: { guid: g(1, 7) }, derivedTextData: { layoutSize: { x: 1, y: 1 } }, pluginData: [{ pluginID: 'pairdraw', key: 'primaryAxisAlign', value: 'SPACE_AROUND' }, { pluginID: 'a', key: 'b' }], fontSize: 12, lineHeight: { value: 10, units: 'PIXELS' }, parameterConsumptionMap: { entries: [consume('FONT_SIZE', alias(1, 8)), consume('FONT_FAMILY', alias(1, 9))] } }), rec(7, 'TEXT', 1, { styleType: 'TEXT', fontSize: 20, fontName: { family: 'X', style: 'Y', postscript: 'XY' }, textDecoration: 'UNDERLINE', variableConsumptionMap: { entries: [consume('FONT_SIZE', alias(1, 5)), consume('LETTER_SPACING', mulExpr(2))] }, key: 'tsk' }), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath(...path), ...props }] })]
  const claimProps: Marked[] = [
    { name: 'n' }, { fontSize: 30 }, { fontSize: 30, lineHeight: { value: 5, units: 'PIXELS' } }, { textDecoration: 'NONE' }, { textCase: 'UPPER', letterSpacing: { value: 2, units: 'PIXELS' } },
    { fontName: { family: 'Q', style: 'R', postscript: 'QR' } }, { styleIdForText: { guid: g(1, 7) }, fontSize: 9 }, { styleIdForText: { guid: UNSET } }, { styleIdForText: { guid: UNSET }, fontSize: 4 },
    { styleIdForFill: { guid: UNSET } }, { styleIdForFill: { guid: UNSET }, fillPaints: [solid()] }, { styleIdForEffect: { guid: UNSET } }, { styleIdForStrokeFill: { guid: UNSET } }, { styleIdForGrid: { guid: UNSET } },
    { textData: { characters: 'new' } }, { textData: { characters: 'T' } }, { derivedTextData: { layoutSize: { x: 2, y: 2 } }, fontSize: 40 }, { stackPrimaryAlignItems: 'CENTER' }, { stackJustify: 'MIN' }, { pluginData: [] },
    { variableConsumptionMap: { entries: [consume('FONT_SIZE', alias(1, 5)), consume('OPACITY', mulExpr(2)), consume('NOT_A_FIELD', alias(1, 5)), consume(undefined, alias(1, 5))] } },
    { parameterConsumptionMap: { entries: [consume('LINE_HEIGHT', alias(1, 5)), consume('FONT_SIZE', alias(1, 6)), consume('FONT_FAMILY', alias(1, 6))] } },
    { variableConsumptionMap: { entries: [consume('OPACITY', { value: { expressionValue: { expressionFunction: 'ADD', expressionArguments: [] } }, dataType: 'EXPRESSION' })] } },
    { variableConsumptionMap: { entries: [consume('OPACITY', { dataType: 'EXPRESSION', value: {} })] } },
    { variableConsumptionMap: { entries: [consume('OPACITY', { value: { expressionValue: { expressionFunction: 'STRINGIFY', expressionArguments: [alias(1, 5)] } }, dataType: 'EXPRESSION' })] } },
    { opacity: 0.5, visible: false, size: { x: 5, y: 6 } }, { effects: [shadow()] }, { variableModeBySetMap: { entries: [] } }, {}, { name: UNDEF }, { fontSize: NAN }, { lineHeight: { value: 5, units: 'PIXELS' }, letterSpacing: { value: 2, units: 'PERCENT' } }
  ]
  for (let i = 0; i < claimProps.length; i += 6) out.push(claimProps.slice(i, i + 6).flatMap((props) => run(claimDoc(props), 10, 'instance', all)))
  // unresolved and ambiguous paths, stale targets, targets that are the owner
  const missing = claimDoc({ name: 'x' }, [[1, 99]])
  const ambiguous = [...base, sym(2), text(3, 2, { overrideKey: g(77, 1) }), text(4, 2, { overrideKey: g(77, 1) }), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: { guids: [g(77, 1)] }, name: 'x' }] })]
  const rootKey = [...base, sym(2, { overrideKey: g(77, 9) }), text(3, 2), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: { guids: [g(77, 9), g(1, 3)] }, name: 'x' }, { guidPath: { guids: [g(1, 2)] }, name: 'self' }] })]
  out.push([...run(missing, 10, 'instance', {}), ...run(missing, 10, 'instance', { onUnresolvedProperty: true }), ...run(ambiguous, 10, 'instance', {}), ...run(ambiguous, 10, 'instance', { onUnresolvedProperty: true }), ...run(rootKey, 10, 'instance', {}, true)])

  // nested instances: paths through nested instances, swaps, stale layers after a swap
  const nested = [...base, sym(2), text(3, 2), text(4, 2), sym(5), inst(6, 5, 2), text(7, 5), sym(8), inst(9, 8, 5), text(20, 8), inst(30, 1, 8, {}, { symbolOverrides: [{ guidPath: guidPath([1, 9], [1, 6], [1, 3]), name: 'deep' }, { guidPath: guidPath([1, 9], [1, 6], [1, 4]), visible: false }, { guidPath: guidPath([1, 20]), name: 'twenty' }] })]
  out.push([...run(nested, 30, 'instance', all, true), ...run(nested, 8, 'component', all)])
  const swapped = (path: Array<[number, number]>, extra: Marked = {}) => [...base, sym(2), text(3, 2, { overrideKey: g(77, 3) }), sym(4), text(5, 4), frame(6, 4), sym(7), inst(8, 7, 2), inst(10, 1, 7, {}, { symbolOverrides: [{ guidPath: guidPath([1, 8]), overriddenSymbolID: g(1, 4) }, { guidPath: guidPath(...path), name: 'late', ...extra }] })]
  for (const path of [[[1, 8], [1, 3]], [[1, 8], [1, 5]], [[1, 8], [1, 6]], [[1, 8], [1, 99]], [[1, 8], [77, 3]]] as Array<Array<[number, number]>>)
    out.push([...run(swapped(path), 10, 'instance', {}), ...run(swapped(path), 10, 'instance', all, true)])
  // swap targets: not an instance, the root itself by key, a missing component
  const swapFrame = [...base, sym(2), frame(3, 2), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 3]), overriddenSymbolID: g(1, 2) }] })]
  const swapRoot = [...base, sym(2), text(3, 2), sym(4), text(5, 4), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 4) }, { guidPath: guidPath([1, 4], [1, 5]), name: 'via new key' }] }), inst(11, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 2) }] })]
  const swapMissing = [...base, sym(2), text(3, 2), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 77) }, { guidPath: guidPath([1, 3]), name: 'x' }] })]
  out.push([...run(swapFrame, 10, 'instance', {}), ...run(swapFrame, 10, 'instance', all), ...run(swapRoot, 10, 'instance', all, true), ...run(swapRoot, 11, 'instance', all), ...run(swapMissing, 10, 'instance', {}), ...run(swapMissing, 10, 'instance', { onMissingComponent: true }, true)])
  out.push([...run([...base, inst(10, 1, 77)], 10, 'instance', {}), ...run([...base, inst(10, 1, 77)], 10, 'instance', { onMissingComponent: true }, true)])
  // cycles: a component holding an instance of itself, and of each other
  const cyc = [...base, sym(2), inst(3, 2, 2), sym(4), inst(5, 4, 6), sym(6), inst(7, 6, 4), inst(10, 1, 4)]
  out.push([...run(cyc, 10, 'instance', {}), ...run(cyc, 2, 'component', {}), ...run(cyc, 4, 'component', {}, false)])

  // component properties: every binding kind, rank and superseded values
  const props = (type: string, initialValue: Marked | undefined, extra: Marked = {}) => ({ id: g(1, 50), name: 'p', type, ...(initialValue ? { initialValue } : {}), ...extra })
  const bound = (field: string, kind = 'TEXT', ref: Marked = {}) => [...base, sym(2, { componentPropDefs: [props(kind, kind === 'BOOL' ? { boolValue: true } : { textValue: 'Def' })] }), kind === 'TEXT' || field === 'TEXT_DATA' ? text(3, 2, { componentPropRefs: [{ defID: g(1, 50), componentPropNodeField: field, ...ref }] }) : frame(3, 2, { componentPropRefs: [{ defID: g(1, 50), componentPropNodeField: field, ...ref }] })]
  const assign = (values: Marked[], extraDefs: Marked[] = []) => [...base, sym(2, { componentPropDefs: [props('TEXT', { textValue: 'Def' }), ...extraDefs] }), text(3, 2, { componentPropRefs: [{ defID: g(1, 50), componentPropNodeField: 'TEXT_DATA' }] }), inst(10, 1, 2, { componentPropAssignments: values })]
  const textValues: Marked[][] = [[{ defID: g(1, 50), value: { textValue: 'A' } }], [{ defID: g(1, 50), value: { textValue: { characters: 'B' } } }], [{ defID: g(1, 50), value: { textDataValue: { characters: 'C' } } }], [{ defID: g(1, 50), varValue: { value: { textValue: 'D' } } }], [{ defID: g(1, 50), varValue: { value: { textDataValue: { characters: 'E' } } } }], [{ defID: g(1, 50), value: { textValue: 'T' } }], [{ defID: g(1, 50), value: {} }], [{ value: { textValue: 'x' } }], [{ defID: g(1, 50), value: { textValue: 'A' } }, { defID: g(1, 50), value: { textValue: 'Z' } }], [{ defID: g(1, 51), value: { textValue: 'A' } }]]
  out.push(textValues.flatMap((values) => run(assign(values), 10, 'instance', all)))
  out.push([...run(bound('VISIBLE', 'BOOL'), 2, 'component'), ...run(bound('VISIBLE', 'TEXT'), 2, 'component'), ...run(bound('TEXT_DATA', 'TEXT', { isDeleted: true }), 2, 'component'), ...run(bound('NOPE', 'TEXT'), 2, 'component'), ...run(bound('TEXT_DATA', 'BOOL'), 2, 'component')])
  const swapDef = [props('INSTANCE_SWAP', { guidValue: g(1, 6) }, { preferredValues: { instanceSwapValues: [{ key: 'kA', version: '1' }, { key: 'kB' }, { key: 'kA' }, { key: 'zzz' }] } })]
  const swapDoc = (values: Marked[], extra: Marked[] = []) => [...base, sym(2, { componentPropDefs: swapDef }), inst(3, 2, 6, { componentPropRefs: [{ defID: g(1, 50), componentPropNodeField: 'OVERRIDDEN_SYMBOL_ID' }] }), sym(6), text(7, 6), sym(8, { name: 'Other' }), text(9, 8), rec(30, 'SYMBOL', 1, { key: 'kA', version: '1' }), rec(31, 'SYMBOL', 1, { key: 'kB' }), inst(10, 1, 2, { componentPropAssignments: values }), ...extra]
  out.push([...run(swapDoc([]), 10, 'instance', all, true), ...run(swapDoc([{ defID: g(1, 50), value: { guidValue: g(1, 8) } }]), 10, 'instance', all, true), ...run(swapDoc([{ defID: g(1, 50), varValue: { value: { symbolIdValue: { guid: g(1, 8) } } } }]), 10, 'instance', all, true), ...run(swapDoc([{ defID: g(1, 50), value: { guidValue: g(1, 6) } }]), 10, 'instance', all, true), ...run(swapDoc([{ defID: g(1, 50), value: { guidValue: g(1, 77) } }]), 10, 'instance', all, true), ...run(swapDoc([{ defID: g(1, 50), value: { guidValue: g(1, 77) } }]), 10, 'instance', {}, false)])
  out.push([...run(swapDoc([], [rec(32, 'SYMBOL', 1, { key: 'kA', version: '1' })]), 10, 'instance', all, true), ...run(swapDoc([], [rec(32, 'SYMBOL', 1, { key: 'kA' })]), 10, 'instance', all, true), ...run(swapDoc([], [rec(32, 'SYMBOL', 1, { key: 'kB' })]), 10, 'instance', all, true)])
  // the swapped instance keeps or loses its name and paint
  out.push([...run(swapDoc([{ defID: g(1, 50), value: { guidValue: g(1, 8) } }], []), 10, 'instance', all), ...run([...base, sym(2, { fillPaints: [solid()], styleIdForFill: { guid: g(1, 3) } }), sym(4, { fillPaints: [solid(0.5)], name: 'Four' }), inst(10, 1, 2, { fillPaints: [solid(0.1)], styleIdForFill: { guid: g(1, 3) }, name: 'own' }, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 4) }] }), inst(11, 1, 2, { name: 'Named' }, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 4) }] })], 10, 'instance', all), ...run([...base, sym(2), sym(4, { name: 'Four' }), inst(11, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 2]), overriddenSymbolID: g(1, 4) }] })], 11, 'instance', all)])
  // slots: content frames, defaults, missing content, assigned content
  const slot = (content: Marked, defs: Marked[] = []) => [...base, rec(60, 'CANVAS', null, {}, 2), frame(61, 60, {}), ...[text(62, 61, {})].map((t) => ({ ...t, guid: g(2, 62), parentIndex: { guid: g(2, 61), position: 'a' } })), { ...frame(61, 60, {}), guid: g(2, 61), parentIndex: { guid: g(2, 60), position: 'a' } }, sym(2, { componentPropDefs: [{ id: g(1, 50), name: 's', type: 'SLOT', initialValue: { slotContentIdValue: { guid: UNSET } } }, ...defs] }), frame(3, 2, { componentPropRefs: [{ defID: g(1, 50), componentPropNodeField: 'SLOT_CONTENT_ID' }] }), text(4, 3), inst(10, 1, 2, { componentPropAssignments: [{ defID: g(1, 50), varValue: { value: { slotContentIdValue: content } } }] })].filter((x, i, list) => list.findIndex((y) => JSON.stringify(y.guid) === JSON.stringify(x.guid)) === i)
  for (const content of [{ guid: g(2, 61) }, { guid: UNSET }, { guid: g(2, 999) }, {}, { guid: g(2, 61) }])
    out.push([...run(slot(content), 10, 'instance', all, true), ...run(slot(content), 10, 'instance', {}), ...run(slot(content), 10, 'instance', { onMissingSlotContent: true })])

  // scale, placed size and constraints
  const scaleDoc = (scale: unknown, extra: Marked = {}, size: Marked | undefined = { x: 200, y: 100 }) => [...base, sym(2, { size: { x: 100, y: 50 }, stackSpacing: 4, stackPadding: 2, strokeWeight: 1, cornerRadius: 3, dashPattern: [1, 2], effects: [shadow(), { type: 'LAYER_BLUR', radius: 3 }], variableConsumptionMap: { entries: [consume('STACK_SPACING', alias(1, 5)), consume('OPACITY', alias(1, 5))] } }), frame(3, 2, { transform: { m00: 1, m01: 0, m02: 10, m10: 0, m11: 1, m12: 5 }, size: { x: 20, y: 20 }, horizontalConstraint: 'SCALE', verticalConstraint: 'MAX', stackPositioning: 'ABSOLUTE' }), text(4, 3, { horizontalConstraint: 'CENTER', verticalConstraint: 'STRETCH', lineHeight: { value: 20, units: 'PIXELS' }, letterSpacing: { value: 2, units: 'PERCENT' }, textData: { characters: 'x', styleOverrideTable: [{ styleID: 1, fontSize: 9, lineHeight: { value: 3, units: 'PIXELS' } }] }, derivedTextData: { layoutSize: { x: 10, y: 10 }, truncatedHeight: 8, glyphs: [{ position: { x: 1, y: 1 }, fontSize: 12 }], baselines: [{ position: { x: 0, y: 1 }, width: 5, lineHeight: 6, lineAscent: 7, lineY: 2 }] } }), rec(5, 'VECTOR', 2, { size: { x: 10, y: 10 }, transform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }, horizontalConstraint: 'STRETCH' }), inst(10, 1, 2, { ...(size ? { size } : {}), ...extra }, { uniformScaleFactor: scale })]
  for (const scale of [2, 0.5, 1, 0, -1, NAN, { $num: 'Infinity' }, undefined as unknown])
    out.push([...run(scaleDoc(scale), 10, 'instance', all), ...run(scaleDoc(scale, {}, undefined), 10, 'instance', all)])
  out.push([...run(scaleDoc(2, { stackMode: 'HORIZONTAL' }), 10, 'instance', all), ...run(scaleDoc(1, { stackMode: 'VERTICAL' }), 10, 'instance', all), ...run(scaleDoc(1, { stackMode: 'NONE', variableConsumptionMap: { entries: [consume('OPACITY', mulExpr(2))] } }), 10, 'instance', all, true)])
  // derived records, with the owner itself, a replaced layer and a missing path
  const derivedDoc = (entries: Marked[]) => [...base, sym(2), frame(3, 2), text(4, 3), rec(5, 'VECTOR', 3, {}), inst(10, 1, 2, { size: { x: 100, y: 50 }, derivedSymbolData: entries })]
  const entry = (guids: Array<[number, number]>, extra: Marked) => ({ guidPath: { guids: guids.map(([s, l]) => g(s, l)) }, ...extra })
  out.push([
    ...run(derivedDoc([entry([[1, 4]], { size: { x: 9, y: 9 }, transform: { m00: 1, m01: 0, m02: 3, m10: 0, m11: 1, m12: 4 }, fontSize: 7, lineHeight: { value: 9, units: 'PIXELS' }, letterSpacing: { value: 1, units: 'PIXELS' }, derivedTextData: { layoutSize: { x: 1, y: 1 } } }), entry([[1, 5]], { fillGeometry: [{ commandsBlob: 0 }], strokeGeometry: [{ commandsBlob: 0 }], vectorData: { vectorNetworkBlob: 0 } })]), 10, 'instance', all, true),
    ...run(derivedDoc([entry([[1, 2]], { size: { x: 1, y: 1 } }), entry([], { size: { x: 1, y: 1 } }), { size: { x: 1, y: 1 } }, entry([[1, 77]], { size: { x: 1, y: 1 } }), entry([[1, 3]], {})]), 10, 'instance', all),
    ...run(derivedDoc([entry([[1, 77]], { size: { x: 1, y: 1 } })]), 10, 'instance', { derivedBounds: true }),
    ...run(derivedDoc([entry([[1, 77]], { size: { x: 1, y: 1 } })]), 10, 'instance', { derivedBounds: true, onUnresolvedProperty: true }),
    ...run(derivedDoc([entry([[1, 4]], { size: { x: 9, y: 9 } })]), 10, 'instance', {})
  ])
  // state groups name their variants
  const states = [...base, frame(2, 1, { isStateGroup: true, name: 'Button' }), rec(3, 'SYMBOL', 2, { name: 'State=A' }), rec(4, 'SYMBOL', 2, { name: 'State=B' }), inst(10, 1, 3), inst(11, 1, 3, { name: 'x' }), rec(12, 'FRAME', 3, {}), inst(13, 12, 4)]
  out.push([...run(states, 10, 'instance', all), ...run(states, 3, 'component', all), ...run(states, 4, 'component', all), ...run(states, 13, 'instance', all), ...run(states, 11, 'instance', all, true)])
  // the mode on a placed instance, plain containers, resources that clash
  out.push([...run([...base, sym(2), inst(10, 1, 2, { variableModeBySetMap: { entries: [] } })], 10, 'instance', all), ...run([...base, rec(2, 'FRAME', 1, {}), rec(3, 'FRAME', 2, {}), rec(4, 'TEXT', 3, {})], 1, 'page', all)])
  out.push([...run([...simple, rec(40, 'SYMBOL', 1, { key: 'k', version: 'v' }), rec(41, 'SYMBOL', 1, { key: 'k', version: 'v' })], 10, 'instance', {}, true), ...run([...simple, rec(40, 'SYMBOL', 1, { key: 'k', version: 'v' }), rec(41, 'SYMBOL', 1, { key: 'k', version: 'v' }), rec(42, 'SYMBOL', 1, { key: 'k' })], 10, 'instance', {}, true)])
  // closure edge: a property default pointing back at its own definition, a text style lookup by key
  const selfDef = [...base, sym(2, { componentPropDefs: [{ id: g(1, 50), name: 'p', type: 'INSTANCE_SWAP', initialValue: { guidValue: g(1, 2) } }] }), text(3, 2), inst(10, 1, 2)]
  out.push([...run(selfDef, 10, 'instance', all, true)])
  const styleByKey = [...base, sym(2), text(3, 2, { styleIdForText: { assetRef: { key: 'tsk', version: 'v1' } } }), rec(7, 'TEXT', 1, { styleType: 'TEXT', fontSize: 33, key: 'tsk', version: 'v1', textCase: 'LOWER' }), rec(8, 'TEXT', 1, { styleType: 'TEXT', fontSize: 34, key: 'tsk' }), inst(10, 1, 2, {}, { symbolOverrides: [{ guidPath: guidPath([1, 3]), fontSize: 10, textCase: 'UPPER' }] })]
  out.push([...run(styleByKey, 10, 'instance', all), ...run(styleByKey.map((x) => (x.guid as Guid).localID === 3 ? { ...x, styleIdForText: { assetRef: { key: 'tsk' } } } : x), 10, 'instance', all), ...run(styleByKey.map((x) => (x.guid as Guid).localID === 3 ? { ...x, styleIdForText: { assetRef: { key: 'none', version: '2' } } } : x), 10, 'instance', all)])

  // resolveOccurrencePath on an occurrence tree
  const tree = (extra: Marked, children: Marked[] = []) => ({ sourceId: '1:1', mainComponentId: null, properties: {}, children, propertyClaims: [], bindingClaims: [], ...extra })
  const t = tree({ properties: { symbolData: { symbolID: g(1, 2) } }, mainComponentOverrideKey: g(77, 2), sourceComponentOverrideKey: g(77, 3), sourceComponentId: g(1, 9) }, [
    tree({ sourceId: '1:3', overrideKey: g(77, 1) }, [tree({ sourceId: '1:4' }), tree({ sourceId: '1:5', mainComponentId: '1:9', overrideKey: g(77, 5) }, [tree({ sourceId: '1:6' })])]),
    tree({ sourceId: '1:7', overrideKey: g(77, 1) }),
    tree({ sourceId: '1:8' })
  ])
  const paths: Array<Array<[number, number]>> = [[], [[1, 3]], [[1, 2], [1, 3]], [[77, 2], [1, 4]], [[77, 3], [1, 8]], [[1, 9], [1, 8]], [[77, 1]], [[1, 99]], [[1, 5], [1, 6]], [[1, 3], [1, 4]], [[1, 5]], [[77, 5], [1, 6]], [[1, 4]], [[1, 7]], [[1, 2]]]
  out.push(paths.map((path) => ({ op: 'resolveOccurrencePath', tree: t, path: path.map(([s, l]) => g(s, l)) })))
  out.push([{ op: 'resolveOccurrencePath', tree: t }, { op: 'resolveOccurrencePath', tree: t, path: 5 }, { op: 'resolveOccurrencePath', tree: t, path: [5] }, { op: 'resolveOccurrencePath', tree: 5, path: [] }, { op: 'resolveOccurrencePath', tree: tree({ sourceId: '1:1' }), path: [] }])
  for (const bindingClaims of [[5], [{ field: 'visible' }], [{ origin: 'assignment' }], [null], 'x', [{ field: 'visible', origin: 'assignment' }]]) out.push([{ op: 'resolveOccurrencePath', tree: tree({ bindingClaims }), path: [] }])
  for (const propertyClaims of [[5], [{ path: [], properties: {} }], [{ path: 'x', properties: {} }], 'x']) out.push([{ op: 'resolveOccurrencePath', tree: tree({ propertyClaims }), path: [] }])
  // argument shapes
  out.push([{ op: 'interpretOccurrence' }, { op: 'interpretOccurrence', records: 5, kind: 'instance', id: '1:1' }, { op: 'interpretOccurrence', records: [5], kind: 'instance', id: '1:1' }, { op: 'interpretOccurrence', records: [], kind: 'instance' }, { op: 'interpretOccurrence', records: [], kind: 'instance', id: 5 }, { op: 'interpretOccurrence', records: [], kind: 'instance', id: '1:1', derivedBounds: 'x' }, { op: 'interpretOccurrence', records: [], kind: 'instance', id: '1:1', digest: 3 }, { op: 'interpretOccurrence', records: [], kind: 5, id: '1:1' }])
  out.push([{ op: 'materializeComponentClosure' }, { op: 'materializeComponentClosure', parentId: '0:1', records: [], id: '1:1', blobs: 5 }, { op: 'materializeComponentClosure', parentId: '0:1', records: [], id: '1:1', blobs: [5] }, { op: 'materializeComponentClosure', parentId: '0:1', records: [], id: '1:1' }, { op: 'materializeComponentClosure', parentId: '9:9', records: wire(simple), id: '1:10' }, { op: 'materializeComponentClosure', parentId: '0:1', records: wire(simple), id: '1:10', digest: true }, { op: 'materializeComponentClosure', parentId: '0:1', records: wire(simple), id: 5 }])
  return out
}

// ---------------------------------------------------------------------------------------------
// Real fixtures
// ---------------------------------------------------------------------------------------------

const FIXTURES = ['circle-text', 'design-system', 'gold-preview', 'slots', 'variable-override-precedence']

/** The records `roots` need to expand: their subtrees, what they reference, parents and styles. */
function neededRecords(all: Marked[], roots: string[]): Marked[] {
  const byId = new Map(all.map((nc) => [gs(nc.guid as Guid), nc]))
  const kids = new Map<string, Marked[]>()
  for (const nc of all) {
    const parent = (nc.parentIndex as { guid?: Guid } | undefined)?.guid
    if (parent) kids.set(gs(parent), [...(kids.get(gs(parent)) ?? []), nc])
  }
  const byKey = new Map<string, Marked[]>()
  for (const nc of all) if (typeof nc.key === 'string') byKey.set(nc.key, [...(byKey.get(nc.key) ?? []), nc])
  const taken = new Map<string, Marked>()
  const queue: string[] = [...roots]
  const refs = (value: unknown, out: string[]): void => {
    if (Array.isArray(value)) value.forEach((v) => refs(v, out))
    else if (value && typeof value === 'object') {
      const o = value as Marked
      if (typeof o.sessionID === 'number' && typeof o.localID === 'number') out.push(gs(o as unknown as Guid))
      if (typeof o.key === 'string') for (const nc of byKey.get(o.key) ?? []) out.push(gs(nc.guid as Guid))
      for (const v of Object.values(o)) refs(v, out)
    }
  }
  while (queue.length) {
    const id = queue.pop() as string
    if (taken.has(id)) continue
    const nc = byId.get(id)
    if (!nc) continue
    taken.set(id, nc)
    for (const kid of kids.get(id) ?? []) queue.push(gs(kid.guid as Guid))
    const found: string[] = []
    const { parentIndex, ...rest } = nc
    refs(rest, found)
    for (const ref of found) if (byId.has(ref)) queue.push(ref)
    const parent = (parentIndex as { guid?: Guid } | undefined)?.guid
    if (parent && byId.has(gs(parent)) && !taken.has(gs(parent))) {
      // Parents are kept for their own fields only: no siblings.
      taken.set(gs(parent), byId.get(gs(parent)) as Marked)
    }
  }
  return all.filter((nc) => taken.has(gs(nc.guid as Guid)))
}

function compactSubset(records: Marked[], blobs: Uint8Array[]): { records: Marked[]; blobs: Marked[] } {
  const kept: Uint8Array[] = []
  const slot = new Map<number, number>()
  const walk = (value: unknown): unknown => {
    if (value instanceof Uint8Array) return value
    if (Array.isArray(value)) return value.map(walk)
    if (value && typeof value === 'object') {
      const out: Record<string, unknown> = {}
      for (const [key, child] of Object.entries(value)) {
        if ((key === 'commandsBlob' || key === 'vectorNetworkBlob') && typeof child === 'number') {
          if (!slot.has(child)) {
            slot.set(child, kept.length)
            kept.push(blobs[child])
          }
          out[key] = slot.get(child)
        } else out[key] = walk(child)
      }
      return out
    }
    return value
  }
  return {
    records: records.map((nc) => JSON.parse(encode(walk(nc))) as Marked),
    blobs: kept.map((blob) => JSON.parse(encode(blob)) as Marked)
  }
}

function fixtureScripts(): unknown[][] {
  const out: unknown[][] = []
  for (const name of FIXTURES) {
    const file = readFileSync(resolve(ROOT, `rust/parity/fixtures/${name}.fig`))
    const parsed = parseFigBuffer(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength))
    const all = parsed.nodeChanges as unknown as Marked[]
    const typeOf = (nc: Marked): string => String(nc.type)
    const instances = all.filter((nc) => typeOf(nc) === 'INSTANCE').map((nc) => gs(nc.guid as Guid))
    const symbols = all.filter((nc) => typeOf(nc) === 'SYMBOL').map((nc) => gs(nc.guid as Guid))
    const pages = all.filter((nc) => typeOf(nc) === 'CANVAS').map((nc) => gs(nc.guid as Guid))
    const small = all.length <= 250
    const step = (list: string[], count: number): string[] => (list.length <= count ? list : Array.from({ length: count }, (_, i) => list[Math.floor((i * list.length) / count)]))
    const picks: Array<[string, string]> = [
      ...step(instances, small ? 4 : 6).map((id): [string, string] => ['instance', id]),
      ...step(symbols, small ? 2 : 4).map((id): [string, string] => ['component', id]),
      ...(small ? pages.map((id): [string, string] => ['page', id]) : [])
    ]
    for (const [kind, id] of picks) {
      const subset = small ? all : neededRecords(all, [id])
      const { records, blobs } = small ? { records: all.map((nc) => JSON.parse(encode(nc)) as Marked), blobs: parsed.blobs.map((b) => JSON.parse(encode(b)) as Marked) } : compactSubset(subset, parsed.blobs)
      const digest = all.length > 20
      for (const flags of [{}, { derivedBounds: true, onUnresolvedProperty: true, onUnresolvedAssignment: true, onMissingComponent: true, onMissingSlotContent: true }]) {
        const ops: unknown[] = [{ op: 'interpretOccurrence', kind, id, records, digest, ...flags }]
        if (kind === 'instance') ops.push({ op: 'materializeComponentClosure', parentId: '0:1', id, records, blobs, digest, ...flags }, { op: 'getNode', id: '0:3' }, { op: 'getNode', id: '0:4' })
        out.push(ops)
      }
    }
  }
  return out
}
