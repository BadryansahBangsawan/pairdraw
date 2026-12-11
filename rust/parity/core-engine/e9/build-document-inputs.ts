/**
 * The `.fig` document reader scripts of `core-editor-e9-rs/inputs.jsonl` (slice E9b step 3a), appended by
 * `build-inputs.ts`: `figDocumentRead` over the five real fixtures, over hand-built documents that
 * reach each branch and thrown error of `packages/fig/src/document/{read,dependency-closure,
 * components,property-inheritance,property-records,resource-reference,bindings/references}.ts`
 * and `node-change/style/{lookup,refs}.ts`, and over seeded random documents. Own generator
 * (`SEED`), so the other sections do not move.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { unzipSync } from 'fflate'

import { b64, canvas, zip } from './build-fig-inputs.ts'

const SEED = 20261217
const FIXTURES = join(import.meta.dirname, '../../fixtures')

export const documentCoverage: string[] = []
export const documentLines: string[] = []
/** `figOpenDocument` and `ioReadDocument` scripts over the same documents (slice E9c). */
export const openLines: string[] = []
/** The label of each of `openLines`, for reading a failing case. */
export const openLabels: string[] = []

type R = Record<string, unknown>

function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rand() * items.length)]
const chance = (p: number) => rand() < p

const G = (session: number, local: number) => ({ sessionID: session, localID: local })
const position = (id: number) => String.fromCharCode(33 + (id % 80))

/** A record `id` under `parent`; `extra` may replace any field. */
function rec(id: number, parent: number | null, type: string, extra: R = {}): R {
  return {
    guid: G(0, id),
    phase: 'CREATED',
    ...(parent === null ? {} : { parentIndex: { guid: G(0, parent), position: position(id) } }),
    type,
    name: `n${id}`,
    ...extra
  }
}

const red = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, blendMode: 'NORMAL' }
const blue = { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 0.5, visible: true, blendMode: 'NORMAL' }
const shadow = { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.5 }, offset: { x: 1, y: 2 }, radius: 4, visible: true, blendMode: 'NORMAL' }
const grid = { type: 'MIN', axis: 'X', visible: true, numSections: 3, offset: 0, sectionSize: 10, gutterSize: 2 }
const font = { family: 'Inter', style: 'Bold', postscript: 'Inter-Bold' }

const asset = (key: string, version?: string) => ({ assetRef: { key, ...(version ? { version } : {}) } })
const alias = (reference: R) => ({ value: { alias: reference }, dataType: 'ALIAS', resolvedDataType: 'COLOR' })
const entry = (variableField: string | undefined, variableData: R) => ({
  ...(variableField ? { variableField } : {}),
  variableData
})

const BASE = (): R[] => [
  rec(0, null, 'DOCUMENT'),
  rec(1, 0, 'CANVAS', { name: 'Page 1' }),
  rec(2, 0, 'CANVAS', { name: 'Page 2' }),
  rec(3, 0, 'CANVAS', { name: 'Internal Only Canvas', internalOnly: true })
]

function add(label: string, nodes: R[], variants: R[] = [{}]): void {
  documentCoverage.push(label)
  const file = canvas(nodes)
  const data = b64(file)
  const index = openLines.length
  openLabels.push(label)
  openLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      { op: 'figOpenDocument', data, name: 'a' },
      { op: 'figOpenDocument', data, populate: 'first-page', name: 'b' },
      { op: 'figOpenDocument', data, populate: 'none', name: 'c' },
      { op: 'ioReadDocument', name: 'x.fig', data }
    ])
  )
  if (index % 7 === 0) {
    openLabels.push(`${label} (damaged)`)
    openLines.push(
      JSON.stringify([
        { op: 'editorCreate' },
        { op: 'figOpenDocument', data, edits: [{ edit: 'truncate', at: Math.max(8, Math.floor(file.length / 2)) }] },
        { op: 'figOpenDocument', data, edits: [{ edit: 'flip', at: Math.floor(file.length / 3) }] },
        { op: 'figOpenDocument', data, edits: [{ edit: 'cut', at: 0, length: 6 }] }
      ])
    )
  }
  documentLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      ...variants.map((variant) => ({ op: 'figDocumentRead', data: b64(file), ...variant }))
    ])
  )
}

// --- the real fixtures ---------------------------------------------------------------------------
for (const name of ['circle-text', 'design-system', 'gold-preview', 'slots', 'variable-override-precedence']) {
  const data = readFileSync(join(FIXTURES, `${name}.fig`)).toString('base64')
  documentCoverage.push(`fixture ${name}`)
  openLabels.push(`fixture ${name}`)
  openLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      { op: 'figOpenDocument', data, name: 'a' },
      ...(name === 'gold-preview' ? [] : [{ op: 'figOpenDocument', data, populate: 'first-page', name: 'b' }, { op: 'figOpenDocument', data, populate: 'none', name: 'c' }, { op: 'ioReadDocument', name: 'x.fig', data }]),
      { op: 'figOpenDocument', data, edits: [{ edit: 'truncate', at: 200 }] },
      ...(name === 'gold-preview' ? [] : [{ op: 'figOpenDocument', data, populate: 'none', name: 'p' }, ...['0:1', '0:2', '0:99', '1715122401:5', '1715122401:36', '13:14', '9:1459', '0:1'].map((sourceId) => ({ op: 'figPopulatePage', name: 'p', sourceId }))]),
      { op: 'figPopulatePage', name: 'missing', sourceId: '0:1' }
    ])
  )
  documentLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      { op: 'figFile', name: 'f', data },
      { op: 'figDocumentRead', file: 'f' },
      { op: 'figDocumentRead', file: 'f', pageIds: [] },
      { op: 'figDocumentRead', file: 'f', pageIds: ['0:1'] },
      { op: 'figDocumentRead', file: 'f', pageIds: ['0:1', '0:2', '0:2'] },
      { op: 'figDocumentRead', file: 'f', pageIds: ['9:9'] },
      { op: 'figDocumentRead', file: 'f', pageIds: ['0:0'] },
      { op: 'figDocumentRead', file: 'f', edits: [{ edit: 'truncate', at: 200 }] }
    ])
  )
}

// --- plain documents -----------------------------------------------------------------------------
add('minimal document', [...BASE(), rec(10, 1, 'FRAME'), rec(11, 10, 'TEXT', { textData: { characters: 'hi' } }), rec(12, 2, 'RECTANGLE')], [{}, { pageIds: ['0:1'] }, { pageIds: ['0:3'] }, { pageIds: ['0:2', '0:2'] }, { pageIds: ['0:9'] }, { pageIds: ['0:10'] }, { pageIds: [] }])
add('siblings in saved order, ties keep record order', [...BASE(), rec(20, 1, 'FRAME', { parentIndex: { guid: G(0, 1), position: 'b' } }), rec(21, 1, 'FRAME', { parentIndex: { guid: G(0, 1), position: 'a' } }), rec(22, 1, 'FRAME', { parentIndex: { guid: G(0, 1), position: 'b' } }), rec(23, 1, 'FRAME', { parentIndex: { guid: G(0, 1), position: 'B' } }), rec(24, 1, 'FRAME', { parentIndex: { guid: G(0, 1), position: '' } })])
add('pages in saved order, with positions and names', [rec(0, null, 'DOCUMENT'), rec(1, 0, 'CANVAS', { parentIndex: { guid: G(0, 0), position: 'c' }, name: 'C' }), rec(2, 0, 'CANVAS', { parentIndex: { guid: G(0, 0), position: 'a' } }), rec(3, 0, 'CANVAS', { parentIndex: { guid: G(0, 0), position: 'b' }, internalOnly: true }), rec(4, 0, 'CANVAS', { parentIndex: { guid: G(0, 0), position: '' }, name: '' })])
add('records removed by a later save are ignored', [...BASE(), rec(10, 1, 'FRAME'), rec(11, 1, 'FRAME', { phase: 'REMOVED' }), rec(12, 11, 'FRAME'), rec(13, 2, 'INSTANCE', { phase: 'REMOVED', symbolData: { symbolID: G(0, 99) } })])
add('no records but the document', [rec(0, null, 'DOCUMENT')])
add('no document record', [rec(1, null, 'CANVAS'), rec(2, 1, 'FRAME')])
add('a page without a guid', [rec(0, null, 'DOCUMENT'), { phase: 'CREATED', type: 'CANVAS', name: 'x', parentIndex: { guid: G(0, 0), position: '!' } }])
add('a record without a guid', [...BASE(), { phase: 'CREATED', type: 'FRAME', name: 'loose', parentIndex: { guid: G(0, 1), position: '!' } }, rec(11, 1, 'FRAME')])
add('duplicate source node', [...BASE(), rec(10, 1, 'FRAME'), rec(10, 2, 'FRAME')])
add('duplicate source node, one removed', [...BASE(), rec(10, 1, 'FRAME'), rec(10, 2, 'FRAME', { phase: 'REMOVED' })])
add('a record whose parent is missing', [...BASE(), rec(10, 77, 'FRAME'), rec(11, 10, 'FRAME')])
add('a child of a missing parent reached through an instance', [...BASE(), rec(10, 77, 'SYMBOL'), rec(11, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 10) } })])
add('a hierarchy cycle reached through an instance', [...BASE(), rec(10, 11, 'SYMBOL'), rec(11, 10, 'FRAME'), rec(12, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 10) } })])
add('a page whose parent is not the document', [rec(0, null, 'DOCUMENT'), rec(1, 5, 'CANVAS'), rec(5, 1, 'FRAME')])

