/**
 * Inputs for S5 part 2 and the part-1b leftovers: a fixed-seed generator of graphs with
 * auto-layout frames, texts, polygons and stars, connectors, shared style layers and OkHCL
 * paints; hand scripts for every argument error and the odd web citations; and the probe that
 * runs every part-2 read on a list of nodes.
 */
import { prng } from '../core/generate.ts'

const LAYOUT_MODES = ['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']
const ALIGNS = ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']
const SELF_ALIGNS = ['AUTO', 'STRETCH', 'MIN', 'CENTER']
const SIZINGS = ['FIXED', 'HUG']
const AUTO_RESIZES = ['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT', 'TRUNCATE']
const AXES = ['HORIZONTAL', 'VERTICAL']
const VALUES = ['FIXED', 'HUG', 'FILL']
const KINDS = ['fill', 'stroke', 'text', 'effect', 'grid']
const STYLE_TYPES = ['FILL', 'TEXT', 'EFFECT', 'GRID', null]
const FIGJAM_COLORS = ['black', 'red', 'blue', 'lightGray', 'white', 'violet', 'lightPink']
const FILL_MODES = ['fill', 'transparent', 'none']
const LINE_STYLES = ['solid', 'dashed', 'none']
const TEXT_SIZES = ['small', 'medium', 'large', 'extraLarge', 'huge']
const TYPEFACES = ['simple', 'bookish', 'technical', 'scribbled']
const FONTS = ['Inter', 'Merriweather', 'Roboto Mono', 'Figma Hand', 'Arial']

/** Palette colors as stored: black, red, a transparent stroke, and one off the palette. */
const PAINT_COLORS = [
  { r: 30 / 255, g: 30 / 255, b: 30 / 255, a: 1 },
  { r: 242 / 255, g: 72 / 255, b: 34 / 255, a: 1 },
  { r: 199 / 255, g: 150 / 255, b: 143 / 255, a: 1 },
  { r: 0.1, g: 0.2, b: 0.3, a: 1 },
  { r: 1, g: 1, b: 1, a: 1 },
  { r: 0, g: 0, b: 0, a: 1 }
]

/** OkHCL colors a write is given: in gamut, out of it, wrapped hues, clamped parts. */
export const OKHCL_COLORS: unknown[] = [
  { h: 120, c: 0.1, l: 0.5, a: 0.5 },
  { h: -30, c: 0.4, l: 0.7 },
  { h: 725, c: -1, l: 2, a: 3 },
  { h: 0, c: 0, l: 0 },
  { h: 250, c: 0.35, l: 0.45, a: 0 }
]

/** `createDefaultSourceMetadata()` with `id`. */
export function source(id: string | null): Record<string, unknown> {
  return {
    format: null,
    id,
    orderKey: null,
    editedFields: [],
    fig: {
      rawSize: null,
      rawTransform: null,
      rawNodeFields: {},
      layout: null,
      symbolOverrides: [],
      componentPropAssignments: [],
      derivedSymbolData: [],
      derivedSymbolDataLayoutVersion: null,
      uniformScaleFactor: null
    },
    drawio: null
  }
}

