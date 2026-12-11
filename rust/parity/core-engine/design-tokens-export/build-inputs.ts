/**
 * Writes the recording inputs of `core-design-tokens-export-rs`
 * (`rust/parity/core-engine/design-tokens-export.ts`) on stdout: S1 and variable operations build
 * a fresh graph, and `exportDesignTokens` returns the design-token files and issues. Hand cases
 * cover each branch; a fixed-seed generator builds collections, modes, variables, aliases and
 * expressions the way a real document holds them.
 *
 *     bun rust/parity/core-engine/design-tokens-export/build-inputs.ts > rust/parity/core-engine/design-tokens-export/inputs.jsonl
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runDesignTokensScript', args: [JSON.stringify(ops)] }))
const exportOp = { op: 'exportDesignTokens' }

const collection = (name: string) => ({ op: 'createCollection', name })
const variable = (
  name: string,
  type: string,
  collectionId: string,
  value?: unknown
) => ({ op: 'createVariable', name, type, collectionId, ...(value === undefined ? {} : { value }) })
const fullVariable = (variable: unknown) => ({ op: 'addVariable', variable })

// ---- hand cases -----------------------------------------------------------------------------

// One string token: the CLI's `tokens --format dtcg` case.
script([collection('798'), variable('label', 'STRING', '0:3', 'Button-sm'), exportOp])

// Two modes make a modifier; each mode file holds the value drawn in it.
script([
  collection('Colors'),
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  variable('primary', 'COLOR', '0:3', { r: 1, g: 0, b: 0, a: 1 }),
  { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: { r: 0, g: 0, b: 1, a: 1 } },
  exportOp
])

// Units pick the token type: px and rem dimension, ms duration, none number.
script([
  collection('Numbers'),
  fullVariable({ id: 'px', name: 'Space/small', type: 'FLOAT', collectionId: '0:3', valuesByMode: { '0:4': 8 }, description: '', hiddenFromPublishing: false, unit: 'px' }),
  fullVariable({ id: 'rem', name: 'radius', type: 'FLOAT', collectionId: '0:3', valuesByMode: { '0:4': 0.5 }, description: '', hiddenFromPublishing: false, unit: 'rem' }),
  fullVariable({ id: 'ms', name: 'Motion/fast', type: 'FLOAT', collectionId: '0:3', valuesByMode: { '0:4': 150 }, description: '', hiddenFromPublishing: false, unit: 'ms' }),
  variable('opacity', 'FLOAT', '0:3', 0.5),
  exportOp
])

// A boolean, a font family string and a described token.
script([
  collection('Tokens'),
  variable('flag', 'BOOLEAN', '0:3', true),
  fullVariable({ id: 'font', name: 'Type/family', type: 'STRING', collectionId: '0:3', valuesByMode: { '0:4': 'Inter' }, description: 'The body face', hiddenFromPublishing: true, scopes: ['FONT_FAMILY'] }),
  variable('hidden', 'STRING', '0:3', 'x'),
  exportOp
])

// An alias in the same collection.
script([
  collection('Colors'),
  variable('primary', 'COLOR', '0:3', { r: 1, g: 0, b: 0, a: 1 }),
  variable('alias', 'COLOR', '0:3', { aliasId: '0:6' }),
  exportOp
])

// An alias across collections names its target in `com.figma.aliasData`.
script([
  collection('A'),
  variable('a', 'COLOR', '0:3'),
  collection('B'),
  variable('b', 'COLOR', '0:6', { r: 0, g: 0, b: 1, a: 1 }),
  { op: 'updateVariable', id: '0:5', mutator: 'setValue', modeId: '0:4', value: { aliasId: '0:8' } },
  exportOp
])

// Two variables with one path: the second is a duplicate issue.
script([
  collection('Colors'),
  variable('Primary', 'COLOR', '0:3', { r: 1, g: 0, b: 0, a: 1 }),
  variable('Primary', 'COLOR', '0:3', { r: 0, g: 1, b: 0, a: 1 }),
  exportOp
])

// A path another token extends places the shorter one at `$root`.
script([
  collection('Space'),
  variable('Space', 'FLOAT', '0:3', 4),
  variable('Space/Small', 'FLOAT', '0:3', 8),
  exportOp
])

// Path characters and file names: `.` and `{}` become `-`, and the original name rides along.
script([
  collection('A/B:C'),
  { op: 'createMode', collectionId: '0:3', name: 'Dark Mode' },
  variable('Brand.Primary', 'COLOR', '0:3', { r: 0, g: 0.5, b: 1, a: 1 }),
  variable('$token', 'STRING', '0:3', 'x'),
  exportOp
])

// A mode a variable has no value in is a missing-value issue.
script([
  collection('Colors'),
  variable('primary', 'COLOR', '0:3', { r: 1, g: 0, b: 0, a: 1 }),
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  exportOp
])

// Pairdraw's own fields ride in `$extensions["dev.pairdraw"]`.
script([
  collection('Type'),
  fullVariable({ id: 'size', name: 'size', type: 'FLOAT', collectionId: '0:3', valuesByMode: { '0:4': 14 }, description: 'Body size', hiddenFromPublishing: true, unit: 'rem', scopes: ['FONT_SIZE'], codeSyntax: { WEB: 'var(--body-size)' } }),
  exportOp
])

// No collections: nothing is written.
script([exportOp])

// A full collection with a mode condition and a mode attribute.
script([
  { op: 'addCollection', collection: { id: 'c1', name: 'Theme', modes: [{ modeId: 'm1', name: 'Light' }, { modeId: 'm2', name: 'Dark', condition: '[data-theme="dark"]' }], defaultModeId: 'm1', variableIds: ['v1', 'v2'], modeAttribute: 'data-theme' } },
  fullVariable({ id: 'v1', name: 'background', type: 'COLOR', collectionId: 'c1', valuesByMode: { m1: { r: 1, g: 1, b: 1, a: 1 }, m2: { r: 0, g: 0, b: 0, a: 1 } }, description: '', hiddenFromPublishing: false }),
  fullVariable({ id: 'v2', name: 'foreground', type: 'COLOR', collectionId: 'c1', valuesByMode: { m1: { r: 0, g: 0, b: 0, a: 1 }, m2: { r: 1, g: 1, b: 1, a: 1 } }, description: '', hiddenFromPublishing: false }),
  exportOp
])

// Aliases to a variable that is not exported, and unsupported expressions, are issues.
script([
  collection('Issues'),
  { op: 'createVariable', name: 'a', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 0, b: 0, a: 1 } },
  { op: 'createVariable', name: 'gone', type: 'COLOR', collectionId: '0:3', value: { aliasId: 'nowhere' } },
  { op: 'createVariable', name: 'compose', type: 'COLOR', collectionId: '0:3', value: { expression: 'COMPOSE_COLOR', color: { aliasId: '0:6' }, opacity: 0.5 } },
  { op: 'createVariable', name: 'unknown', type: 'FLOAT', collectionId: '0:3', value: { expression: 'UNSUPPORTED', function: 'blend', value: { a: 1 }, references: [], modes: [] } },
  exportOp
])

// A deleted collection is not exported; a deleted variable inside a live one still is.
script([
  { op: 'addCollection', collection: { id: 'c1', name: 'Gone', modes: [{ modeId: 'm1', name: 'Mode 1' }], defaultModeId: 'm1', variableIds: ['v1'], deleted: true } },
  fullVariable({ id: 'v1', name: 'x', type: 'STRING', collectionId: 'c1', valuesByMode: { m1: 'x' }, description: '', hiddenFromPublishing: false }),
  { op: 'addCollection', collection: { id: 'c2', name: 'Live', modes: [{ modeId: 'm2', name: 'Mode 1' }], defaultModeId: 'm2', variableIds: ['v2'] } },
  fullVariable({ id: 'v2', name: 'y', type: 'STRING', collectionId: 'c2', valuesByMode: { m2: 'y' }, description: '', hiddenFromPublishing: false, deleted: true }),
  exportOp
])

// ---- generated cases ------------------------------------------------------------------------

const SEED = 20261218
const GENERATED = 260

function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a |= 0
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)
const int = (max: number) => Math.floor(rand() * max)
const pick = <T>(items: readonly T[]): T => items[int(items.length)]
const chance = (probability: number) => rand() < probability

const NAMES = [
  'Brand/Primary', 'Brand/Secondary', 'Surface', 'Surface/Raised', 'Text', 'Text/Muted',
  'Space', 'Space/Small', 'Space/Small/Inner', 'radius', 'radius/card', 'radius/control',
  'Text2xl', 'brandPrimary', 'Font Weight/Bold', 'Font/Family', 'fonts/body', 'weight',
  'Radii/rounded', 'corner/card', 'Color.Brand', 'a{b}', '$token', 'x y', 'Échelle',
  '深/一', '0', '1', '2xl', 'WIDTH', 'Height', 'fallback-name', 'A', 'A/B', 'A/B/C'
]
const COLLECTION_NAMES = ['Colors', 'Theme', 'Spacing', 'Type', 'A/B:C', 'Styles', 'Themes', 'Space']
const MODE_NAMES = ['Mode 1', 'Light', 'Dark', 'High Contrast', 'Dark Mode', 'Défaut', '']
const CONDITIONS = ['[data-theme="dark"]', '.dark', '@media (prefers-color-scheme: dark)', '[data-mode="x"]']
const UNITS = [undefined, 'px', 'rem', 'ms', 's', '%', 'deg', 'none', null] as const
const SCOPES = [
  [], ['OPACITY'], ['FONT_STYLE'], ['FONT_FAMILY'], ['CORNER_RADIUS'], ['FONT_SIZE'],
  ['WIDTH_HEIGHT'], ['EFFECT_FLOAT'], ['LINE_HEIGHT'], ['LETTER_SPACING'], ['FONT_FAMILY', 'FONT_STYLE']
]
const CODE_SYNTAX: Array<Record<string, string>> = [
  { WEB: 'var(--brand)' }, { WEB: '--brand' }, { WEB: 'brand' }, { WEB: 'var(--brand, red)' },
  { WEB: '--' }, { WEB: 'var( --x )' }, {}
]

function colorLiteral(): { r: number; g: number; b: number; a: number } {
  const channel = () =>
    pick([0, 0.5, 1, 0.25, 0.75, 0.1, 0.9, 0.333333, 1.5, -0.5, 123.456789, 1e-7])
  return { r: channel(), g: channel(), b: channel(), a: pick([0, 0.5, 1, 0.25]) }
}

function nameFor(used: string[]): string {
  if (used.length > 0 && chance(0.12)) return pick(used)
  return pick(NAMES)
}

function generatedScript(): unknown[] {
  const collectionCount = 1 + int(3)
  const collections: Array<{
    id: string
    name: string
    modes: Array<{ modeId: string; name: string; condition?: string }>
    defaultModeId: string
    variableIds: string[]
    modeAttribute?: string
    deleted?: boolean
  }> = []
  interface GeneratedVariable {
    id: string
    name: string
    type: string
    collectionId: string
    valuesByMode: Record<string, unknown>
    description: string
    hiddenFromPublishing: boolean
    scopes?: string[]
    codeSyntax?: Record<string, string>
    unit?: string | null
    deleted?: boolean
  }
  const variables: GeneratedVariable[] = []
  let nextMode = 1
  let nextVariable = 1
  for (let index = 0; index < collectionCount; index += 1) {
    const modeCount = 1 + int(3)
    const modes = Array.from({ length: modeCount }, (_, modeIndex) => {
      const mode: { modeId: string; name: string; condition?: string } = {
        modeId: `m${nextMode++}`,
        name: pick(MODE_NAMES)
      }
      if (modeIndex > 0 && chance(0.3)) mode.condition = pick(CONDITIONS)
      return mode
    })
    const collection: (typeof collections)[number] = {
      id: `c${index + 1}`,
      name: pick(COLLECTION_NAMES),
      modes,
      defaultModeId: modes[int(modes.length)].modeId,
      variableIds: []
    }
    if (chance(0.2)) collection.modeAttribute = pick(['data-theme', 'data-mode', 'data-colors'])
    if (chance(0.04)) collection.deleted = true
    collections.push(collection)
  }
  for (const collection of collections) {
    const variableCount = int(6)
    const usedNames: string[] = []
    for (let index = 0; index < variableCount; index += 1) {
      const type = pick(['COLOR', 'FLOAT', 'STRING', 'BOOLEAN'])
      const name = nameFor(usedNames)
      usedNames.push(name)
      const generated: GeneratedVariable = {
        id: `v${nextVariable++}`,
        name,
        type,
        collectionId: collection.id,
        valuesByMode: {},
        description: chance(0.2) ? pick(['Body text', 'Ünïcode √', '', ' ']) : '',
        hiddenFromPublishing: chance(0.15)
      }
      if (chance(0.3)) generated.scopes = pick(SCOPES)
      if (chance(0.25)) generated.codeSyntax = pick(CODE_SYNTAX)
      if (type === 'FLOAT' && chance(0.6)) generated.unit = pick(UNITS)
      if (chance(0.05)) generated.deleted = true
      for (const mode of collection.modes) {
        if (!chance(0.85)) continue
        generated.valuesByMode[mode.modeId] = valueFor(type, variables)
      }
      variables.push(generated)
      collection.variableIds.push(generated.id)
    }
  }
  const ops: unknown[] = []
  for (const collection of collections) {
    ops.push({ op: 'addCollection', collection })
  }
  for (const generated of variables) {
    ops.push({ op: 'addVariable', variable: generated })
  }
  ops.push(exportOp)
  return ops
}

function valueFor(type: string, variables: ReadonlyArray<{ id: string }>): unknown {
  if (!chance(0.8)) {
    if (type === 'COLOR' && chance(0.6)) {
      return {
        expression: 'COMPOSE_COLOR',
        color: chance(0.5) && variables.length > 0 ? { aliasId: pick(variables).id } : colorLiteral(),
        opacity: chance(0.5) ? pick([0, 0.5, 1, 0.25]) : { aliasId: variables.length > 0 ? pick(variables).id : 'missing' }
      }
    }
    return {
      expression: 'UNSUPPORTED',
      function: pick(['blend', 'color-mix', 'light-dark', 'calc']),
      value: pick([{ a: 1 }, { x: 'y' }, {}]),
      references: chance(0.5) && variables.length > 0 ? [pick(variables).id] : [],
      modes: []
    }
  }
  if (chance(0.18)) {
    if (variables.length === 0) return { aliasId: 'missing' }
    return { aliasId: chance(0.15) ? 'missing' : pick(variables).id }
  }
  if (type === 'COLOR') return colorLiteral()
  if (type === 'FLOAT') {
    return pick([0, 1, -1, 0.5, -0.25, 8, 14, 150, 1000, 1e21, -1e21, 123.456789, 1 / 3, 0.000001])
  }
  if (type === 'STRING') return pick(['Inter', 'Button-sm', '', 'ünïcode ✓', 'line\nbreak', 'a.b', '{x}', '0'])
  return chance(0.5)
}

for (let index = 0; index < GENERATED; index += 1) {
  script(generatedScript())
}

writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${rows.join('\n')}\n`)