// --- components and instances --------------------------------------------------------------------
const component = (): R[] => [
  ...BASE(),
  rec(20, 1, 'SYMBOL', { name: 'Button', key: 'btn', version: '1', componentKey: 'btn' }),
  rec(21, 20, 'RECTANGLE', { fillPaints: [red], overrideKey: G(5, 21) }),
  rec(22, 20, 'TEXT', { textData: { characters: 'ok' } })
]
add('an instance of a component on another page', [...component(), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })], [{}, { pageIds: ['0:2'] }, { pageIds: ['0:1'] }])
add('an instance with overrides and derived data', [...component(), rec(30, 2, 'INSTANCE', {
  symbolData: { symbolID: G(0, 20), uniformScaleFactor: 2, symbolOverrides: [{ guidPath: { guids: [G(0, 21)] }, fillPaints: [blue], opacity: 0.5 }, { guidPath: { guids: [G(0, 22)] }, textData: { characters: 'changed' } }, { guidPath: { guids: [G(0, 21)] }, styleIdForFill: { guid: G(0, 90) } }] },
  derivedSymbolData: [{ guidPath: { guids: [G(0, 21)] }, size: { x: 10, y: 20 } }]
}), rec(90, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [blue], key: 'sk', version: '2' })])
add('an instance of a missing component', [...BASE(), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 999) } })])
add('an instance of a component that is no component', [...BASE(), rec(10, 1, 'FRAME'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 10) } })])
add('an instance of a component on the internal canvas', [...BASE(), rec(20, 3, 'SYMBOL'), rec(21, 20, 'RECTANGLE'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('an instance of an instance', [...component(), rec(30, 2, 'SYMBOL', { name: 'Wrapper' }), rec(31, 30, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } }), rec(32, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 30) } })])
add('components that contain each other', [...BASE(), rec(20, 1, 'SYMBOL'), rec(21, 20, 'INSTANCE', { symbolData: { symbolID: G(0, 22) } }), rec(22, 1, 'SYMBOL'), rec(23, 22, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('a component holding an instance of itself', [...BASE(), rec(20, 1, 'SYMBOL'), rec(21, 20, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('two components, the second needed by an override swap', [...component(), rec(40, 1, 'SYMBOL', { name: 'Other' }), rec(41, 40, 'ELLIPSE'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20), symbolOverrides: [{ guidPath: { guids: [G(0, 21)] }, overriddenSymbolID: G(0, 40) }] } })])
add('an override naming a path that is not there', [...component(), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20), symbolOverrides: [{ guidPath: { guids: [G(0, 555)] }, opacity: 0.1 }] } })])
add('a component with a removed child and an unrelated component', [...component(), rec(23, 20, 'FRAME', { phase: 'REMOVED' }), rec(50, 1, 'SYMBOL'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])

// --- component sets ------------------------------------------------------------------------------
const set = (page: number, base: number): R[] => [
  rec(base, page, 'FRAME', { name: 'Set', componentPropDefs: [{ id: G(1, base), name: 'variant', type: 'VARIANT' }] }),
  rec(base + 1, base, 'SYMBOL', { name: 'A' }),
  rec(base + 2, base, 'SYMBOL', { name: 'B' }),
  rec(base + 3, base, 'FRAME', { name: 'not a variant' }),
  rec(base + 4, base, 'SYMBOL', { name: 'C', phase: 'REMOVED' })
]
add('a variant set with an instance of one variant', [...BASE(), ...set(1, 20), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } })])
add('a variant set on the internal canvas keeps only the variants used', [...BASE(), ...set(3, 20), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } })])
add('a variant set marked by plugin data, not by a variant definition', [...BASE(), rec(20, 1, 'FRAME', { pluginData: [{ pluginID: 'pairdraw', key: 'nodeType', value: 'COMPONENT_SET' }] }), rec(21, 20, 'SYMBOL'), rec(22, 20, 'SYMBOL'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } })])
add('a component whose parent is a missing set', [...BASE(), rec(21, 88, 'SYMBOL'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } })])
add('two variants of one set both used', [...BASE(), ...set(1, 20), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } }), rec(31, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 22) } })])

// --- styles --------------------------------------------------------------------------------------
const styles = (): R[] => [
  rec(60, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red], key: 'fill-key', version: 'f1' }),
  rec(61, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [blue], key: 'stroke-key', version: 's1' }),
  rec(62, 3, 'RECTANGLE', { styleType: 'EFFECT', effects: [shadow], key: 'effect-key' }),
  rec(63, 3, 'RECTANGLE', { styleType: 'GRID', layoutGrids: [grid], key: 'grid-key' }),
  rec(64, 3, 'TEXT', { styleType: 'TEXT', fontSize: 20, fontName: font, lineHeight: { value: 24, units: 'PIXELS' }, letterSpacing: { value: 1, units: 'PIXELS' }, textDecoration: 'UNDERLINE', textCase: 'UPPER', key: 'text-key', version: 't1' }),
  rec(65, 3, 'TEXT', { styleType: 'TEXT', fontSize: 11, key: 'text-key2' }),
  rec(66, 3, 'RECTANGLE', { styleType: 'STROKE', fillPaints: [blue], key: 'wrong-kind' })
]
const styled = (extra: R, id = 10): R => rec(id, 1, 'FRAME', extra)
add('style references by guid and by asset key', [...BASE(), ...styles(), styled({ styleIdForFill: { guid: G(0, 60) }, styleIdForStrokeFill: asset('stroke-key', 's1'), styleIdForEffect: asset('effect-key'), styleIdForGrid: asset('grid-key', 'wrong-version') })])
add('a text style applied to a text, and to a range', [...BASE(), ...styles(), rec(10, 1, 'TEXT', { styleIdForText: { guid: G(0, 64) }, textData: { characters: 'abc', styleOverrideTable: [{ styleID: 1, styleIdForFill: { guid: G(0, 60) }, fontSize: 3 }, { styleID: 2, styleIdForFill: asset('fill-key', 'f1') }, { styleID: 3 }] }, textDecoration: 'STRIKETHROUGH' }), rec(11, 1, 'TEXT', { styleIdForText: asset('text-key2') })])
add('styles of the wrong kind are ignored', [...BASE(), ...styles(), styled({ styleIdForFill: { guid: G(0, 62) }, styleIdForStrokeFill: { guid: G(0, 66) }, styleIdForEffect: { guid: G(0, 63) }, styleIdForGrid: { guid: G(0, 60) }, styleIdForText: { guid: G(0, 60) } }), styled({ styleIdForFill: { guid: G(0, 1) } }, 11)])
add('a style that is not there', [...BASE(), styled({ styleIdForFill: { guid: G(0, 700) }, styleIdForText: asset('nope', 'nope') })])
add('style references on override records', [...component(), ...styles(), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20), symbolOverrides: [{ guidPath: { guids: [G(0, 21)] }, styleIdForFill: { guid: G(0, 60) }, symbolData: { symbolOverrides: [{ guidPath: { guids: [G(0, 21)] }, styleIdForEffect: { guid: G(0, 62) } }] } }, { guidPath: { guids: [G(0, 22)] }, textData: { characters: 'a', styleOverrideTable: [{ styleIdForFill: { guid: G(0, 61) } }] }, styleIdForText: { guid: G(0, 64) } }] } })])
add('a style that names another style', [...BASE(), rec(60, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red], key: 'a' }), rec(61, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [blue], key: 'b', styleIdForFill: { guid: G(0, 60) } }), styled({ styleIdForFill: { guid: G(0, 61) } })])
add('a style that names itself', [...BASE(), rec(60, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red], key: 'a', styleIdForFill: { guid: G(0, 60) } }), styled({ styleIdForFill: { guid: G(0, 60) } })])
add('two styles naming each other', [...BASE(), rec(60, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red], styleIdForFill: { guid: G(0, 61) } }), rec(61, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [blue], styleIdForFill: { guid: G(0, 60) } }), styled({ styleIdForFill: { guid: G(0, 61) } })])
add('a style the pages never reach is still read when a node names it', [...BASE(), ...styles(), styled({ styleIdForFill: { guid: G(0, 60) } }, 10), rec(40, 2, 'FRAME')], [{ pageIds: ['0:2'] }, { pageIds: ['0:1'] }])
add('asset keys with and without versions', [...BASE(), rec(60, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red], key: 'k', version: '1' }), rec(61, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [blue], key: 'k', version: '2' }), rec(62, 3, 'RECTANGLE', { styleType: 'FILL', fillPaints: [red, blue], key: 'k2' }), styled({ styleIdForFill: asset('k', '1'), styleIdForStrokeFill: asset('k', '2'), styleIdForEffect: asset('k'), styleIdForGrid: asset('k2', 'x') }), styled({ styleIdForFill: asset('k2'), styleIdForStrokeFill: asset('k', '3') }, 11)])