/** Every part-2 read on `ids`. */
export function probeTwo(ids: readonly string[]): unknown[] {
  const ops: unknown[] = [{ op: 'sharedStyleLayers' }]
  for (const kind of KINDS) {
    ops.push({ op: 'sharedStyleRefKey', kind })
    ops.push({ op: 'getSharedStyles', kind })
  }
  ops.push({ op: 'sharedStyleRefKey', kind: 'unknown' })
  ops.push({ op: 'attachedConnectors', ids: ids.slice(0, 3) })
  ops.push({ op: 'connectorsAffectedBy', ids: ids.slice(2, 5) })
  ops.push({ op: 'connectorsAffectedBy', ids: [] })
  for (const id of ids) {
    for (const op of [
      'aspectRatioLockEditable',
      'enforcedAspectRatio',
      'layoutSizingOptions',
      'connectorSublayers',
      'labelledConnector',
      'connectorLineStyle',
      'polygonCorners',
      'polygonOutline',
      'outlineSVGPath',
      'readWebCitation',
      'behaviourProperties',
      'missingBindings'
    ])
      ops.push({ op, id })
    for (const axis of AXES) {
      ops.push({ op: 'layoutSizing', id, axis })
      for (const value of VALUES) ops.push({ op: 'layoutSizingUpdates', id, axis, value })
    }
    for (const value of VALUES) ops.push({ op: 'layoutSizingError', id, value })
    ops.push({ op: 'recapturedAspectRatio', id, width: 100, height: 50 })
    ops.push({ op: 'attachedConnectors', ids: [id] })
    ops.push({ op: 'isRescalable', id }, { op: 'rescaleSubtree', id })
    ops.push({ op: 'createResizeSnapshot', id }, { op: 'collectResizeDescendants', rootId: id })
    ops.push({ op: 'computeConstrainedResizeChanges', rootId: id, width: 150, height: 40 })
    ops.push({ op: 'computeConstrainedResizeChanges', rootId: id, width: 3, height: 500.6 })
    ops.push({ op: 'shapeGeometryChanges', id, width: 50, height: 200 })
    ops.push({ op: 'scaleNodeChanges', id, scale: 2, scalePosition: true })
    ops.push({ op: 'scaleNodeChanges', id, scale: 1 })
    ops.push({ op: 'rescaleNodeTreeChanges', id, scale: 0.5 })
    ops.push({ op: 'resolveNodeFillColor', id, index: 0 })
    ops.push({ op: 'resolveNodeStrokeColor', id, index: 0, colorSpace: 'display-p3' })
    ops.push({ op: 'figJamTypefaceFields', id, typeface: 'technical' })
    ops.push({ op: 'figJamLineStyleFields', id, style: 'dashed' })
    ops.push({ op: 'figJamLineColorFields', id, color: 'red' })
    ops.push({ op: 'figJamShapePaint', id, color: 'blue', mode: 'transparent' })
    ops.push({ op: 'rangeFontStyle', id, run: 0 })
    ops.push({
      op: 'styleDetachmentChanges',
      id,
      changes: { fills: [], strokes: [], fontFamily: 'Inter', fontWeight: 700 }
    })
  }
  return ops
}

const PROPERTY_TYPES = ['VARIANT', 'BOOLEAN', 'TEXT', 'SLOT', 'INSTANCE_SWAP']

/** Behaviours bound to properties `p1`..`p4`, some to ones a component lacks. */
const BOUND_BEHAVIOURS: unknown[] = [
  { kind: 'toggle', booleans: { value: { propertyId: 'p1' } }, numbers: {}, parts: {} },
  { kind: 'textField', booleans: {}, texts: { value: { propertyId: 'p2' } }, numbers: {}, parts: {} },
  { kind: 'numberField', booleans: {}, texts: { text: { propertyId: 'p9' } }, numbers: {}, parts: {} },
  { kind: 'slider', booleans: {}, numbers: {}, parts: { track: 'p3', thumb: 'p4' }, states: { propertyId: 'p1' } },
  { kind: 'collapsible', booleans: {}, numbers: {}, parts: { trigger: 'p3' }, states: { propertyId: 'p2' } },
  { kind: 'progress', booleans: {}, numbers: {}, parts: {} },
  { kind: 'tabs', booleans: {}, numbers: {}, parts: { list: '' } },
  { kind: 'radioGroup', booleans: {}, numbers: {}, parts: { items: 'p4' } },
  { kind: 'button', booleans: {}, numbers: {}, parts: {} },
  { kind: 'switch', booleans: { value: { propertyId: 'p2' } }, numbers: {}, parts: {} }
]

/** A path blob: a move, a line, a quad, a cubic, then a command no reader knows. */
function blob(scale: number): Record<string, unknown> {
  const coords = [1.5, 2.25, 10, -3, 4, 4, 8, 0, 1e-7, 3.4e38, 5, 6, 7, 8]
  const commands = [1, 2, 3, 3, 4, 4, 4]
  const bytes: number[] = []
  let at = 0
  for (const command of commands) {
    if (command !== 3 && command !== 4) bytes.push(command)
    else if (bytes.at(-9) !== command) bytes.push(command)
    const view = new DataView(new ArrayBuffer(8))
    view.setFloat32(0, (coords[at] ?? 0) * scale, true)
    view.setFloat32(4, (coords[at + 1] ?? 0) * scale, true)
    at += 2
    bytes.push(...new Uint8Array(view.buffer))
  }
  bytes.push(9, 1, 2, 3)
  return { $bytes: bytes }
}

