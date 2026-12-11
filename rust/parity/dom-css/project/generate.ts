/**
 * Fixed-seed generator of `runProjectScript` scripts (the `sceneNodesToDesignDocument` parity
 * driver): random scene trees of the projection's ported subset, built with S1 operations, then
 * one projection op over a chosen set of roots.
 *
 * The subset is the ones the port in `rust/shared/dom-css-project` handles: boxes, paint,
 * strokes, effects, layout (flex and grid), positioning, masks, mode-free text without style
 * runs, lists or paragraph spacing. It never emits IMAGE fills, vector-shaped layers, icons,
 * variable-bound fields or title text, so every generated case reaches a ported branch instead
 * of a decline.
 */
import { readIcon } from '../../../../packages/scene-graph/src/icons/index.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'

import { prng } from '../../scene-graph/core/generate.ts'
import { blob } from '../../scene-graph/spatial/hand.ts'

const PAGE = '0:2'
const CONTAINERS = [
  'FRAME',
  'FRAME',
  'FRAME',
  'GROUP',
  'SECTION',
  'COMPONENT',
  'INSTANCE',
  'BOOLEAN_OPERATION'
]
const LEAVES = [
  'RECTANGLE',
  'RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'TEXT',
  'LINE',
  'SLICE',
  'ROUNDED_RECTANGLE',
  'VECTOR',
  'VECTOR',
  'STAR',
  'POLYGON'
]
const ROTATIONS = [0, 0, 0, 0, 15, 30, 45, 90, -90, 180, -135]
const BLEND_MODES = [
  'NORMAL',
  'PASS_THROUGH',
  'DARKEN',
  'MULTIPLY',
  'COLOR_BURN',
  'LIGHTEN',
  'SCREEN',
  'LINEAR_DODGE',
  'LINEAR_BURN',
  'COLOR_DODGE',
  'OVERLAY',
  'SOFT_LIGHT',
  'HARD_LIGHT',
  'DIFFERENCE',
  'EXCLUSION',
  'HUE',
  'SATURATION',
  'COLOR',
  'LUMINOSITY'
]
const EFFECTS = ['DROP_SHADOW', 'DROP_SHADOW', 'LAYER_BLUR', 'FOREGROUND_BLUR', 'INNER_SHADOW', 'BACKGROUND_BLUR']
const DECORATIONS = ['NONE', 'NONE', 'UNDERLINE', 'STRIKETHROUGH']
const DECORATION_STYLES = ['SOLID', 'SOLID', 'DOTTED', 'WAVY']
const TEXT_CASES = ['ORIGINAL', 'ORIGINAL', 'UPPER', 'LOWER', 'TITLE']
/** Font families that put `</style` into the stylesheet, for the bundle's escaping. */
const FONT_FAMILIES = ['Inter', 'Roboto', 'A B C', 'A</style>B', 'C</STYLE>D', 'E</style']
const ASSET_BASES = [
  'assets',
  'Card #1.assets',
  'a b/c+d.assets',
  "q'(1).assets",
  'ünï.assets',
  'sub/dir.assets'
]
const TEXT_ALIGN = ['LEFT', 'LEFT', 'LEFT', 'CENTER', 'RIGHT', 'JUSTIFIED']

interface Layer {
  id: string
  type: string
  parent: string
  children: string[]
}

class Generator {
  private readonly layers: Layer[] = []
  private readonly ops: unknown[] = []

  constructor(private readonly random: () => number) {}

  private int(n: number): number {
    return Math.floor(this.random() * n)
  }

  private pick<T>(list: readonly T[]): T {
    return list[this.int(list.length)]
  }

  private chance(p: number): boolean {
    return this.random() < p
  }

  private coord(): number {
    return this.int(320) - 40
  }

  /** A plain number, sometimes fractional, so the plain JS number formatting is reached. */
  private size(): number {
    if (this.chance(0.08)) return 0
    if (this.chance(0.15)) return Math.round(this.random() * 1500) / 10
    return this.int(150) + 1
  }

  private color(): Record<string, number> {
    return { r: this.pick([0, 0.5, 1]), g: this.pick([0, 0.25, 1]), b: this.pick([0, 0.75, 1]), a: this.pick([0, 0.5, 1]) }
  }