// --- variables and binding references ------------------------------------------------------------
const variables = (): R[] => [
  rec(70, 3, 'VARIABLE_SET', { key: 'set-key', version: 'sv1', name: 'Colors' }),
  rec(71, 70, 'VARIABLE', { key: 'var-key', version: 'v1', name: 'primary', variableSetID: { guid: G(0, 70) } }),
  rec(72, 70, 'VARIABLE', { key: 'var-key2', name: 'secondary', variableSetID: { guid: G(0, 70) } })
]
add('variable bindings by asset reference resolve to a guid', [...BASE(), ...variables(), styled({
  variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('var-key', 'v1')))] },
  parameterConsumptionMap: { entries: [entry('CORNER_RADIUS', alias(asset('var-key2')))] },
  fillPaints: [{ ...red, colorVar: alias(asset('var-key2')) }],
  strokePaints: [{ ...blue, colorVar: alias({ guid: G(0, 71) }) }],
  variableModeBySetMap: { entries: [{ variableSetID: asset('set-key', 'sv1'), variableModeID: G(1, 1) }, { variableSetID: asset('set-key') }] }
})])
add('binding references that name nothing are reported with their path', [...component(), ...variables(), rec(30, 2, 'INSTANCE', {
  symbolData: { symbolID: G(0, 20), symbolOverrides: [{ guidPath: { guids: [G(0, 21), G(0, 22)] }, variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('gone')))] }, symbolData: { symbolOverrides: [{ guidPath: { guids: [G(0, 5)] }, fillPaints: [{ ...red, colorVar: alias(asset('gone2', 'v')) }] }] } }] },
  derivedSymbolData: [{ guidPath: { guids: [G(0, 21)] }, variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('gone3')))] } }],
  variableModeBySetMap: { entries: [{ variableSetID: asset('missing-set') }] },
  styleIdForFill: asset('no-style'),
  fillPaints: [{ ...red, colorVar: alias(asset('var-key', 'v9')) }]
})])
add('entries of both maps: keyed entries replace each other, unkeyed ones stay', [...BASE(), ...variables(), styled({
  variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('var-key'))), entry(undefined, alias(asset('gone-a'))), entry('OPACITY', alias(asset('var-key2')))] },
  parameterConsumptionMap: { entries: [entry('OPACITY', alias(asset('gone-b'))), entry(undefined, alias(asset('var-key2'))), entry('CORNER_RADIUS', alias(asset('var-key')))] }
})])
add('expressions carry references in their arguments', [...BASE(), ...variables(), styled({
  variableConsumptionMap: { entries: [entry('OPACITY', { value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [{ value: { floatValue: 2 }, dataType: 'FLOAT' }, alias(asset('var-key')), { value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [alias(asset('gone')), alias({ guid: G(0, 71) })] } }, dataType: 'EXPRESSION' }] } }, dataType: 'EXPRESSION' })] }
})])
const nest = (depth: number): R => depth === 0 ? alias(asset('var-key')) : { value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [nest(depth - 1)] } }, dataType: 'EXPRESSION' }
add('an expression 64 deep and one 65 deep', [...BASE(), ...variables(), styled({ variableConsumptionMap: { entries: [entry('OPACITY', nest(64))] } })])
add('an expression too deep', [...BASE(), ...variables(), styled({ variableConsumptionMap: { entries: [entry('OPACITY', nest(65))] } })])
add('a reference that already holds its guid is left alone', [...BASE(), ...variables(), styled({ variableConsumptionMap: { entries: [entry('OPACITY', alias({ guid: G(0, 72), ...asset('var-key') }))] } })])
add('ambiguous resource: one key and version on two records', [...BASE(), rec(70, 3, 'VARIABLE', { key: 'dup', version: 'v1' }), rec(71, 3, 'VARIABLE', { key: 'dup', version: 'v1' })])
add('one key with two versions: a versioned reference resolves, an unversioned one does not', [...BASE(), rec(70, 3, 'VARIABLE', { key: 'multi', version: 'v1' }), rec(71, 3, 'VARIABLE', { key: 'multi', version: 'v2' }), styled({ variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('multi', 'v2'))), entry('CORNER_RADIUS', alias(asset('multi')))] } })])
add('an unversioned record wins an unversioned reference', [...BASE(), rec(70, 3, 'VARIABLE', { key: 'multi', version: 'v1' }), rec(71, 3, 'VARIABLE', { key: 'multi' }), styled({ variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('multi')))] } })])
add('resources without keys or guids are skipped', [...BASE(), rec(70, 3, 'VARIABLE', {}), { type: 'VARIABLE', key: 'noguid', phase: 'CREATED' }, rec(72, 3, 'VARIABLE', { key: 'ok', version: 'v' }), styled({ variableConsumptionMap: { entries: [entry('OPACITY', alias(asset('noguid'))), entry('CORNER_RADIUS', alias(asset('ok', 'v')))] } })])
add('variable bindings in a text range', [...BASE(), ...variables(), rec(10, 1, 'TEXT', { textData: { characters: 'abc', styleOverrideTable: [{ styleID: 1, fillPaints: [{ ...red, colorVar: alias(asset('var-key')) }], variableConsumptionMap: { entries: [entry('FONT_SIZE', alias(asset('gone')))] } }] } })])