/** Fields a rescale scales, beyond size and paint: grids, effects, bindings, paths, runs. */
function scaledExtras(pick: <T>(items: readonly T[]) => T, chance: (p: number) => boolean): Record<string, unknown> {
  const extras: Record<string, unknown> = {}
  const constraints = ['MIN', 'MAX', 'CENTER', 'STRETCH', 'SCALE']
  if (chance(0.7)) extras.horizontalConstraint = pick(constraints)
  if (chance(0.7)) extras.verticalConstraint = pick(constraints)
  if (chance(0.2)) extras.flipX = true
  if (chance(0.2)) extras.flipY = true
  if (chance(0.2)) extras.maxWidth = pick([null, 40])
  if (chance(0.2)) extras.minHeight = pick([null, 60])
  if (chance(0.3)) extras.x = pick([-20, 5, 33.3, 90])
  if (chance(0.3)) extras.y = pick([-5, 12, 70])
  if (chance(0.4))
    extras.effects = [
      { type: pick(['DROP_SHADOW', 'INNER_SHADOW', 'LAYER_BLUR']), color: { r: 0, g: 0, b: 0, a: 0.5 }, offset: { x: 1, y: 2 }, radius: 4, spread: 1, visible: true }
    ]
  if (chance(0.3))
    extras.layoutGrids = [{ pattern: 'GRID', sectionSize: 8, visible: true }, { pattern: 'COLUMNS', count: 4, gutterSize: 10, offset: 0, alignment: 'STRETCH' }]
  if (chance(0.3)) extras.gridTemplateColumns = [{ sizing: 'FIXED', value: 100 }, { sizing: 'FR', value: 1 }]
  if (chance(0.3)) {
    extras.boundVariables = pick([{ width: 'v1' }, { fontSize: 'v2', opacity: 'v3' }, { x: 'v4', rotation: 'v5' }])
    extras.variableBindingScales = pick([{}, { width: 2 }, { fontSize: 0.5, height: 3 }])
  }
  if (chance(0.3)) extras.minWidth = pick([null, 10])
  if (chance(0.3)) extras.lineHeight = pick([null, { value: 20, unit: 'PIXELS' }, { value: 120, unit: 'PERCENT' }])
  if (chance(0.3)) extras.letterSpacing = pick([{ value: 2, unit: 'PIXELS' }, { value: 5, unit: 'PERCENT' }])
  if (chance(0.3)) extras.dashPattern = [2, 3]
  if (chance(0.3)) extras.fillGeometry = [{ windingRule: 'NONZERO', commandsBlob: blob(1) }]
  if (chance(0.2)) extras.strokeGeometry = [{ windingRule: 'EVENODD', commandsBlob: blob(2), fills: [] }]
  if (chance(0.3)) extras.textParagraphs = [{ indentation: 0, listType: 'NONE', paragraphSpacing: 4 }, { indentation: 1, listType: 'NONE' }]
  if (chance(0.3))
    extras.styleRuns = [
      {
        start: 0,
        length: 2,
        style: pick([
          { fontSize: 20, boundVariables: { fontSize: 'v' }, variableBindingScales: { fontSize: 3 } },
          { boundVariables: { lineHeight: 'v', letterSpacing: '' }, letterSpacing: { value: 2, unit: 'PIXELS' }, lineHeight: null },
          { textDecorationThickness: 2, textUnderlineOffset: null, boundVariables: {} }
        ])
      }
    ]
  if (chance(0.15)) {
    extras.derivedTextGlyphs = [{ x: 1, y: 2, fontSize: 12, commandsBlob: blob(1), rotation: pick([0, 0.5]), advance: 3 }, { x: 5, y: 2, fontSize: 12, commandsBlob: { $bytes: [] } }]
    extras.textPathBox = pick([null, { x: 1, y: 2, width: 30, height: 4 }])
  }
  return extras
}