  private gradientStops(): Record<string, unknown>[] {
    const count = this.int(3) + 2
    return Array.from({ length: count }, (_, index) => ({
      position: index / (count - 1),
      color: this.color()
    }))
  }

  private paint(): Record<string, unknown> {
    const kind = this.pick([
      'SOLID',
      'SOLID',
      'SOLID',
      'GRADIENT_LINEAR',
      'GRADIENT_RADIAL',
      'GRADIENT_ANGULAR',
      'GRADIENT_DIAMOND'
    ])
    if (kind === 'SOLID')
      return { type: 'SOLID', visible: this.chance(0.9), opacity: this.pick([0, 0.5, 1]), color: this.color() }
    const fill: Record<string, unknown> = {
      type: kind,
      visible: this.chance(0.9),
      opacity: this.pick([0, 0.5, 1]),
      gradientStops: this.gradientStops()
    }
    if (this.chance(0.5))
      fill.gradientTransform = {
        m00: this.pick([1, 0.7071067811865476, 0]),
        m01: this.pick([0, 0.7071067811865476, -0.7071067811865476]),
        m02: this.pick([0, 0.25, -0.5]),
        m10: this.pick([0, -0.7071067811865476, 0.7071067811865476]),
        m11: this.pick([1, 0.5]),
        m12: this.pick([0, 0.5])
      }
    return fill
  }

  private stroke(): Record<string, unknown> {
    const stroke: Record<string, unknown> = {
      ...this.paint(),
      weight: this.pick([1, 2, 3, 8]),
      align: this.pick(['CENTER', 'INSIDE', 'OUTSIDE'])
    }
    if (this.chance(0.2)) stroke.dashPattern = this.pick([[4, 2], [1], []])
    return stroke
  }

  private effect(): Record<string, unknown> {
    return {
      type: this.pick(EFFECTS),
      visible: this.chance(0.85),
      radius: this.pick([0, 4, 10]),
      spread: this.pick([0, 0, 3, -2]),
      offset: { x: this.int(13) - 6, y: this.int(13) - 6 },
      color: { r: 0, g: 0, b: 0, a: 0.5 }
    }
  }

  private text(): string {
    return this.pick([
      '',
      'Hello',
      'Two words',
      'line one\nline two',
      '\n\n',
      'مرحبا',
      'Ünïcode',
      'a\n\nb',
      'x'.repeat(this.int(40)),
      'tab\there'
    ])
  }

  private runs(text: string): Record<string, unknown>[] {
    const count = this.int(3) + 1
    const runs: Record<string, unknown>[] = []
    let at = this.int(3)
    for (let index = 0; index < count; index++) {
      const length = this.pick([0, 1, 2, this.int(6)])
      const style: Record<string, unknown> = {}
      if (this.chance(0.4)) style.fontFamily = this.pick(FONT_FAMILIES)
      if (this.chance(0.5)) style.fontSize = this.pick([8, 16, 24.5])
      if (this.chance(0.4)) style.fontWeight = this.pick([300, 700])
      if (this.chance(0.3)) style.italic = this.chance(0.5)
      if (this.chance(0.3)) style.letterSpacing = { unit: 'PIXELS', value: this.pick([0, 2]) }
      if (this.chance(0.2)) style.letterSpacing = { unit: 'PERCENT', value: this.pick([0, 5]) }
      if (this.chance(0.3)) style.lineHeight = this.pick([null, { unit: 'PIXELS', value: 22 }])
      if (this.chance(0.3)) style.fills = [this.paint()]
      if (this.chance(0.3)) style.textDecoration = this.pick(DECORATIONS)
      if (this.chance(0.2)) style.textDecorationStyle = this.pick(DECORATION_STYLES)
      if (this.chance(0.2)) style.textDecorationThickness = this.pick([null, 1])
      if (this.chance(0.2)) style.textUnderlineOffset = this.pick([null, 2])
      if (this.chance(0.2)) style.textDecorationSkipInk = this.chance(0.5)
      if (this.chance(0.2)) style.textDecorationFills = this.chance(0.5) ? [this.paint()] : []
      if (this.chance(0.3)) style.textCase = this.pick(TEXT_CASES)
      if (this.chance(0.35))
        style.hyperlink = this.pick([
          { type: 'URL', value: 'https://example.com/a' },
          { type: 'URL', value: 'mailto:a@b.co' },
          { type: 'URL', value: 'tel:+1555' },
          { type: 'URL', value: 'ftp://example.com' },
          { type: 'URL', value: 'not a url' },
          { type: 'URL', value: 'HTTPS://EXAMPLE.COM' },
          { type: 'NODE', value: '0:3' },
          null
        ])
      runs.push({ start: at, length, style })
      at += this.pick([0, length, 1, 2])
    }
    return runs
  }