// --- component properties ------------------------------------------------------------------------
add('property definitions get their initial value from the typed value', [...BASE(), rec(20, 1, 'SYMBOL', { componentPropDefs: [
  { id: G(1, 1), name: 'a', type: 'INSTANCE_SWAP', varValue: { value: { symbolIdValue: { guid: G(0, 20) } }, dataType: 'SYMBOL_ID' } },
  { id: G(1, 2), name: 'b', type: 'BOOL', varValue: { value: { boolValue: true }, dataType: 'BOOLEAN' } },
  { id: G(1, 3), name: 'c', type: 'TEXT', initialValue: { textValue: { characters: 'keep' } }, varValue: { value: { textValue: 'ignored' }, dataType: 'STRING' } },
  { id: G(1, 4), name: 'd', type: 'TEXT' },
  { id: G(1, 5), name: 'e', type: 'BOOL', varValue: { dataType: 'BOOLEAN' } }
] }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('property references come from the parameter map only', [...BASE(), rec(20, 1, 'SYMBOL', { componentPropDefs: [{ id: G(1, 1), name: 'v', type: 'BOOL' }], componentPropRefs: [{ defID: G(1, 9), componentPropNodeField: 'VISIBLE' }] }), rec(21, 20, 'FRAME', {
  componentPropRefs: [{ defID: G(1, 8), componentPropNodeField: 'TEXT_DATA' }],
  parameterConsumptionMap: { entries: [
    { variableField: 'VISIBLE', variableData: { value: { propRefValue: { defId: G(1, 1) } }, dataType: 'PROP_REF' } },
    { variableField: 'TEXT_DATA', variableData: { value: { propRefValue: { defId: G(1, 2) } }, dataType: 'PROP_REF' } },
    { variableField: 'OPACITY', variableData: { value: { propRefValue: { defId: G(1, 3) } }, dataType: 'PROP_REF' } },
    { variableField: 'OVERRIDDEN_SYMBOL_ID', variableData: { value: { alias: { guid: G(0, 1) } }, dataType: 'ALIAS' } },
    { variableField: 'SLOT_CONTENT_ID', variableData: { value: { propRefValue: { defId: G(1, 4) } }, dataType: 'PROP_REF' } },
    { variableData: { value: { propRefValue: { defId: G(1, 5) } }, dataType: 'PROP_REF' } },
    { variableField: 'VISIBLE', variableData: { value: { propRefValue: {} }, dataType: 'PROP_REF' } }
  ] }
}), rec(22, 20, 'FRAME', { componentPropRefs: [{ defID: G(1, 1), componentPropNodeField: 'VISIBLE' }] }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
const inherited = (id: number, parent: number, defs: R[]): R => rec(id, parent, 'SYMBOL', { componentPropDefs: defs })
add('a definition completed from the nearest ancestor holding its parent', [...BASE(),
  rec(20, 1, 'FRAME', { componentPropDefs: [{ id: G(1, 1), name: 'root', type: 'BOOL', sortPosition: 'a', initialValue: { boolValue: true } }, { id: G(1, 2), name: 'other', type: 'TEXT' }] }),
  rec(21, 20, 'FRAME', { componentPropDefs: [{ id: G(2, 1), name: 'mid', type: 'BOOL', parentPropDefId: G(1, 1), initialValue: { boolValue: false } }] }),
  inherited(22, 21, [{ id: G(3, 1), name: 'leaf', parentPropDefId: G(2, 1) }, { id: G(3, 2), parentPropDefId: G(1, 2), name: 'second' }, { id: G(3, 3), parentPropDefId: G(9, 9), name: 'stale' }, { id: G(3, 4), name: 'plain' }]),
  rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 22) } })])
add('two definitions with the parent id in one ancestor', [...BASE(), rec(20, 1, 'FRAME', { componentPropDefs: [{ id: G(1, 1), name: 'x' }, { id: G(1, 1), name: 'y' }] }), inherited(21, 20, [{ id: G(2, 1), parentPropDefId: G(1, 1) }]), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 21) } })])
add('a parent definition held by a record further out does not count when a nearer one lacks it', [...BASE(), rec(20, 1, 'FRAME', { componentPropDefs: [{ id: G(1, 1), name: 'far' }] }), rec(21, 20, 'FRAME', { componentPropDefs: [{ id: G(1, 2), name: 'near' }] }), inherited(22, 21, [{ id: G(2, 1), parentPropDefId: G(1, 1) }]), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 22) } })])
add('component property ancestry in a cycle of parents', [...BASE(), inherited(20, 21, [{ id: G(1, 1), parentPropDefId: G(1, 2) }]), inherited(21, 20, [{ id: G(1, 2), parentPropDefId: G(1, 1) }]), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('a record that is its own parent', [...BASE(), rec(20, 20, 'SYMBOL', { componentPropDefs: [{ id: G(1, 1) }] }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])

// --- dependencies named by records ---------------------------------------------------------------
add('instance swap defaults and preferred values name components', [...BASE(), rec(20, 1, 'SYMBOL', { key: 'comp-a', version: '1', componentPropDefs: [
  { id: G(1, 1), name: 'swap', type: 'INSTANCE_SWAP', initialValue: { guidValue: G(0, 40) }, preferredValues: { instanceSwapValues: [{ type: 'COMPONENT', key: 'comp-b' }, { type: 'COMPONENT', key: 'comp-b', version: '1' }, { type: 'COMPONENT', key: 'external-one' }, { type: 'COMPONENT' }] } },
  { id: G(1, 2), name: 'slot', type: 'SLOT', preferredValues: { instanceSwapValues: [{ type: 'COMPONENT', key: 'external-two' }, { type: 'COMPONENT', key: 'external-one' }] } },
  { id: G(1, 3), name: 'flag', type: 'BOOL', preferredValues: { instanceSwapValues: [{ type: 'COMPONENT', key: 'ignored' }] } }
] }), rec(40, 1, 'SYMBOL', { name: 'default' }), rec(41, 1, 'SYMBOL', { key: 'comp-b', version: '1' }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })])
add('assignments name components and slot content', [...BASE(), rec(20, 1, 'SYMBOL'), rec(40, 1, 'SYMBOL'), rec(50, 3, 'FRAME', { name: 'slot content' }), rec(30, 2, 'INSTANCE', {
  symbolData: { symbolID: G(0, 20) },
  componentPropAssignments: [
    { defID: G(1, 1), value: { guidValue: G(0, 40) } },
    { defID: G(1, 2), varValue: { value: { symbolIdValue: { guid: G(0, 40) } }, dataType: 'SYMBOL_ID' } },
    { defID: G(1, 3), varValue: { value: { slotContentIdValue: { guid: G(0, 50) } }, dataType: 'SLOT_CONTENT_ID' } },
    { defID: G(1, 4), varValue: { value: { slotContentIdValue: { guid: G(0xffffffff, 0xffffffff) } }, dataType: 'SLOT_CONTENT_ID' } },
    { defID: G(1, 5), varValue: { value: { slotContentIdValue: { guid: G(0, 51) } }, dataType: 'SLOT_CONTENT_ID' } }
  ]
})])
add('slot content that is missing', [...BASE(), rec(20, 1, 'SYMBOL'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) }, componentPropAssignments: [{ defID: G(1, 3), varValue: { value: { slotContentIdValue: { guid: G(0, 51) } }, dataType: 'SLOT_CONTENT_ID' } }] })])
add('a missing component named by an assignment', [...BASE(), rec(30, 2, 'INSTANCE', { componentPropAssignments: [{ defID: G(1, 3), value: { guidValue: G(0, 52) } }] })])
add('overrides name components', [...component(), rec(40, 1, 'SYMBOL'), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20), symbolOverrides: [{ guidPath: { guids: [G(0, 21)] }, overriddenSymbolID: G(0, 40), componentPropAssignments: [{ defID: G(1, 1), value: { guidValue: G(0, 41) } }], symbolData: { symbolID: G(0, 42) } }] } })])

// --- documents for the reader session only (slice E9c) --------------------------------------------
function addOpen(label: string, nodes: R[], options: Parameters<typeof canvas>[1] = {}, populates: string[] = ['all', 'first-page']): void {
  documentCoverage.push(`open: ${label}`)
  const data = b64(canvas(nodes, options))
  openLabels.push(`open: ${label}`)
  openLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      ...populates.map((populate, i) => ({ op: 'figOpenDocument', data, populate, name: `d${i}` })),
      { op: 'ioReadDocument', name: 'x.fig', data }
    ])
  )
}
const color = (r: number, g: number, b: number, a = 1) => ({ value: { colorValue: { r, g, b, a } }, dataType: 'COLOR', resolvedDataType: 'COLOR' })
const num = (v: number) => ({ value: { floatValue: v }, dataType: 'FLOAT', resolvedDataType: 'FLOAT' })
const mode = (id: number, name: string, sortPosition?: string) => ({ id: G(1, id), name, ...(sortPosition ? { sortPosition } : {}) })
const values = (...items: Array<[number, R]>) => ({ entries: items.map(([m, variableData]) => ({ modeID: G(1, m), variableData })) })
const vset = (id: number, modes: R[], extra: R = {}) => rec(id, 3, 'VARIABLE_SET', { name: 'Colors', variableSetModes: modes, ...extra })
const vvar = (id: number, set: number, type: string, data: R, extra: R = {}) => rec(id, 3, 'VARIABLE', { name: `v${id}`, variableSetID: { guid: G(0, set) }, variableResolvedType: type, variableDataValues: data, ...extra })
const bound = (field: string, id: number, type = 'FLOAT') => entry(field, { value: { alias: { guid: G(0, id) } }, dataType: 'ALIAS', resolvedDataType: type })
const twoModes = [mode(1, 'Light', 'a'), mode(2, 'Dark', 'b')]