/** `count` scripts from `seed`. */
export function generatePartTwoScripts(seed: number, count: number): unknown[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)] as T
  const chance = (p: number) => random() < p
  const scripts: unknown[][] = []
  for (let n = 0; n < count; n++) {
    const script: unknown[] = []
    const ids = ['0:1', '0:2']
    let next = 3
    const add = (type: string, parent: string, overrides: Record<string, unknown>) => {
      script.push({ op: 'createNode', type, parent, overrides })
      const id = `0:${next++}`
      ids.push(id)
      return id
    }
    const stroke = () => ({
      type: 'SOLID',
      align: 'CENTER',
      weight: pick([1, 4, 8]),
      color: pick(PAINT_COLORS),
      opacity: pick([0, 0.5, 1]),
      visible: chance(0.85),
      ...(chance(0.5) ? { dashPattern: pick([[], [4, 4], [16, 10]]) } : {})
    })
    const fill = () => ({
      type: 'SOLID',
      color: pick(PAINT_COLORS),
      opacity: pick([0, 0.5, 0.7, 1]),
      visible: chance(0.85)
    })
    const paints = () => ({
      fills: Array.from({ length: Math.floor(random() * 3) }, fill),
      strokes: Array.from({ length: Math.floor(random() * 3) }, stroke)
    })
    const containers = ['0:2']
    const frames = 1 + Math.floor(random() * 4)
    for (let i = 0; i < frames; i++) {
      const type = pick(['FRAME', 'FRAME', 'COMPONENT', 'INSTANCE', 'GROUP'])
      const overrides: Record<string, unknown> = {
        ...paints(),
        width: pick([0, 100, 240, 33.5]),
        height: pick([0, 80, 120]),
        ...(chance(0.3) ? { fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: blob(1) }] } : {}),
        layoutMode: pick(LAYOUT_MODES),
        counterAxisAlign: pick(ALIGNS),
        primaryAxisSizing: pick(SIZINGS),
        counterAxisSizing: pick(SIZINGS),
        layoutGrow: pick([0, 0, 1, 0.5]),
        layoutAlignSelf: pick(SELF_ALIGNS),
        layoutPositioning: pick(['AUTO', 'AUTO', 'ABSOLUTE'])
      }
      if (chance(0.3)) overrides.targetAspectRatio = pick([{ x: 2, y: 1 }, { x: 0, y: 1 }, { x: 100, y: 50 }])
      if (chance(0.5)) {
        overrides.componentPropertyDefinitions = Array.from({ length: Math.floor(random() * 4) }, () => ({
          id: pick(['p1', 'p2', 'p3', 'p4', 'p1']),
          name: 'Property',
          type: pick(PROPERTY_TYPES),
          defaultValue: ''
        }))
      }
      if (chance(0.5))
        overrides.pluginData = [{ pluginId: 'pairdraw', key: 'behaviour', value: JSON.stringify(pick(BOUND_BEHAVIOURS)) }]
      const parent = pick(containers)
      containers.push(add(type === 'COMPONENT' && chance(0.5) ? 'COMPONENT_SET' : type, parent, overrides))
    }
    const leaves = 2 + Math.floor(random() * 8)
    for (let i = 0; i < leaves; i++) {
      const type = pick(['TEXT', 'TEXT', 'POLYGON', 'STAR', 'RECTANGLE', 'ELLIPSE', 'VECTOR'])
      const overrides: Record<string, unknown> = {
        ...paints(),
        ...scaledExtras(pick, chance),
        width: pick([0, 10, 100, 37.5]),
        height: pick([0, 10, 80, 100]),
        layoutGrow: pick([0, 1]),
        layoutAlignSelf: pick(SELF_ALIGNS),
        layoutPositioning: pick(['AUTO', 'AUTO', 'ABSOLUTE'])
      }
      if (type === 'TEXT') {
        overrides.textAutoResize = pick(AUTO_RESIZES)
        overrides.fontFamily = pick(FONTS)
        overrides.fontSize = pick([12, 16, 20, 24, 32, 52, 80, 200])
        if (chance(0.5)) overrides.fontStyle = pick(['Bold', 'Regular', ''])
        if (chance(0.4))
          overrides.styleRuns = [
            { start: 0, length: 1, style: pick([{}, { fontStyle: 'Italic' }, { fontWeight: 700 }, { fontStyle: null, italic: true }]) }
          ]
      }
      if (type === 'VECTOR' && chance(0.6))
        overrides.vectorNetwork = {
          vertices: [{ x: 0, y: 0 }, { x: 10, y: 5, strokeCap: 'ROUND' }],
          segments: [{ start: 0, end: 1, tangentStart: { x: 1, y: 0 }, tangentEnd: { x: 0, y: 1 } }],
          regions: [{ windingRule: 'NONZERO', loops: [[0]] }]
        }
      if (type === 'POLYGON' || type === 'STAR') {
        overrides.pointCount = pick([3, 5, 8, 60, 2])
        overrides.starInnerRadius = pick([0.38, 0.1, 1])
        overrides.cornerRadius = pick([0, 4, 20, 1000, -5])
        overrides.cornerSmoothing = pick([0, 0.6, 1, 2])
      }
      if (chance(0.3)) overrides.targetAspectRatio = pick([{ x: 2, y: 1 }, { x: 1, y: 0 }])
      if (chance(0.2)) {
        overrides.sharedStyleType = pick(STYLE_TYPES)
        overrides.source = source(pick(['S:1', 'S:2', 'S:1', '']))
        overrides.name = pick(['b', 'B', 'a', 'Ä', '10', '9', ''])
      }
      if (chance(0.3)) {
        overrides.fillStyleId = pick(['S:1', '', null])
        overrides.strokeStyleId = pick(['S:2', null])
        overrides.textStyleId = pick(['S:3', null])
      }
      add(type, pick(containers), overrides)
    }
    const connectors = Math.floor(random() * 3)
    for (let i = 0; i < connectors; i++) {
      const end = () =>
        chance(0.7)
          ? { nodeId: pick(ids), magnet: 'AUTO', position: { x: 0, y: 0 } }
          : { nodeId: null, magnet: 'NONE', position: { x: 10, y: 20 } }
      const connector = add('CONNECTOR', pick(containers), { connectorStart: end(), connectorEnd: end() })
      if (chance(0.8)) {
        add('VECTOR', connector, { strokes: chance(0.8) ? [stroke()] : [] })
        add(pick(['RECTANGLE', 'FRAME']), connector, {})
        add(pick(['TEXT', 'TEXT', 'RECTANGLE']), connector, {})
      }
    }
    const writes = Math.floor(random() * 4)
    for (let i = 0; i < writes; i++) {
      const roll = random()
      const id = pick(ids)
      if (roll < 0.1) script.push({ op: 'rescaleNodeTree', rootId: id, scale: pick([2, 0.5, 1, 0.005]) })
      else if (roll < 0.3)
        script.push({ op: pick(['setNodeFillOkHCL', 'setNodeStrokeOkHCL']), id, index: pick([0, 1, 2]), color: pick(OKHCL_COLORS), ...(chance(0.3) ? { colorSpace: 'display-p3' } : {}) })
      else if (roll < 0.5) script.push({ op: 'withWebCitation', id, citation: pick(CITATIONS) })
      else if (roll < 0.6) script.push({ op: 'figJamTextSizeFields', size: pick(TEXT_SIZES), typeface: pick(TYPEFACES) })
      else if (roll < 0.7) script.push({ op: 'figJamLineStyleFields', id, style: pick(LINE_STYLES) })
      else if (roll < 0.95) script.push({ op: 'figJamShapePaint', id, labelId: pick(ids), color: pick(FIGJAM_COLORS), mode: pick(FILL_MODES) })
      else script.push({ op: 'deleteNode', id })
    }
    script.push(...probeTwo(ids))
    scripts.push(script)
  }
  return scripts
}