  private paragraphStyles(count: number): Record<string, unknown>[] {
    const list = (): Record<string, unknown> => {
      const style: Record<string, unknown> = {
        listType: this.pick(['NONE', 'NONE', 'ORDERED', 'UNORDERED']),
        indentation: this.pick([0, 0, 1, 2, 3])
      }
      if (this.chance(0.3)) style.paragraphSpacing = this.pick([0, 4])
      if (this.chance(0.3)) style.paragraphIndent = this.pick([0, 8])
      if (this.chance(0.3)) style.listSpacing = this.pick([0, 6])
      return style
    }
    return Array.from({ length: count }, list)
  }

  /** A vector network: an open path, a closed loop or a corner, some ends with arrow caps. */
  private network(w: number, h: number): Record<string, unknown> {
    const cap = () => (this.chance(0.3) ? { strokeCap: this.pick(['NONE', 'ROUND', 'SQUARE', 'ARROW_LINES']) } : {})
    const join = () => (this.chance(0.2) ? { strokeJoin: this.pick(['MITER', 'BEVEL', 'ROUND']) } : {})
    const zero = { x: 0, y: 0 }
    const handle = () => (this.chance(0.3) ? { x: this.int(41) - 20, y: this.int(41) - 20 } : zero)
    const vertices = [
      { x: 0, y: 0, ...cap() },
      { x: w, y: this.int(Math.max(1, Math.round(h))), ...join() },
      { x: this.int(Math.max(1, Math.round(w))), y: h, ...cap() }
    ]
    const segment = (start: number, end: number) => ({
      start,
      end,
      tangentStart: handle(),
      tangentEnd: handle()
    })
    const shape = this.int(4)
    if (shape === 0) return { vertices: vertices.slice(0, 2), segments: [segment(0, 1)], regions: [] }
    if (shape === 1) return { vertices, segments: [segment(0, 1), segment(1, 2)], regions: [] }
    const segments = [segment(0, 1), segment(1, 2), segment(2, 0)]
    if (shape === 2) return { vertices, segments, regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }] }
    return {
      vertices: [...vertices, { x: w / 2, y: -10, ...cap() }],
      segments: [...segments, segment(1, 3)],
      regions: [{ windingRule: 'EVENODD', loops: [[0, 1, 2]] }]
    }
  }

  private textOverrides(o: Record<string, unknown>): void {
    o.text = this.text()
    if (this.chance(0.5)) o.styleRuns = this.runs(String(o.text))
    if (this.chance(0.6)) o.textParagraphs = this.paragraphStyles(String(o.text).split('\n').length)
    if (this.chance(0.2)) o.hangingList = true
    if (this.chance(0.3)) o.paragraphSpacing = this.pick([0, 6])
    if (this.chance(0.3)) o.paragraphIndent = this.pick([0, 10])
    if (this.chance(0.3)) o.listSpacing = this.pick([0, 5])
    if (this.chance(0.6)) o.fontFamily = this.pick(FONT_FAMILIES)
    if (this.chance(0.7)) o.fontSize = this.pick([0, 1, 12.5, 16, 40])
    if (this.chance(0.5)) o.fontWeight = this.pick([100, 400, 600, 900])
    if (this.chance(0.4)) o.italic = true
    if (this.chance(0.4)) o.letterSpacing = { unit: 'PIXELS', value: this.pick([0, 0.5, -1, 3]) }
    if (this.chance(0.3)) o.letterSpacing = { unit: 'PERCENT', value: this.pick([0, 5, -2]) }
    if (this.chance(0.4)) o.lineHeight = this.pick([null, { unit: 'PIXELS', value: 20 }, { unit: 'PERCENT', value: 150 }])
    if (this.chance(0.5)) o.textAlignHorizontal = this.pick(TEXT_ALIGN)
    if (this.chance(0.4)) o.textAutoResize = this.pick(['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT'])
    if (this.chance(0.3)) o.textDirection = this.pick(['AUTO', 'LTR', 'RTL'])
    if (this.chance(0.5)) o.textDecoration = this.pick(DECORATIONS)
    if (this.chance(0.4)) o.textDecorationStyle = this.pick(DECORATION_STYLES)
    if (this.chance(0.3)) o.textDecorationThickness = this.pick([null, 0, 2])
    if (this.chance(0.3)) o.textUnderlineOffset = this.pick([null, 1, 4])
    if (this.chance(0.3)) o.textDecorationSkipInk = this.chance(0.5)
    if (this.chance(0.4))
      o.textDecorationFills = this.chance(0.8) ? [this.paint(), { ...this.paint(), visible: true }] : []
    if (this.chance(0.5)) o.textCase = this.pick(TEXT_CASES)
    if (this.chance(0.3)) o.maxLines = this.pick([null, 1, 2])
  }

  private overrides(type: string): Record<string, unknown> {
    const o: Record<string, unknown> = {
      x: this.coord(),
      y: this.coord(),
      width: this.size(),
      height: this.size()
    }
    if (this.chance(0.35)) o.rotation = this.pick(ROTATIONS)
    if (this.chance(0.15)) o.flipX = true
    if (this.chance(0.15)) o.flipY = true
    if (this.chance(0.1)) o.visible = false
    if (this.chance(0.1)) o.locked = true
    if (this.chance(0.05)) o.internalOnly = true
    if (this.chance(0.2)) {
      o.isMask = true
      if (this.chance(0.7)) o.maskType = this.pick(['VECTOR', 'VECTOR', 'ALPHA', 'LUMINANCE'])
    }
    if (this.chance(0.4)) o.opacity = this.pick([0, 0.25, 0.5, 1])
    if (this.chance(0.4)) o.fills = Array.from({ length: this.int(3) + 1 }, () => this.paint())
    if (this.chance(0.35)) o.strokes = Array.from({ length: this.int(3) + 1 }, () => this.stroke())
    if (this.chance(0.15)) o.dashPattern = this.pick([[4, 2], [1, 1], []])
    if (this.chance(0.15)) {
      o.independentStrokeWeights = true
      o.borderTopWeight = this.pick([0, 1, 2.5])
      o.borderRightWeight = this.pick([0, 1, 3])
      o.borderBottomWeight = this.pick([0, 2, 4])
      o.borderLeftWeight = this.pick([0, 1, 5])
    }
    if (this.chance(0.25)) o.effects = Array.from({ length: this.int(3) + 1 }, () => this.effect())
    if (this.chance(0.35)) o.blendMode = this.pick(BLEND_MODES)
    if (this.chance(0.3)) o.minWidth = this.pick([null, 0, 10, 200])
    if (this.chance(0.3)) o.maxWidth = this.pick([null, 20, 400])
    if (this.chance(0.3)) o.minHeight = this.pick([null, 0, 8, 300])
    if (this.chance(0.3)) o.maxHeight = this.pick([null, 30, 500])
    if (this.chance(0.25)) o.layoutPositioning = this.pick(['AUTO', 'ABSOLUTE'])
    if (this.chance(0.35))
      o.constraints = {
        horizontal: this.pick(['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE']),
        vertical: this.pick(['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE'])
      }
    if (this.chance(0.3)) o.layoutGrow = this.pick([0, 0, 1])
    if (this.chance(0.3)) o.layoutAlignSelf = this.pick(['AUTO', 'MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE'])
    if (this.chance(0.3)) o.layoutDirection = this.pick(['LTR', 'RTL'])
    if (type === 'FRAME' || type === 'COMPONENT' || type === 'INSTANCE' || type === 'GROUP' || type === 'SECTION') {
      if (this.chance(0.3)) o.clipsContent = true
      if (this.chance(0.5)) o.layoutMode = this.pick(['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID'])
      if (this.chance(0.3)) o.primaryAxisSizing = this.pick(['FIXED', 'HUG'])
      if (this.chance(0.3)) o.counterAxisSizing = this.pick(['FIXED', 'HUG'])
      if (this.chance(0.3)) o.primaryAxisAlign = this.pick(['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_AROUND'])
      if (this.chance(0.3)) o.counterAxisAlign = this.pick(['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE'])
      if (this.chance(0.3)) o.itemSpacing = this.pick([0, 0, 4, 12.5])
      if (this.chance(0.2)) o.counterAxisSpacing = this.pick([0, 6])
      if (this.chance(0.2)) o.layoutWrap = this.pick(['NO_WRAP', 'WRAP'])
      const padding = this.pick([
        [0, 0, 0, 0],
        [4, 4, 4, 4],
        [0, 8, 0, 8],
        [1, 2, 3, 4]
      ])
      o.paddingTop = padding[0]
      o.paddingRight = padding[1]
      o.paddingBottom = padding[2]
      o.paddingLeft = padding[3]
      if (this.chance(0.2)) o.gridColumnGap = this.pick([0, 5])
      if (this.chance(0.2)) o.gridRowGap = this.pick([0, 7])
      if (this.chance(0.2))
        o.gridTemplateColumns = Array.from({ length: this.int(3) + 1 }, () =>
          this.pick([
            { sizing: 'FR', value: 1 },
            { sizing: 'FIXED', value: 40 },
            { sizing: 'AUTO', value: 0 }
          ])
        )
      if (this.chance(0.15))
        o.gridTemplateRows = Array.from({ length: this.int(2) + 1 }, () =>
          this.pick([
            { sizing: 'FR', value: 2 },
            { sizing: 'FIXED', value: 30 }
          ])
        )
      if (this.chance(0.15))
        o.gridPosition = { column: this.int(3), row: this.int(2), columnSpan: this.int(3), rowSpan: this.int(2) }
    }
    if (type === 'RECTANGLE' || type === 'ROUNDED_RECTANGLE') {
      if (this.chance(0.4)) o.cornerRadius = this.pick([0, 4, 12.5])
      if (this.chance(0.25)) {
        o.independentCorners = true
        o.topLeftRadius = this.pick([0, 8])
        o.topRightRadius = this.pick([0, 4])
        o.bottomRightRadius = this.pick([0, 2])
        o.bottomLeftRadius = this.pick([0, 0])
      }
    }
    if (type === 'VECTOR' && this.chance(0.9)) o.vectorNetwork = this.network(Number(o.width), Number(o.height))
    if (type === 'VECTOR' && this.chance(0.7)) {
      const w = Number(o.width)
      const h = Number(o.height)
      o.fillGeometry = [
        {
          commandsBlob: blob([[1, 0, 0], [2, w, 0], [4, w, h / 2, w / 2, h, 0, h], [3, w / 3, h / 2, 0, 0], [0]]),
          windingRule: 'NONZERO'
        }
      ]
    }
    if (type === 'BOOLEAN_OPERATION' && this.chance(0.5)) {
      const w = Number(o.width)
      const h = Number(o.height)
      o.fillGeometry = [
        {
          commandsBlob: blob([[1, 0, 0], [2, w, 0], [2, w, h], [2, 0, h], [0]]),
          windingRule: this.pick(['NONZERO', 'EVENODD'])
        }
      ]
    }
    if (type === 'STAR' || type === 'POLYGON') {
      o.pointCount = this.int(5) + 3
      if (type === 'STAR') o.starInnerRadius = this.pick([0.3, 0.5, 0.9])
    }
    if (type === 'TEXT') this.textOverrides(o)
    return o
  }

  private create(type: string, parent: Layer | null): void {
    const id = `0:${this.layers.length + 3}`
    this.ops.push({ op: 'createNode', type, parent: parent?.id ?? PAGE, overrides: this.overrides(type) })
    this.layers.push({ id, type, parent: parent?.id ?? PAGE, children: [] })
    parent?.children.push(id)
  }

  build(size: number): void {
    for (let i = 0; i < size; i++) {
      const parents = this.layers.filter((l) => CONTAINERS.includes(l.type))
      const parent = parents.length > 0 && this.chance(0.75) ? this.pick(parents) : null
      this.create(this.chance(0.45) ? this.pick(CONTAINERS) : this.pick(LEAVES), parent)
    }
  }

  private ids(): string[] {
    return Array.from({ length: this.int(3) + 1 }, () => this.pick(this.layers).id)
  }

  /** The projection at the end of the script: roots, random layers, or the page itself. */
  project(): void {
    const op: Record<string, unknown> = {
      op: 'sceneNodesToDesignDocument',
      tokens: false,
      vectorElement: true
    }
    const roll = this.random()
    if (roll < 0.4) {
      op.nodeIds = this.layers.filter((layer) => layer.parent === PAGE).map((layer) => layer.id)
      if (this.chance(0.4)) op.nodeIds = [...(op.nodeIds as string[]), PAGE]
    } else if (roll < 0.8) op.nodeIds = this.ids()
    else op.nodeIds = [PAGE]
    if (this.chance(0.2)) op.includeSourceIds = this.chance(0.5)
    if (this.chance(0.2)) op.includeLayerNames = true
    this.ops.push(op)
  }

  script(): unknown[] {
    this.project()
    return this.ops
  }

  /** The projection followed by `exportHTMLBundle` over the document it produced. */
  bundleScript(): unknown[] {
    this.project()
    const html = this.pick(['fragment', 'standalone', 'fragment', 'standalone', 'page'])
    const style = this.pick(['inline', 'inline', 'inline', 'tailwind'])
    const op: Record<string, unknown> = {
      op: 'exportHTMLBundle',
      html,
      style: html === 'standalone' && style === 'tailwind' ? 'inline' : style,
      assets: this.pick(['inline', 'external', 'external', 'other']),
      assetBasePath: this.pick(ASSET_BASES)
    }
    this.ops.push(op)
    return this.ops
  }
}