addOpen('collections, variables, aliases and bindings', [...BASE(), vset(70, twoModes, { key: 'ck', version: '3' }), vvar(71, 70, 'COLOR', values([1, color(1, 0, 0)], [2, color(0, 0, 1, 0.5)]), { key: 'k71' }), vvar(72, 70, 'FLOAT', values([1, num(4)], [2, num(8)])), vvar(73, 70, 'BOOLEAN', values([1, { value: { boolValue: true }, dataType: 'BOOLEAN', resolvedDataType: 'BOOLEAN' }], [2, { value: { boolValue: false }, dataType: 'BOOLEAN', resolvedDataType: 'BOOLEAN' }])), vvar(74, 70, 'STRING', values([1, { value: { textValue: 'a' }, dataType: 'STRING', resolvedDataType: 'STRING' }], [2, { value: { textValue: 'b' }, dataType: 'STRING', resolvedDataType: 'STRING' }])), vvar(75, 70, 'COLOR', values([1, { value: { alias: { guid: G(0, 71) } }, dataType: 'ALIAS', resolvedDataType: 'COLOR' }], [2, color(0, 1, 0)])), rec(10, 1, 'FRAME', { fillPaints: [{ ...red, colorVar: { value: { alias: { guid: G(0, 71) } }, dataType: 'ALIAS', resolvedDataType: 'COLOR' } }], variableConsumptionMap: { entries: [bound('OPACITY', 72), bound('CORNER_RADIUS', 72), bound('VISIBLE', 73, 'BOOLEAN')] }, variableModeBySetMap: { entries: [{ variableSetID: { guid: G(0, 70) }, variableModeID: G(1, 2) }] } }), rec(11, 10, 'TEXT', { textData: { characters: 'x' }, variableConsumptionMap: { entries: [bound('TEXT_DATA', 74, 'STRING'), bound('FONT_SIZE', 72)] } })])
addOpen('mode order by sortPosition, modes without one follow, a soft-deleted collection', [...BASE(), vset(70, [mode(1, 'C'), mode(2, 'B', 'b'), mode(3, 'A', 'a'), mode(4, 'D')]), vvar(71, 70, 'FLOAT', values([1, num(1)], [3, num(3)])), vset(72, twoModes, { isSoftDeleted: true }), vvar(73, 72, 'FLOAT', values([1, num(1)]))])
addOpen('a collection without modes', [...BASE(), vset(70, [])], {}, ['all'])
addOpen('a collection without a guid', [...BASE(), { type: 'VARIABLE_SET', phase: 'CREATED', name: 'noguid', variableSetModes: twoModes }], {}, ['all'])
addOpen('a variable of an unknown collection', [...BASE(), vset(70, twoModes), vvar(72, 99, 'FLOAT', values([1, num(1)]))], {}, ['all'])
addOpen('a variable named only by its parent', [...BASE(), vset(70, twoModes), rec(73, 70, 'VARIABLE', { variableResolvedType: 'FLOAT', variableDataValues: values([1, num(1)]) })], {}, ['all'])
addOpen('a variable with no guid', [...BASE(), vset(70, twoModes), { type: 'VARIABLE', phase: 'CREATED', name: 'noguid', variableSetID: { guid: G(0, 70) }, variableResolvedType: 'FLOAT', variableDataValues: values([1, num(1)]) }], {}, ['all'])
addOpen('a variable with no values', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', { entries: [] })], {}, ['all'])
addOpen('a variable value for an unknown mode', [...BASE(), vset(70, twoModes), vvar(72, 70, 'FLOAT', values([9, num(1)]))], {}, ['all'])
addOpen('a variable of an unmodeled type', [...BASE(), vset(70, twoModes), vvar(73, 70, 'IMAGE', values([1, num(1)]))], {}, ['all'])
addOpen('a formula whose type is not the variable type', [...BASE(), vset(70, twoModes), vvar(74, 70, 'FLOAT', values([1, { value: { expressionValue: { expressionFunction: 'ADDITION', expressionArguments: [num(1), num(2)] } }, dataType: 'EXPRESSION', resolvedDataType: 'STRING' }]))], {}, ['all'])
addOpen('a value with no data, an unresolved alias, an unsupported value type', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { dataType: 'FLOAT', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('an alias to a variable the document lacks', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { value: { alias: { guid: G(0, 999) } }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('a value of a type no variable holds', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { value: { symbolIdValue: { guid: G(0, 1) } }, dataType: 'SYMBOL_ID', resolvedDataType: 'SYMBOL_ID' }]))], {}, ['all'])
addOpen('an expression with no value, with an unknown operator, with an alias to nothing', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('an operator over an alias to nothing', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { value: { expressionValue: { expressionFunction: 'ADDITION', expressionArguments: [num(1), { value: { alias: { guid: G(0, 999) } }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' }] } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('an expression 65 deep', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, (function deep(d: number): R { return d === 0 ? num(1) : { value: { expressionValue: { expressionFunction: 'ADDITION', expressionArguments: [deep(d - 1), num(1)] } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' } })(70)]))], {}, ['all'])
const expr = (fn: string, args: R[], type = 'FLOAT') => ({ value: { expressionValue: { expressionFunction: fn, expressionArguments: args } }, dataType: 'EXPRESSION', resolvedDataType: type })
addOpen('an unnamed collection and variable, a value typed by its resolved type only', [...BASE(), { type: 'VARIABLE_SET', guid: G(0, 70), phase: 'CREATED', parentIndex: { guid: G(0, 3), position: 'a' }, variableSetModes: [{ id: G(1, 1), name: 'M' }] }, { type: 'VARIABLE', guid: G(0, 71), phase: 'CREATED', parentIndex: { guid: G(0, 70), position: 'a' }, variableResolvedType: 'FLOAT', variableDataValues: { entries: [{ modeID: G(1, 1), variableData: { value: { floatValue: 3 }, resolvedDataType: 'FLOAT' } }] } }], {}, ['all'])
addOpen('nested formulas and a comparison', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, expr('ADDITION', [expr('MULTIPLY', [num(2), num(3)]), num(1)])])), vvar(72, 70, 'BOOLEAN', values([1, expr('LESS_THAN', [num(1), num(2)], 'BOOLEAN')])), vvar(73, 70, 'STRING', values([1, expr('STRINGIFY', [num(1)], 'STRING')]))], {}, ['all'])
addOpen('an unsupported operator and a color expression over an expression', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, expr('RESOLVE_VARIANT', [num(1)])])), vvar(72, 70, 'COLOR', values([1, expr('COMPOSE_COLOR', [expr('MULTIPLY', [num(1), num(2)]), num(1)], 'COLOR')]))], {}, ['all'])
addOpen('an expression without a body', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { value: {}, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('an alias without a target', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, { value: { alias: {} }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' }]))], {}, ['all'])
addOpen('an expression argument that is an alias to nothing in a color expression', [...BASE(), vset(70, twoModes), vvar(71, 70, 'COLOR', values([1, expr('COMPOSE_COLOR', [{ value: { alias: { guid: G(0, 999) } }, dataType: 'ALIAS', resolvedDataType: 'COLOR' }, num(1)], 'COLOR')]))], {}, ['all'])
addOpen('expressions: formulas, a color composition, unsupported functions', [...BASE(), vset(70, twoModes), vvar(71, 70, 'FLOAT', values([1, num(2)])), vvar(72, 70, 'FLOAT', values([1, { value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [num(3), { value: { alias: { guid: G(0, 71) } }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' }] } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' }])), vvar(73, 70, 'COLOR', values([1, { value: { expressionValue: { expressionFunction: 'COMPOSE_COLOR', expressionArguments: [color(1, 0, 0), num(0.5)] } }, dataType: 'EXPRESSION', resolvedDataType: 'COLOR' }])), vvar(74, 70, 'COLOR', values([1, { value: { expressionValue: { expressionFunction: 'NEGATE', expressionArguments: [color(1, 0, 0), num(0.5)] } }, dataType: 'EXPRESSION', resolvedDataType: 'COLOR' }], [2, color(0, 0, 0)])), vvar(75, 70, 'COLOR', values([1, { value: { expressionValue: { expressionFunction: 'COMPOSE_COLOR', expressionArguments: [color(1, 0, 0)] } }, dataType: 'EXPRESSION', resolvedDataType: 'COLOR' }])), vvar(76, 70, 'COLOR', values([1, { value: { expressionValue: { expressionFunction: 'COMPOSE_COLOR', expressionArguments: [{ value: { expressionValue: { expressionFunction: 'MULTIPLY', expressionArguments: [num(1), num(2)] } }, dataType: 'EXPRESSION', resolvedDataType: 'COLOR' }, num(1)] } }, dataType: 'EXPRESSION', resolvedDataType: 'COLOR' }])), vvar(77, 70, 'FLOAT', values([1, { value: { expressionValue: { expressionFunction: 'ADDITION', expressionArguments: [num(1)] } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' }]))])
addOpen('auto layout, constraints, effects, strokes, text and corner fields on a page', [...BASE(),
  rec(10, 1, 'FRAME', { size: { x: 300, y: 200 }, stackMode: 'HORIZONTAL', stackSpacing: 8, stackPadding: 4, stackPrimarySizing: 'RESIZE_TO_FIT', stackCounterSizing: 'FIXED', fillPaints: [red], strokePaints: [blue], strokeWeight: 2, strokeAlign: 'INSIDE', effects: [shadow], cornerRadius: 6, frameMaskDisabled: true, layoutGrids: [grid] }),
  rec(11, 10, 'TEXT', { size: { x: 80, y: 20 }, textData: { characters: 'hello' }, fontSize: 18, fontName: font, textAlignHorizontal: 'CENTER', lineHeight: { value: 120, units: 'PERCENT' }, letterSpacing: { value: 2, units: 'PERCENT' }, stackChildPrimaryGrow: 1, stackChildAlignSelf: 'STRETCH' }),
  rec(12, 10, 'ELLIPSE', { size: { x: 20, y: 20 }, arcData: { startingAngle: 0, endingAngle: 3, innerRadius: 0.4 }, horizontalConstraint: 'CENTER', verticalConstraint: 'SCALE', opacity: 0.5, blendMode: 'MULTIPLY', visible: false, locked: true, mask: true }),
  rec(13, 1, 'GROUP', { size: { x: 10, y: 10 } }), rec(14, 13, 'RECTANGLE', { size: { x: 5, y: 5 }, cornerRadius: 2, rectangleCornerRadiiIndependent: true, rectangleTopLeftCornerRadius: 1 }),
  rec(15, 1, 'LINE', { size: { x: 50, y: 0 } }), rec(16, 1, 'STAR', { size: { x: 20, y: 20 }, count: 6, starInnerScale: 0.4 }), rec(17, 1, 'REGULAR_POLYGON', { size: { x: 20, y: 20 }, count: 5 }), rec(18, 1, 'SECTION', { size: { x: 100, y: 100 } }), rec(19, 1, 'ROUNDED_RECTANGLE', { size: { x: 10, y: 10 } }), rec(20, 1, 'BOOLEAN_OPERATION', { booleanOperation: 'UNION' }), rec(21, 20, 'RECTANGLE', {}), rec(22, 1, 'SLICE', { size: { x: 5, y: 5 } }), rec(23, 1, 'FRAME', { transform: { m00: 0, m01: 1, m02: 10, m10: -1, m11: 0, m12: 20 }, size: { x: 30, y: 40 } })])
addOpen('a component set with variant properties, instances with property assignments and swaps', [...BASE(), rec(20, 1, 'FRAME', { name: 'Set', componentPropDefs: [{ id: G(1, 1), name: 'kind', type: 'VARIANT' }, { id: G(1, 2), name: 'label', type: 'TEXT', initialValue: { textValue: { characters: 'Hi' } } }, { id: G(1, 3), name: 'on', type: 'BOOL', initialValue: { boolValue: true } }] }), rec(21, 20, 'SYMBOL', { name: 'kind=a', variantPropSpecs: [{ propDefId: G(1, 1), value: 'a' }], size: { x: 40, y: 20 } }), rec(22, 21, 'TEXT', { textData: { characters: 'x' }, parameterConsumptionMap: { entries: [{ variableField: 'TEXT_DATA', variableData: { value: { propRefValue: { defId: G(1, 2) } }, dataType: 'PROP_REF' } }] } }), rec(23, 21, 'RECTANGLE', { parameterConsumptionMap: { entries: [{ variableField: 'VISIBLE', variableData: { value: { propRefValue: { defId: G(1, 3) } }, dataType: 'PROP_REF' } }] } }), rec(24, 20, 'SYMBOL', { name: 'kind=b', variantPropSpecs: [{ propDefId: G(1, 1), value: 'b' }], size: { x: 40, y: 20 } }), rec(30, 2, 'INSTANCE', { size: { x: 80, y: 40 }, symbolData: { symbolID: G(0, 21), uniformScaleFactor: 2 }, componentPropAssignments: [{ defID: G(1, 2), value: { textValue: { characters: 'Yo' } } }, { defID: G(1, 3), value: { boolValue: false } }] }), rec(31, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 24) } })])
addOpen('a document id and plugin data saved with the file', [rec(0, null, 'DOCUMENT', { pluginData: [{ pluginID: 'pairdraw', key: 'documentId', value: 'saved-document' }] }), rec(1, 0, 'CANVAS'), rec(2, 1, 'FRAME', { pluginData: [{ pluginID: 'other', key: 'k', value: 'v' }, { pluginID: 'pairdraw', key: 'nodeType', value: 'GROUP' }] })])
addOpen('a board file', [...BASE(), rec(10, 1, 'FRAME'), rec(11, 1, 'TEXT', { textData: { characters: 'note' } })], { kind: 'board' })
addOpen('another kiwi version', [...BASE(), rec(10, 1, 'FRAME')], { version: 15 })
addOpen('a slot with content, duplicated slot content ids', [...BASE(), rec(20, 1, 'SYMBOL', { componentPropDefs: [{ id: G(1, 1), name: 's', type: 'SLOT' }] }), rec(21, 20, 'FRAME', { name: 'slot', isSlot: true, parameterConsumptionMap: { entries: [{ variableField: 'SLOT_CONTENT_ID', variableData: { value: { propRefValue: { defId: G(1, 1) } }, dataType: 'PROP_REF' } }] } }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) }, componentPropAssignments: [{ defID: G(1, 1), varValue: { value: { slotContentIdValue: { guid: G(0, 40) } }, dataType: 'SLOT_CONTENT_ID' } }] }), rec(40, 30, 'FRAME', { name: 'content' }), rec(41, 30, 'FRAME', { name: 'content 2' })])

const HASH = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]
const HEX = HASH.map((byte) => byte.toString(16).padStart(2, '0')).join('')
const imagePaint = { type: 'IMAGE', image: { hash: HASH }, imageScaleMode: 'FILL', opacity: 1, visible: true, blendMode: 'NORMAL' }
const PNG = unzipSync(new Uint8Array(readFileSync(join(FIXTURES, 'slots.fig'))))['thumbnail.png']
function addArchive(label: string, nodes: R[], extra: Array<{ name: string; data: Uint8Array; method?: number }>): void {
  documentCoverage.push(`open: ${label}`)
  const data = b64(zip([{ name: 'canvas.fig', data: canvas(nodes), method: 0 }, ...extra]))
  openLabels.push(`open: ${label}`)
  openLines.push(
    JSON.stringify([
      { op: 'editorCreate' },
      { op: 'figOpenDocument', data, name: 'a' },
      { op: 'figOpenDocument', data, populate: 'none', name: 'b' },
      { op: 'ioReadDocument', name: 'x.fig', data }
    ])
  )
}
const text = (value: string) => new TextEncoder().encode(value)
addArchive('an archive with images, fonts and a thumbnail', [...BASE(), rec(10, 1, 'RECTANGLE', { fillPaints: [imagePaint] }), rec(11, 1, 'FRAME', { fillPaints: [{ ...imagePaint, image: { hash: [9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9] } }] })], [
  { name: `images/${HEX}`, data: PNG, method: 0 },
  { name: 'images/ffee', data: new Uint8Array([1, 2, 3]) },
  { name: 'fonts.json', data: text('[["Inter","Bold"]]') },
  { name: 'meta.json', data: text('{"file_name":"x"}') }
])
addArchive('an archive with no images and a fonts list', [...BASE(), rec(10, 1, 'TEXT', { textData: { characters: 'a' }, fontName: font })], [{ name: 'fonts.json', data: text('[]') }])
addOpen('a saved document id, and one that a record already holds', [rec(0, null, 'DOCUMENT', { pluginData: [{ pluginID: 'pairdraw', key: 'documentId', value: '"saved-document"' }] }), rec(1, 0, 'CANVAS'), rec(2, 1, 'FRAME')])
addOpen('a saved document id that is a record id', [rec(0, null, 'DOCUMENT', { pluginData: [{ pluginID: 'pairdraw', key: 'documentId', value: '"0:2"' }] }), rec(1, 0, 'CANVAS'), rec(2, 1, 'FRAME')])
addOpen('grid layout with anchored children', [...BASE(), rec(10, 1, 'FRAME', { stackMode: 'GRID', gridRows: { entries: [{ id: G(2, 1), position: 'a' }, { id: G(2, 2), position: 'b' }] }, gridColumns: { entries: [{ id: G(2, 3), position: 'a' }] } }), rec(11, 10, 'RECTANGLE', { gridRowAnchor: G(2, 2), gridColumnAnchor: G(2, 3), gridRowSpan: 2, gridChildHorizontalAlign: 'CENTER', gridChildVerticalAlign: 'MAX' }), rec(12, 10, 'RECTANGLE', { gridRowAnchor: G(2, 9), gridColumnAnchor: G(2, 3), gridChildHorizontalAlign: 'MIN' }), rec(13, 1, 'RECTANGLE', { gridRowAnchor: G(2, 1) })])
addOpen('an instance with a layout scale and a saved size', [...component(), rec(30, 2, 'INSTANCE', { size: { x: 100, y: 50 }, symbolData: { symbolID: G(0, 20), uniformScaleFactor: 0.5 }, derivedSymbolData: [{ guidPath: { guids: [G(0, 22)] }, size: { x: 3, y: 4 }, transform: { m00: 1, m01: 0, m02: 5, m10: 0, m11: 1, m12: 6 } }], derivedSymbolDataLayoutVersion: 1 })])
addOpen('records of unsupported scene types under a page', [...BASE(), rec(10, 1, 'VARIABLE'), rec(11, 1, 'DOCUMENT')])

addOpen('prototype actions and overlays', [...BASE(), rec(10, 1, 'FRAME', { name: 'Overlay', overlayPositionType: 'TOP_RIGHT', overlayBackgroundInteraction: 'CLOSE_ON_CLICK_OUTSIDE' }), rec(11, 1, 'FRAME', { name: 'Manual', overlayPositionType: 'MANUAL' }), rec(12, 2, 'FRAME', { prototypeInteractions: [{ id: G(3, 1), event: { interactionType: 'ON_CLICK' }, actions: [{ connectionType: 'INTERNAL_NODE', navigationType: 'OVERLAY', transitionNodeID: G(0, 10), transitionType: 'DISSOLVE', transitionDuration: 0.3, easingType: 'IN_CUBIC' }, { connectionType: 'INTERNAL_NODE', navigationType: 'OVERLAY', transitionNodeID: G(0, 11), overlayRelativePosition: { x: 4, y: 5 } }, { connectionType: 'BACK' }, { connectionType: 'URL' }] }, { id: G(3, 2), event: { interactionType: 'AFTER_TIMEOUT', transitionTimeout: 2 }, isDeleted: true, actions: [] }] })])
// --- FigJam generated frames (slice E9c): sticky notes and shapes with text -------------------------
const slotPath = (slot: number) => ({ guids: [{ sessionID: 40000000, localID: slot }] })
const slotEntry = (slot: number, fields: R = {}): R => ({ guidPath: slotPath(slot), ...fields })
const generation = (...entries: R[]): R => ({ overrides: entries, useFineGrainedSyncing: false, diffOnlyRemovals: [] })
const derivedFrame = (...entries: R[]): R => ({ overrides: entries, version: 1 })
const place = (w: number, h: number, x = 0, y = 0): R => ({ size: { x: w, y: h }, transform: { m00: 1, m01: 0, m02: x, m10: 0, m11: 1, m12: y } })
const noteText = (characters: string, fontSize: number): R => ({ textData: { characters }, fontSize, fontName: font, fillPaints: [blue], visible: true })
const jam = { kind: 'board' as const }
const shapeKinds = ['SQUARE', 'ELLIPSE', 'DIAMOND', 'TRIANGLE_UP', 'TRIANGLE_DOWN', 'ROUNDED_RECTANGLE', 'PARALLELOGRAM_RIGHT', 'PARALLELOGRAM_LEFT', 'ENG_DATABASE', 'ENG_QUEUE', 'ENG_FILE', 'ENG_FOLDER', 'TRAPEZOID', 'PREDEFINED_PROCESS', 'SHIELD', 'DOCUMENT_SINGLE', 'DOCUMENT_MULTIPLE', 'MANUAL_INPUT', 'HEXAGON', 'CHEVRON', 'PENTAGON', 'OCTAGON', 'STAR', 'PLUS', 'ARROW_LEFT', 'ARROW_RIGHT', 'SUMMING_JUNCTION', 'OR', 'SPEECH_BUBBLE', 'INTERNAL_STORAGE']
addOpen('a sticky note with its generated sublayers', [...BASE(), rec(10, 1, 'STICKY', { size: { x: 240, y: 240 }, nodeGenerationData: generation(slotEntry(0, { fillPaints: [red], cornerRadius: 0 }), slotEntry(1, noteText('hello', 16)), slotEntry(2, noteText('me', 12))), derivedImmutableFrameData: derivedFrame(slotEntry(0, place(240, 240)), slotEntry(1, place(200, 24, 20, 20)), slotEntry(2, place(200, 16, 20, 204))) })], jam)
addOpen('a sticky note drawn at another scale, wide, without a background', [...BASE(), rec(10, 1, 'STICKY', { size: { x: 832, y: 480 }, nodeGenerationData: generation(slotEntry(1, noteText('big', 32)), slotEntry(2, noteText('who', 24))) })], jam)
addOpen('a sticky note without generation data, with only a body, with a repeated slot', [...BASE(), rec(10, 1, 'STICKY', { size: { x: 240, y: 240 } }), rec(11, 1, 'STICKY', { size: { x: 240, y: 240 }, nodeGenerationData: generation(slotEntry(1, noteText('only body', 16))) }), rec(12, 1, 'STICKY', { size: { x: 240, y: 240 }, nodeGenerationData: generation(slotEntry(2, noteText('first', 12)), slotEntry(2, noteText('second', 12)), { guidPath: { guids: [{ sessionID: 1, localID: 2 }] }, fillPaints: [blue] }, { guidPath: { guids: [{ sessionID: 40000000, localID: 3 }, { sessionID: 40000000, localID: 4 }] } }, { fillPaints: [blue] }) })], jam)
addOpen('shapes with text of every kind, with and without generated parts', [...BASE(), ...shapeKinds.map((kind, i) => rec(10 + i, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: kind, size: { x: 120 + 40 * (i % 7), y: 90 + 30 * (i % 5) }, shapeUserHeight: i % 2 ? 100 : 0, nodeGenerationData: i % 3 ? generation(slotEntry(0, { fillPaints: [red], strokePaints: [blue], strokeWeight: 2, cornerRadius: 3, effects: [shadow] }), slotEntry(1, { textData: { characters: `label ${i}` }, fontSize: 14, fontName: font, fillPaints: [blue], textAlignHorizontal: 'LEFT' })) : undefined, derivedImmutableFrameData: i % 4 === 0 ? derivedFrame(slotEntry(1, place(80, 20, 4, 5))) : undefined }))], jam)
addOpen('a shape with text without a background entry or a label entry', [...BASE(), rec(10, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'SQUARE', size: { x: 300, y: 300 }, nodeGenerationData: generation() }), rec(11, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'ROUNDED_RECTANGLE', size: { x: 320, y: 90 }, nodeGenerationData: generation(slotEntry(0, {})) }), rec(12, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'SQUARE', size: { x: 10, y: 10 } })], jam)
addOpen('a sticky note and a shape with text under a frame and in a component', [...BASE(), rec(10, 1, 'FRAME'), rec(11, 10, 'STICKY', { size: { x: 240, y: 240 }, nodeGenerationData: generation(slotEntry(1, noteText('in frame', 16))) }), rec(20, 1, 'SYMBOL'), rec(21, 20, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'DIAMOND', size: { x: 100, y: 100 }, nodeGenerationData: generation(slotEntry(1, noteText('in component', 14))) }), rec(30, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 20) } })], jam)