/** A valid citation with `changes`. */
function citation(changes: Record<string, unknown>): Record<string, unknown> {
  return {
    url: 'https://example.com/page',
    title: 'Example',
    quote: 'Words from the page.',
    readAt: '2026-12-10T08:00:00Z',
    ...changes
  }
}

/** Citations a write is given: odd URLs, timestamps, lengths and shapes. */
export const CITATIONS: unknown[] = [
  citation({}),
  citation({ url: '  https://example.com/a b  ' }),
  citation({ url: 'https://bücher.example/straße?q=ä#frag' }),
  citation({ url: 'https://xn--bcher-kva.example/' }),
  citation({ url: 'http://example.com:8080/x' }),
  citation({ url: 'https://example.com:99999/' }),
  citation({ url: 'https://example.com:443/' }),
  citation({ url: 'http://user:pass@example.com/%7Euser/%zz' }),
  citation({ url: 'https://[::1]:3000/path' }),
  citation({ url: 'http://192.168.0.1/' }),
  citation({ url: 'http://0x7f.1/' }),
  citation({ url: 'https://exa mple.com/' }),
  citation({ url: 'https:///nohost' }),
  citation({ url: 'https:example.com' }),
  citation({ url: 'HTTPS://EXAMPLE.COM' }),
  citation({ url: 'ftp://example.com/file' }),
  citation({ url: 'file:///etc/hosts' }),
  citation({ url: 'mailto:a@example.com' }),
  citation({ url: 'javascript:alert(1)' }),
  citation({ url: 'example.com' }),
  citation({ url: '//example.com/' }),
  citation({ url: '' }),
  citation({ url: 'http://' }),
  citation({ url: 'http://a.b\tc/' }),
  citation({ url: 'https://example.com/ ' }),
  citation({ url: 'https://ex­ample.com/' }),
  citation({ url: 'https://%65xample.com/' }),
  citation({ url: 'https://example.com%2F/' }),
  citation({ url: 'https://xn--/' }),
  citation({ url: 'https://xn--a.xn--bcher-kva/' }),
  citation({ url: 'https://XN--ZZ.EXAMPLE/' }),
  citation({ url: 'https://xn--a%2e/' }),
  citation({ url: 'https://%C3%A4.xn--/' }),
  citation({ url: 'https://\uff58n--a/' }),
  citation({ url: 'https://\u00e4.xn--zz/' }),
  citation({ url: 'https://xn--a.1/' }),
  citation({ url: 'https://١٢.example/' }),
  citation({ url: 'https://example.com/\ud800' }),
  citation({ url: `https://example.com/${'a'.repeat(2030)}` }),
  citation({ url: `https://example.com/${'a'.repeat(2029)}` }),
  citation({ url: 5 }),
  citation({ title: '   ' }),
  citation({ title: ` ${'t'.repeat(300)} ` }),
  citation({ title: 't'.repeat(301) }),
  citation({ quote: '' }),
  citation({ quote: 'q'.repeat(2001) }),
  citation({ readAt: '2026-12-10' }),
  citation({ readAt: '2026-12-10 08:00:00+07:00' }),
  citation({ readAt: '2026-12-10T08:00:00.123456789-0530' }),
  citation({ readAt: '2026-12-10T08:00:00.1234567890Z' }),
  citation({ readAt: '2026-12-10T24:00:00Z' }),
  citation({ readAt: '2026-02-31T08:00:00 +07' }),
  citation({ readAt: '2026-13-10T08:00:00Z' }),
  citation({ readAt: '2026-12-10T08:00:00' }),
  citation({ readAt: '2026-12-10T08:00:00+7:00' }),
  citation({ readAt: '２０２６-12-10T08:00:00Z' }),
  { url: 'https://example.com/', title: 'x', quote: '' },
  { ...citation({}), extra: true },
  [],
  null,
  '',
  0,
  'https://example.com/'
]