/** `count` scripts of a random tree of about `size` layers, from `seed`. */
export function generateScripts(seed: number, count: number, size: number): unknown[][] {
  const random = prng(seed)
  return Array.from({ length: count }, () => {
    const generator = new Generator(random)
    generator.build(Math.max(1, Math.floor(size / 2) + Math.floor(random() * size)))
    return generator.script()
  })
}

/** The same trees, projected and then bundled with random supported options. */
export function generateBundleScripts(seed: number, count: number, size: number): unknown[][] {
  const random = prng(seed)
  return Array.from({ length: count }, () => {
    const generator = new Generator(random)
    generator.build(Math.max(1, Math.floor(size / 2) + Math.floor(random() * size)))
    return generator.bundleScript()
  })
}

/**
 * Whether a loaded node and its subtree stay in the projection's ported subset: no vector, star
 * or polygon shapes or icons, no image or other non-solid, non-gradient paint, no field bound to
 * a variable, and (for text) no style runs, list or paragraph spacing.
 */
export function supported(node: SceneNode): boolean {
  const type = node.type
  if (type === 'CONNECTOR' || type === 'SHAPE_WITH_TEXT' || type === 'STICKY' || type === 'SCRIPT' || type === 'INSTANCE')
    return false
  if (readIcon(node) !== null) return false
  const paints = [...node.fills, ...node.strokes]
  if (paints.some((paint) => !['SOLID', 'GRADIENT_LINEAR', 'GRADIENT_RADIAL', 'GRADIENT_ANGULAR', 'GRADIENT_DIAMOND'].includes(paint.type)))
    return false
  const bound = Object.keys(node.boundVariables ?? {})
  const projected = [
    'width',
    'height',
    'fills/0/color',
    'strokes/0/color',
    'strokeWeight',
    'borderTopWeight',
    'borderRightWeight',
    'borderBottomWeight',
    'borderLeftWeight',
    'cornerRadius',
    'topLeftRadius',
    'topRightRadius',
    'bottomRightRadius',
    'bottomLeftRadius',
    'paddingTop',
    'paddingRight',
    'paddingBottom',
    'paddingLeft',
    'itemSpacing',
    'counterAxisSpacing',
    'gridColumnGap',
    'gridRowGap',
    'opacity',
    'fontSize',
    'lineHeight',
    'letterSpacing'
  ]
  if (bound.some((field) => projected.includes(field))) return false
  return true
}