const UNSET = { sessionID: 4294967295, localID: 4294967295 }
const end = (target: R | null, magnet: string, x = 0, y = 0): R => ({ ...(target ? { endpointNodeID: target } : {}), position: { x, y }, magnet })
const connector = (id: number, parent: number, extra: R = {}): R => rec(id, parent, 'CONNECTOR', { size: { x: 100, y: 40 }, transform: { m00: 1, m01: 0, m02: 30, m10: 0, m11: 1, m12: 40 }, ...extra })
const twoShapes = (): R[] => [rec(10, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'SQUARE', size: { x: 80, y: 80 } }), rec(11, 1, 'SHAPE_WITH_TEXT', { shapeWithTextType: 'ELLIPSE', size: { x: 80, y: 80 }, transform: { m00: 1, m01: 0, m02: 300, m10: 0, m11: 1, m12: 100 } })]
addOpen('connectors bound to shapes, with labels, caps, control points and a label position', [...BASE(), ...twoShapes(),
  connector(20, 1, { connectorStart: end(G(0, 10), 'RIGHT', 1, 2), connectorEnd: end(G(0, 11), 'LEFT', 3, 4), connectorLineStyle: 'ELBOWED', connectorStartCap: 'ROUND', connectorEndCap: 'ARROW_EQUILATERAL', connectorControlPoints: [{ position: { x: 150, y: 80 }, axis: { x: 1, y: 0 } }, { position: { x: 200, y: 120 }, axis: { x: 0, y: 1 } }], connectorTextMidpoint: { section: 'MIDDLE_TO_END', offset: 0.25, offAxisOffset: 'ABOVE' }, nodeGenerationData: generation(slotEntry(0, { strokePaints: [blue], strokeWeight: 6 }), slotEntry(1, { textData: { characters: 'yes' }, fontSize: 14, fontName: font, fillPaints: [red] }), slotEntry(2, { fillPaints: [blue], cornerRadius: 4 })), derivedImmutableFrameData: derivedFrame(slotEntry(0, place(100, 40)), slotEntry(1, place(30, 20, 40, 10)), slotEntry(2, place(40, 24, 35, 8))) }),
  connector(21, 1, { connectorStart: end(G(0, 11), 'AUTO'), connectorEnd: end(G(0, 10), 'TOP'), connectorLineStyle: 'CURVED', connectorBezierControlPoints: [{ position: { x: 60, y: 60 }, axis: { x: 0, y: 1 } }, { position: { x: 90, y: 20 }, axis: { x: 1, y: 0 } }], connectorStartCap: 'NONE', connectorEndCap: 'DIAMOND_FILLED' }),
  connector(22, 1, { connectorStart: end(G(0, 10), 'CENTER'), connectorEnd: end(G(0, 11), 'EDGE'), connectorLineStyle: 'STRAIGHT', connectorTextMidpoint: { section: 'MIDDLE_TO_START', offset: 0.5 } })], jam)