/** Hand scripts: every argument error of the part-2 ops, and each citation written and read. */
export function partTwoHandScripts(): unknown[][] {
  const layers: unknown[] = [
    { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { layoutMode: 'HORIZONTAL', counterAxisAlign: 'STRETCH' } },
    { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { textAutoResize: 'TRUNCATE', fills: [{ type: 'SOLID', color: PAINT_COLORS[0], opacity: 1, visible: true }] } },
    { op: 'createNode', type: 'STAR', parent: '0:2', overrides: { width: 100, height: 100, pointCount: 5, cornerRadius: 12, cornerSmoothing: 0.6 } }
  ]
  const errors: unknown[] = []
  const bad = [
    { op: 'layoutSizing', id: '0:4', axis: 'DIAGONAL' },
    { op: 'layoutSizing', id: '0:4' },
    { op: 'layoutSizing', id: 'nope', axis: 'HORIZONTAL' },
    { op: 'layoutSizingError', id: '0:4', value: 'AUTO' },
    { op: 'layoutSizingUpdates', id: '0:4', axis: 'HORIZONTAL', value: 5 },
    { op: 'recapturedAspectRatio', id: '0:4', width: 'x', height: 1 },
    { op: 'getSharedStyles', kind: 'paint' },
    { op: 'getSharedStyles' },
    { op: 'attachedConnectors', ids: 'x' },
    { op: 'attachedConnectors', ids: [1] },
    { op: 'attachedConnectors' },
    { op: 'connectorsAffectedBy', ids: ['0:3', '0:3'] },
    { op: 'figJamTextSizeFields', size: 'tiny' },
    { op: 'figJamTextSizeFields', size: 'small' },
    { op: 'figJamTextSizeFields', size: 'huge', typeface: 'scribbled' },
    { op: 'figJamTextSizeFields', size: 'huge', typeface: 'Comic' },
    { op: 'figJamTextSizeFields', size: 'huge', typeface: null },
    { op: 'figJamTypefaceFields', id: '0:4', typeface: 'bookish' },
    { op: 'figJamTypefaceFields', id: 'nope', typeface: 'bookish' },
    { op: 'figJamTypefaceFields', id: 'nope', typeface: 'x' },
    { op: 'figJamLineStyleFields', id: '0:4', style: 'dotted' },
    { op: 'figJamLineColorFields', id: '0:4', color: 'mauve' },
    { op: 'figJamLineColorFields', id: '0:5', color: 'lightTeal' },
    { op: 'figJamShapePaint', id: '0:4', color: 'red', mode: 'outline' },
    { op: 'figJamShapePaint', id: '0:4', labelId: 'nope', color: 'red', mode: 'fill' },
    { op: 'figJamShapePaint', id: '0:4', labelId: '0:4', color: 'black', mode: 'none' },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 1, color: OKHCL_COLORS[0] },
    { op: 'setNodeFillOkHCL', id: '0:4', index: -1, color: OKHCL_COLORS[0] },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0.5, color: OKHCL_COLORS[0] },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0, color: [] },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0, color: { h: 1, c: 1 } },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0, color: { h: 1, c: 1, l: 1, a: '1' } },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0, color: OKHCL_COLORS[1], colorSpace: 'rec2020' },
    { op: 'setNodeStrokeOkHCL', id: '0:4', index: 0, color: OKHCL_COLORS[1] },
    { op: 'setNodeFillOkHCL', id: '0:4', index: 0, color: OKHCL_COLORS[2], colorSpace: 'display-p3' },
    { op: 'resolveNodeFillColor', id: '0:4', index: 0, colorSpace: 'display-p3', documentColorSpace: 'srgb' },
    { op: 'resolveNodeFillColor', id: '0:4', index: 3 },
    { op: 'resolveNodeFillColor', id: '0:4', index: 0, documentColorSpace: 5 },
    { op: 'resolveNodeStrokeColor', id: '0:4', index: -1 },
    { op: 'rangeFontStyle', id: '0:4', run: 0 },
    { op: 'rangeFontStyle', id: '0:4', run: -1 },
    { op: 'rangeFontStyle', id: '0:4', run: 0.5 },
    { op: 'styleDetachmentChanges', id: '0:4', changes: { fontWeight: 'bold' } },
    { op: 'styleDetachmentChanges', id: '0:4', changes: 5 },
    { op: 'withWebCitation', id: 'nope', citation: CITATIONS[0] },
    { op: 'assertRescaleFactor', scale: { $num: 'NaN' } },
    { op: 'assertRescaleFactor', scale: { $num: 'Infinity' } },
    { op: 'assertRescaleFactor', scale: 0.001 },
    { op: 'assertRescaleFactor', scale: 0.01 },
    { op: 'assertRescaleFactor', scale: -1 },
    { op: 'assertRescaleFactor' },
    { op: 'scaleNodeChanges', id: '0:4', scale: 2, scalePosition: 'yes' },
    { op: 'rescaleNodeTree', rootId: '0:1', scale: 2 },
    { op: 'rescaleNodeTree', rootId: 'nope', scale: 2 },
    { op: 'rescaleNodeTree', rootId: 'nope', scale: 0 },
    { op: 'rescaleNodeTree', rootId: '0:3', scale: 3 },
    { op: 'rescaleNodeTreeChanges', id: '0:2', scale: 0.5 },
    { op: 'computeConstrainedResizeChanges', rootId: 'nope', width: 1, height: 1 },
    { op: 'computeConstrainedResizeChanges', rootId: '0:3', width: 'x', height: 1 },
    { op: 'collectResizeDescendants', rootId: 'nope' },
    { op: 'collectResizeDescendants' },
    { op: 'shapeGeometryChanges', id: '0:4', width: 1 }
  ]
  errors.push(...bad)
  const citations: unknown[] = []
  for (const value of CITATIONS) {
    citations.push({ op: 'withWebCitation', id: '0:4', citation: value })
    citations.push({ op: 'withPluginData', id: '0:4', field: 'webCitation', value })
    citations.push({ op: 'readWebCitation', id: '0:4' })
    citations.push({ op: 'updateNode', id: '0:4', changes: { pluginData: [{ pluginId: 'pairdraw', key: 'webCitation', value: JSON.stringify(value) }] } })
    citations.push({ op: 'readWebCitation', id: '0:4' })
  }
  return [
    [...layers, ...errors],
    [...layers, ...citations],
    [...layers, ...probeTwo(['0:1', '0:2', '0:3', '0:4', '0:5'])]
  ]
}