addOpen('connectors with free ends, ends whose layers are missing, and defaults', [...BASE(), ...twoShapes(),
  connector(20, 1, { connectorStart: end(null, 'NONE', 5, 6), connectorEnd: end(UNSET, 'ABSOLUTE', 90, 30) }),
  connector(21, 1, { connectorStart: end(G(0, 99), 'AUTO', 7, 8), connectorEnd: end(G(0, 10), 'AUTO_HORIZONTAL') }),
  connector(22, 1, {}),
  connector(23, 1, { connectorStart: end(G(0, 10), 'RIGHT'), connectorEnd: end(G(0, 11), 'LEFT'), connectorTextMidpoint: { section: 'MIDDLE_TO_START', offset: 0.1, offAxisOffset: 'BELOW' }, connectorControlPoints: [{ position: { x: 1, y: 2 } }], connectorBezierControlPoints: [{ position: { x: 1, y: 2 } }], nodeGenerationData: generation(slotEntry(1, { textData: { characters: '' } })) })], jam)
addOpen('a connector inside a frame joined to a layer on another page', [...BASE(), rec(10, 1, 'FRAME'), rec(11, 10, 'RECTANGLE', { size: { x: 20, y: 20 } }), rec(12, 2, 'RECTANGLE', { size: { x: 20, y: 20 } }), connector(20, 10, { connectorStart: end(G(0, 11), 'RIGHT'), connectorEnd: end(G(0, 12), 'LEFT'), nodeGenerationData: generation(slotEntry(1, { textData: { characters: 'x' } })) })], jam)

// --- random documents ----------------------------------------------------------------------------
function randomDocument(): R[] {
  const nodes = BASE()
  let next = 10
  const pages = [1, 2, 3]
  const containers = [...pages]
  const components: number[] = []
  const styleIds: Array<{ id: number; kind: string }> = []
  const variableKeys: string[] = []
  const fresh = () => next++
  for (let i = 0; i < 1 + Math.floor(rand() * 3); i++) {
    const id = fresh()
    const kind = pick(['FILL', 'EFFECT', 'GRID', 'TEXT', 'STROKE'])
    nodes.push(rec(id, 3, kind === 'TEXT' ? 'TEXT' : 'RECTANGLE', { styleType: kind, key: `style-${id}`, version: chance(0.5) ? 'v' : undefined, ...(kind === 'FILL' || kind === 'STROKE' ? { fillPaints: [pick([red, blue])] } : kind === 'EFFECT' ? { effects: [shadow] } : kind === 'GRID' ? { layoutGrids: [grid] } : { fontSize: 10 + id, fontName: font }) }))
    styleIds.push({ id, kind })
  }
  if (chance(0.7)) {
    nodes.push(rec(fresh(), 3, 'VARIABLE_SET', { key: 'rs', version: 'v' }))
    for (let i = 0; i < 1 + Math.floor(rand() * 3); i++) {
      const id = fresh()
      const key = `rv-${id}`
      variableKeys.push(key)
      nodes.push(rec(id, 3, 'VARIABLE', { key, ...(chance(0.7) ? { version: 'v' } : {}) }))
    }
    if (chance(0.1)) nodes.push(rec(fresh(), 3, 'VARIABLE', { key: variableKeys[0], version: chance(0.5) ? 'v' : undefined }))
  }
  const styleRef = (): R => {
    const style = pick(styleIds)
    return chance(0.6) ? { guid: G(0, style.id) } : asset(`style-${style.id}`, chance(0.5) ? 'v' : undefined)
  }
  const variableRef = (): R => (chance(0.9) ? asset(pick(variableKeys.length ? variableKeys : ['none']), chance(0.7) ? 'v' : undefined) : asset('absent'))
  const decorate = (): R => {
    const extra: R = {}
    if (chance(0.25)) extra.styleIdForFill = styleRef()
    if (chance(0.1)) extra.styleIdForStrokeFill = styleRef()
    if (chance(0.1)) extra.styleIdForEffect = styleRef()
    if (chance(0.05)) extra.styleIdForGrid = styleRef()
    if (variableKeys.length && chance(0.3)) extra.variableConsumptionMap = { entries: [entry(pick(['OPACITY', 'CORNER_RADIUS', undefined as unknown as string]), alias(variableRef()))] }
    if (variableKeys.length && chance(0.2)) extra.fillPaints = [{ ...red, colorVar: alias(variableRef()) }]
    if (chance(0.1)) extra.phase = 'REMOVED'
    return extra
  }
  for (let i = 0; i < 4 + Math.floor(rand() * 14); i++) {
    const id = fresh()
    const parent = pick(containers)
    const kind = pick(['FRAME', 'FRAME', 'RECTANGLE', 'TEXT', 'SYMBOL', 'SYMBOL', 'INSTANCE', 'INSTANCE', 'GROUP'])
    const extra = decorate()
    if (kind === 'TEXT') {
      extra.textData = { characters: 'x', styleOverrideTable: chance(0.4) ? [{ styleID: 1, ...(chance(0.5) ? { styleIdForFill: styleRef() } : {}) }] : [] }
      if (chance(0.3)) extra.styleIdForText = styleRef()
    }
    if (kind === 'SYMBOL') components.push(id)
    if (kind === 'INSTANCE') {
      const target = components.length && chance(0.85) ? pick(components) : chance(0.5) ? pick(pages) : 9000 + id
      extra.symbolData = { symbolID: G(0, target), ...(chance(0.3) ? { symbolOverrides: [{ guidPath: { guids: [G(0, 5000 + id)] }, ...(chance(0.5) ? { styleIdForFill: styleRef() } : {}), opacity: 0.4 }] } : {}) }
      if (chance(0.15)) extra.componentPropAssignments = [{ defID: G(1, 1), value: { guidValue: G(0, components.length ? pick(components) : 77) } }]
    }
    if (kind === 'FRAME' && chance(0.15)) {
      extra.componentPropDefs = [{ id: G(1, id), type: pick(['VARIANT', 'BOOL', 'INSTANCE_SWAP']), name: 'p' }]
    }
    if (kind === 'SYMBOL' && chance(0.2)) extra.componentPropDefs = [{ id: G(2, id), name: 'q', type: 'BOOL', ...(chance(0.7) ? { parentPropDefId: G(1, pick(containers)) } : {}) }]
    nodes.push(rec(id, parent, kind, extra))
    if (kind === 'FRAME' || kind === 'SYMBOL' || kind === 'GROUP') containers.push(id)
  }
  if (chance(0.15)) nodes.push(rec(fresh(), 9999, 'FRAME'))
  return nodes
}
for (let i = 0; i < 90; i++) {
  const nodes = randomDocument()
  add(`random document ${i}`, nodes, [{}, { pageIds: [pick(['0:1', '0:2', '0:3'])] }])
}
