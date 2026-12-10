/**
 * Writes the recording inputs of `pen-ops-rs` (`rust/parity/pen/ops.ts`) as JSON lines on stdout.
 *
 *     bun rust/parity/pen/build-ops-inputs.ts > rust/pen-ops-rs/inputs.jsonl
 *
 * Every op has >= 5 hand-written scripts (8-12+ for large ops) covering every branch, thrown
 * error, and real nodes from `rust/parity/fixtures/*.pen` loaded via `readPen`.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const here = import.meta.dirname
const fixturesDir = join(here, '..', 'fixtures')
const loadFixture = (name: string): string => readFileSync(join(fixturesDir, name), 'utf8')

const FIX_IMPORTS = loadFixture('pen-imports.pen')
const FIX_LAYOUT = loadFixture('pen-layout-defaults.pen')
const FIX_VARS = loadFixture('pen-variables.pen')
const FIX_BUTTON = loadFixture('pencil_button.pen')
const FIX_SIMPLE = loadFixture('pencil_simple.pen')

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runPenOpsScript', args: [JSON.stringify(ops)] }))

const quiet = [
  { op: 'unsubscribe', name: 'main' },
  { op: 'unsubscribe', name: 'recorder' }
]

// 1x1 transparent PNG (base64)
const PNG_1X1 =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII='
// 2x1 PNG (base64)
const PNG_2X1 =
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAQAAABeK7cBAAAAC0lEQVR42mNkAAIAAAoAAv/lxKUAAAAASUVORK5CYII='
// Arbitrary non-image bytes ("hello")
const RAW_BYTES = 'aGVsbG8='

const VAR_DOC = {
  version: '2.21',
  themes: { Mode: ['Light', 'Dark'], Density: ['Normal', 'Compact'] },
  variables: {
    brand: {
      type: 'color',
      value: [
        { value: '#ff0000' },
        { value: '#00ff00', theme: { Mode: 'Dark' } }
      ]
    },
    gap: {
      type: 'number',
      value: [
        { value: 8 },
        { value: 16, theme: { Mode: 'Dark' } }
      ]
    },
    shown: {
      type: 'boolean',
      value: [
        { value: true },
        { value: false, theme: { Mode: 'Dark' } }
      ]
    },
    label: {
      type: 'string',
      value: [
        { value: 'Day' },
        { value: 'Night', theme: { Mode: 'Dark' } }
      ]
    },
    pad: {
      type: 'number',
      value: [
        { value: 12 },
        { value: 6, theme: { Density: 'Compact' } }
      ]
    },
    iconName: {
      type: 'string',
      value: [
        { value: 'star' },
        { value: 'heart', theme: { Mode: 'Dark' } }
      ]
    },
    iconLib: {
      type: 'string',
      value: [
        { value: 'lucide' },
        { value: 'Material Symbols Outlined', theme: { Mode: 'Dark' } }
      ]
    },
    iconWeight: {
      type: 'number',
      value: [
        { value: 300 },
        { value: 600, theme: { Mode: 'Dark' } }
      ]
    },
    badWeight: { type: 'string', value: 'not-a-num' },
    weightStr: { type: 'string', value: '700' },
    weightName: { type: 'string', value: 'semibold' },
    italicVar: { type: 'string', value: 'italic' },
    falseStr: { type: 'string', value: 'false' },
    hrefVar: { type: 'string', value: '  https://pairdraw.com/docs  ' },
    aliasLabel: { type: 'string', value: '$label' },
    aliasBrand: { type: 'color', value: '$brand' },
    aliasGap: { type: 'number', value: '$gap' },
    cycA: { type: 'string', value: '$cycB' },
    cycB: { type: 'string', value: '$cycA' },
    partialStr: {
      type: 'string',
      value: [{ value: 'OnlyDark', theme: { Mode: 'Dark' } }]
    },
    partialNum: {
      type: 'number',
      value: [{ value: 99, theme: { Mode: 'Dark' } }]
    },
    partialBool: {
      type: 'boolean',
      value: [{ value: true, theme: { Mode: 'Dark' } }]
    },
    partialColor: {
      type: 'color',
      value: [{ value: '#123456', theme: { Mode: 'Dark' } }]
    }
  },
  children: []
}

const LIB_RAW = {
  version: '2.21',
  themes: { Mode: ['Light', 'Dark'] },
  variables: {
    primary: { type: 'color', value: '#112233' },
    aliasPrimary: { type: 'color', value: '$primary' },
    numVar: { type: 'number', value: 12 },
    boolVar: { type: 'boolean', value: true }
  },
  children: [
    {
      id: 'wrap',
      type: 'frame',
      theme: { Mode: 'Dark' },
      children: [
        {
          id: 'btn',
          type: 'frame',
          reusable: true,
          name: 'Btn',
          fill: [
            { type: 'color', color: '$primary' },
            { type: 'image', url: 'img/bg.png' },
            { type: 'image', url: 'pen-import:sub/nested.png' },
            { type: 'image', url: 'data:image/png;base64,AA==' },
            { type: 'image', url: 'https://example.com/a.png' }
          ],
          children: [
            { id: 'txt', type: 'text', content: '$12.00' },
            { id: 'nested', type: 'frame', reusable: true, name: 'Nested' }
          ]
        }
      ]
    },
    {
      id: 'card',
      type: 'frame',
      reusable: true,
      name: 'Card',
      children: [{ id: 'slot', type: 'frame', slot: ['btn'] }],
      descendants: { 'a/b': { ref: 'btn', fill: '$primary' } }
    },
    { id: 'unused', type: 'frame', reusable: true, name: 'Unused' }
  ]
}

const IMPORTED_UI = {
  path: './ui.pen',
  doc: {
    version: '2.21',
    themes: { Mode: ['Light', 'Dark'] },
    variables: { 'ui:primary': { type: 'color', value: '#112233' }, own: { type: 'number', value: 99 } },
    children: [
      {
        id: 'ui:wrap',
        type: 'frame',
        theme: { Mode: 'Dark' },
        children: [
          {
            id: 'ui:btn',
            type: 'frame',
            reusable: true,
            name: 'Btn',
            fill: '$ui:primary',
            children: [{ id: 'ui:nested', type: 'frame', reusable: true, name: 'Nested' }]
          }
        ]
      },
      {
        id: 'ui:card',
        type: 'frame',
        reusable: true,
        name: 'Card',
        children: [{ id: 'ui:r', type: 'ref', ref: 'ui:btn' }]
      },
      { id: 'ui:unused', type: 'frame', reusable: true, name: 'Unused' }
    ]
  }
}

const IMPORTED_ICONS = {
  path: './icons.pen',
  doc: {
    version: '2.21',
    themes: { Mode: ['Light', 'HighContrast'] },
    variables: { 'ic:stroke': { type: 'color', value: '#445566' } },
    children: [{ id: 'ic:check', type: 'frame', reusable: true, name: 'Check' }]
  }
}

const HOST_DOC = {
  version: '2.21',
  imports: { ui: './ui.pen' },
  themes: { Density: ['Compact'] },
  variables: { own: { type: 'number', value: 10 } },
  children: [{ id: 'use1', type: 'ref', ref: 'ui:card' }]
}

// ============================================================================
// 1. document-libraries: readPenImports, readSourceLibraryPublication, writeLibraryLinks
// ============================================================================

// 1.1 empty graph
script([...quiet, { op: 'readPenImports' }, { op: 'readSourceLibraryPublication' }])
// 1.2 write imports only & read back
script([
  ...quiet,
  { op: 'writeLibraryLinks', doc: { imports: { ui: './ui.pen', icons: './icons.pen' } } },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' }
])
// 1.3 write publication only & overwrite
script([
  ...quiet,
  {
    op: 'writeLibraryLinks',
    doc: {
      sourceLibraryPublication: {
        libraryId: 'lib-1',
        name: 'UI Kit',
        version: '1.0.0',
        publishedAt: '2026-01-01T00:00:00Z'
      }
    }
  },
  { op: 'readSourceLibraryPublication' },
  {
    op: 'writeLibraryLinks',
    doc: {
      sourceLibraryPublication: {
        libraryId: 'lib-1',
        name: 'UI Kit',
        version: '2.0.0',
        publishedAt: '2026-06-01T00:00:00Z'
      }
    }
  },
  { op: 'readSourceLibraryPublication' }
])
// 1.4 write enabledLibraries only (pluginData unchanged) & empty doc no-op
script([
  ...quiet,
  {
    op: 'writeLibraryLinks',
    doc: {
      enabledLibraries: [
        { libraryId: 'lib-a', enabled: true },
        { libraryId: 'lib-b', enabled: false }
      ]
    }
  },
  { op: 'writeLibraryLinks', doc: { imports: {} } },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' }
])
// 1.5 real fixture pen-imports.pen via readPen + writeLibraryLinks + read back
script([
  ...quiet,
  { op: 'readPen', text: FIX_IMPORTS },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' },
  {
    op: 'writeLibraryLinks',
    doc: {
      imports: { ui: './library/ui.lib.pen', extra: './extra.pen' },
      sourceLibraryPublication: {
        libraryId: 'pub-real',
        name: 'Real Kit',
        version: '1.2.3',
        publishedAt: '2026-02-02T00:00:00Z'
      },
      enabledLibraries: [{ libraryId: 'lib-x', enabled: true }]
    }
  },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' }
])
// 1.6 real fixture pencil_button.pen (no imports) + error case
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' },
  { op: 'writeLibraryLinks', doc: 'bad' }
])

// ============================================================================
// 2. writtenNodeIds
// ============================================================================

// 2.1 empty graph
script([...quiet, { op: 'writtenNodeIds' }])
// 2.2 nested frames, rectangles, groups
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } },
  { op: 'createNode', type: 'GROUP', parent: 'f1', overrides: { id: 'g1' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'g1', overrides: { id: 'r1' } },
  { op: 'writtenNodeIds' }
])
// 2.3 internalOnly, STICKY with body child, INSTANCE with children
script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'hid', internalOnly: true } },
  { op: 'createNode', type: 'STICKY', parent: '0:1', overrides: { id: 's1' } },
  { op: 'createNode', type: 'TEXT', parent: 's1', overrides: { id: 's1body' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'c1' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'c1', overrides: { id: 'c1child' } },
  { op: 'createInstance', componentId: 'c1', parent: '0:1', overrides: { id: 'i1' } },
  { op: 'writtenNodeIds' }
])
// 2.4 real fixture pencil_button.pen
script([...quiet, { op: 'readPen', text: FIX_BUTTON }, { op: 'writtenNodeIds' }])
// 2.5 real fixture pen-imports.pen
script([...quiet, { op: 'readPen', text: FIX_IMPORTS }, { op: 'writtenNodeIds' }])
// 2.6 real fixture pencil_simple.pen
script([...quiet, { op: 'readPen', text: FIX_SIMPLE }, { op: 'writtenNodeIds' }])

// ============================================================================
// 3. penDocumentFromGraph (BIG OP — 12 scripts)
// ============================================================================

// 3.1 empty graph
script([...quiet, { op: 'penDocumentFromGraph' }])
// 3.2 real fixture pencil_button.pen round-trip
script([...quiet, { op: 'readPen', text: FIX_BUTTON }, { op: 'penDocumentFromGraph' }])
// 3.3 real fixture pen-variables.pen round-trip
script([...quiet, { op: 'readPen', text: FIX_VARS }, { op: 'penDocumentFromGraph' }])
// 3.4 real fixture pen-layout-defaults.pen round-trip
script([...quiet, { op: 'readPen', text: FIX_LAYOUT }, { op: 'penDocumentFromGraph' }])
// 3.5 real fixture pen-imports.pen round-trip
script([...quiet, { op: 'readPen', text: FIX_IMPORTS }, { op: 'penDocumentFromGraph' }])
// 3.6 real fixture pencil_simple.pen round-trip
script([...quiet, { op: 'readPen', text: FIX_SIMPLE }, { op: 'penDocumentFromGraph' }])
// 3.7 multi-page merge + enabledLibraries (1 enabled, 2 enabled, disabled-only) + publication + designMemory + statuses
script([
  ...quiet,
  { op: 'addPage', name: 'Page 2' },
  {
    op: 'writeLibraryLinks',
    doc: {
      imports: { ui: './ui.pen' },
      sourceLibraryPublication: {
        libraryId: 'pub-1',
        name: 'Kit',
        version: '1.0.0',
        publishedAt: '2026-01-01T00:00:00Z'
      },
      enabledLibraries: [{ libraryId: 'l1', enabled: true }]
    }
  },
  { op: 'penDocumentFromGraph' },
  {
    op: 'writeLibraryLinks',
    doc: {
      enabledLibraries: [
        { libraryId: 'l1', enabled: true },
        { libraryId: 'l2', enabled: true }
      ]
    }
  },
  { op: 'penDocumentFromGraph' },
  {
    op: 'writeLibraryLinks',
    doc: { enabledLibraries: [{ libraryId: 'l1', enabled: false }] }
  },
  { op: 'penDocumentFromGraph' }
])
// 3.8 all node types + shapeFields + vectorNetwork (NONZERO, EVENODD, empty) + sticky + internalOnly
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT_SET', parent: '0:1', overrides: { id: 'cs1', name: 'Set' } },
  { op: 'createNode', type: 'SECTION', parent: '0:1', overrides: { id: 'sec1', name: 'Sec' } },
  { op: 'createNode', type: 'ROUNDED_RECTANGLE', parent: '0:1', overrides: { id: 'rr1', cornerRadius: 8 } },
  {
    op: 'createNode',
    type: 'ELLIPSE',
    parent: '0:1',
    overrides: { id: 'el1', arcData: { startingAngle: 0, endingAngle: 3.141592653589793, innerRadius: 0.4 } }
  },
  { op: 'createNode', type: 'POLYGON', parent: '0:1', overrides: { id: 'pg3', pointCount: 3 } },
  { op: 'createNode', type: 'POLYGON', parent: '0:1', overrides: { id: 'pg6', pointCount: 6 } },
  { op: 'createNode', type: 'STAR', parent: '0:1', overrides: { id: 'st5', pointCount: 5 } },
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'gr1' } },
  { op: 'createNode', type: 'BOOLEAN_OPERATION', parent: '0:1', overrides: { id: 'bo1' } },
  { op: 'createNode', type: 'LINE', parent: '0:1', overrides: { id: 'ln1', width: 50, height: 0 } },
  {
    op: 'createNode',
    type: 'VECTOR',
    parent: '0:1',
    overrides: {
      id: 'v1',
      width: 20,
      height: 20,
      vectorNetwork: {
        vertices: [{ x: 0, y: 0 }, { x: 20, y: 0 }, { x: 20, y: 20 }],
        segments: [
          { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
          { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
        ],
        regions: [{ windingRule: 'EVENODD', loops: [[0, 1, 2]] }]
      }
    }
  },
  { op: 'createNode', type: 'VECTOR', parent: '0:1', overrides: { id: 'vEmpty' } },
  { op: 'createAnnotation', pen: { id: 'note1', type: 'note', content: 'Sticky text' }, parentId: '0:1' },
  { op: 'applyAnnotation', nodeId: 'note1', pen: { id: 'note1', type: 'note', content: 'Sticky text' } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'hid', internalOnly: true } },
  { op: 'penDocumentFromGraph' }
])
// 3.9 all paints (solid, alpha<1, invisible, blendMode, 4 gradients, images FIT/FILL/CROP/TILE/missing/filters), strokes, effects
script([
  ...quiet,
  { op: 'createImageStore', files: { 'a.png': PNG_1X1 }, urls: ['a.png'] },
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:1',
    overrides: {
      id: 'paintsNode',
      width: 100,
      height: 100,
      fills: [
        { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 0.5 }, opacity: 0.8, visible: false, blendMode: 'MULTIPLY' },
        {
          type: 'GRADIENT_LINEAR',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          gradientStops: [
            { color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 },
            { color: { r: 0, g: 0, b: 1, a: 1 }, position: 1 }
          ],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        },
        {
          type: 'GRADIENT_RADIAL',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          gradientStops: [{ color: { r: 1, g: 1, b: 1, a: 1 }, position: 0 }]
        },
        {
          type: 'GRADIENT_ANGULAR',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          gradientStops: [{ color: { r: 0, g: 1, b: 0, a: 1 }, position: 0.5 }],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        },
        {
          type: 'GRADIENT_DIAMOND',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          gradientStops: [{ color: { r: 0, g: 0, b: 0, a: 1 }, position: 1 }]
        },
        {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: 'missing-hash',
          imageScaleMode: 'FILL'
        }
      ],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          weight: 2,
          align: 'INSIDE',
          cap: 'ROUND',
          join: 'BEVEL',
          dashPattern: []
        }
      ],
      independentStrokeWeights: true,
      borderTopWeight: 1,
      borderRightWeight: 2,
      borderBottomWeight: 3,
      borderLeftWeight: 4,
      effects: [
        { type: 'DROP_SHADOW', visible: true, color: { r: 0, g: 0, b: 0, a: 0.5 }, offset: { x: 1, y: 2 }, radius: 4, spread: 1 },
        { type: 'INNER_SHADOW', visible: false, color: { r: 1, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 2, spread: 0 },
        { type: 'LAYER_BLUR', visible: true, color: { r: 0, g: 0, b: 0, a: 0 }, offset: { x: 0, y: 0 }, radius: 6, spread: 0 },
        { type: 'BACKGROUND_BLUR', visible: true, color: { r: 0, g: 0, b: 0, a: 0 }, offset: { x: 0, y: 0 }, radius: 8, spread: 0 },
        { type: 'NOISE', visible: true, noiseType: 'MONOTONE', noiseSize: 1, density: 0.5, color: { r: 0, g: 0, b: 0, a: 1 } }
      ]
    }
  },
  { op: 'penDocumentFromGraph' }
])
// 3.10 text fields, layout fields, corners, rotation/flip, drops (constraints, scroll, fontFeatures, layoutGrids, tile/fit/crop/filters)
script([
  ...quiet,
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:1',
    overrides: {
      id: 'fLayout',
      x: 10,
      y: 20,
      width: 200,
      height: 100,
      rotation: 30,
      flipX: true,
      flipY: false,
      visible: false,
      opacity: 0.5,
      clipsContent: true,
      layoutMode: 'VERTICAL',
      primaryAxisAlign: 'SPACE_BETWEEN',
      counterAxisAlign: 'STRETCH',
      itemSpacing: 12,
      paddingTop: 4,
      paddingRight: 8,
      paddingBottom: 4,
      paddingLeft: 8,
      strokesIncludedInLayout: true,
      independentCorners: true,
      topLeftRadius: 2,
      topRightRadius: 4,
      bottomRightRadius: 6,
      bottomLeftRadius: 8,
      horizontalConstraint: 'STRETCH',
      verticalConstraint: 'CENTER',
      overflowDirection: 'VERTICAL',
      layoutGrids: [{ pattern: 'GRID', sectionSize: 8, visible: true, color: { r: 1, g: 0, b: 0, a: 0.1 } }]
    }
  },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: 'fLayout',
    overrides: {
      id: 'tFull',
      text: 'Hello Link',
      fontFamily: 'Roboto',
      fontSize: 18,
      fontWeight: 700,
      italic: true,
      textAlignHorizontal: 'JUSTIFIED',
      textAlignVertical: 'BOTTOM',
      lineHeight: { unit: 'PIXELS', value: 27 },
      letterSpacing: { unit: 'PERCENT', value: 5 },
      textAutoResize: 'TRUNCATE',
      fontFeatures: [{ tag: 'liga', value: 1 }],
      styleRuns: [{ start: 0, length: 10, style: { hyperlink: { type: 'URL', value: 'https://pairdraw.com' } } }]
    }
  },
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:1',
    overrides: {
      id: 'c2',
      horizontalConstraint: 'MAX',
      layoutGrids: [{ pattern: 'COLUMNS', count: 12, sectionSize: 16, visible: true, color: { r: 0, g: 0, b: 1, a: 0.1 } }]
    }
  },
  { op: 'penDocumentFromGraph' }
])
// 3.11 variables (single-mode, multi-mode, aliases, codeSyntax, modeConditions) + tokenSources
script([
  ...quiet,
  {
    op: 'buildVarContext',
    doc: {
      version: '2.21',
      themes: { Mode: ['Light', 'Dark'] },
      modeConditions: { Mode: { Dark: '@media (prefers-color-scheme: dark)' } },
      variables: {
        c1: { type: 'color', value: [{ value: '#ff0000' }, { value: '#0000ff', theme: { Mode: 'Dark' } }], codeSyntax: { WEB: 'var(--c1)' } },
        cAlias: { type: 'color', value: '$c1' },
        n1: { type: 'number', value: 16 },
        b1: { type: 'boolean', value: true },
        s1: { type: 'string', value: 'hi' }
      },
      children: []
    }
  },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } },
  { op: 'bindIfVar', nodeId: 'f1', field: 'width', value: '$n1' },
  { op: 'penDocumentFromGraph' }
])
// 3.12 instances & overrides in penDocumentFromGraph (direct override, nested same-file override, icon swap, unrepresentable swap, imported ref, missing component)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      innerComp: {
        id: 'innerComp',
        type: 'frame',
        reusable: true,
        children: [{ id: 'innerTxt', type: 'text', content: 'Inner' }]
      },
      outerComp: {
        id: 'outerComp',
        type: 'frame',
        reusable: true,
        children: [
          { id: 'outerTxt', type: 'text', content: 'Outer' },
          { id: 'nestedRef', type: 'ref', ref: 'innerComp' }
        ]
      }
    },
    pen: {
      id: 'innerComp',
      type: 'frame',
      reusable: true,
      children: [{ id: 'innerTxt', type: 'text', content: 'Inner' }]
    }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'outerComp',
      type: 'frame',
      reusable: true,
      children: [
        { id: 'outerTxt', type: 'text', content: 'Outer' },
        { id: 'nestedRef', type: 'ref', ref: 'innerComp' }
      ]
    }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'outerInst',
      type: 'ref',
      ref: 'outerComp',
      descendants: {
        outerTxt: { content: 'Changed Outer' },
        'nestedRef/innerTxt': { content: 'Changed Inner' }
      }
    }
  },
  { op: 'populateInstances' },
  // Instance pointing to a non-existent component -> written as frame
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'orphanInst', componentId: 'noSuchComp' } },
  { op: 'penDocumentFromGraph' }
])
// 3.13 penDocumentFromGraph: real stored image FIT/CROP/TILE/filters + designMemory + statuses + tokenSources
script([
  ...quiet,
  {
    op: 'readPen',
    text: JSON.stringify({
      version: '2.21',
      variables: { brand: { type: 'color', value: '#ff0000' } },
      designMemory: { summary: 'Test memory', colors: ['#ff0000'] },
      statuses: {
        statuses: [
          { id: 'draft', label: 'Draft', color: '#999999' },
          { id: 'ready', label: 'Ready', color: '#00aa00' }
        ],
        defaultStatus: 'draft'
      },
      tokenSources: [{ id: 'ts1', name: 'Tokens', format: 'w3c', path: './tokens.json', names: {}, modes: {} }],
      children: [{ id: 'imgBox', type: 'rectangle', width: 50, height: 50 }]
    })
  },
  { op: 'createImageStore', files: { 'a.png': PNG_1X1 }, urls: ['a.png'] },
  {
    op: 'updateNode',
    id: 'imgBox',
    changes: {
      fills: [
        { type: 'IMAGE', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, imageHash: 'c1986af3c26609b8b7d8933f99c51c1a89e9ea6b', imageScaleMode: 'FIT' },
        {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: 'c1986af3c26609b8b7d8933f99c51c1a89e9ea6b',
          imageScaleMode: 'CROP',
          imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.25 }
        },
        {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: 'c1986af3c26609b8b7d8933f99c51c1a89e9ea6b',
          imageScaleMode: 'TILE',
          filters: { exposure: 0.2, contrast: 0, saturation: 0, temperature: 0, tint: 0, highlights: 0, shadows: 0 }
        }
      ]
    }
  },
  { op: 'penDocumentFromGraph' }
])
// 3.14 penDocumentFromGraph: icon swap override (iconOverride) + unrepresentable swap (flattened-swaps) + imported ref (importedIds)
script([
  ...quiet,
  {
    op: 'readPen',
    text: JSON.stringify({
      version: '2.21',
      imports: { btn: './pencil_button.pen' },
      children: [{ id: 'useBtn', type: 'ref', ref: 'btn:T3Um0' }]
    }),
    imports: { btn: { path: './pencil_button.pen', text: FIX_BUTTON } }
  },
  // Icon component swap inside a local component -> iconOverride
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { id: 'icA', width: 24, height: 24 } },
  { op: 'writeIconOrigin', nodeId: 'icA', origin: { library: 'lucide', icon: 'star', weight: 400 } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { id: 'icB', width: 24, height: 24 } },
  { op: 'writeIconOrigin', nodeId: 'icB', origin: { library: 'lucide', icon: 'heart', weight: 400 } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { id: 'plainB', width: 24, height: 24 } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { id: 'hostC' } },
  { op: 'createInstance', componentId: 'icA', parent: 'hostC', overrides: { id: 'slotIc' } },
  { op: 'createInstance', componentId: 'hostC', parent: '0:2', overrides: { id: 'instIconSwap' } },
  { op: 'createInstance', componentId: 'hostC', parent: '0:2', overrides: { id: 'instFlatSwap' } },
  { op: 'penDocumentFromGraph' }
])

// ============================================================================
// 4. stringifyPenDocument
// ============================================================================

script([...quiet, { op: 'stringifyPenDocument', doc: { version: '2.21', children: [] } }])
script([
  ...quiet,
  {
    op: 'stringifyPenDocument',
    doc: { z: 1, a: { c: [3, { b: 2, a: 1 }], a: true }, m: null, version: '2.21', children: [] }
  }
])
script([
  ...quiet,
  {
    op: 'stringifyPenDocument',
    doc: { version: '2.21', name: 'Üñîçødé 日本語', children: [{ id: 'r1', type: 'rectangle', x: { $num: '-0' }, y: 1.5 }] }
  }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'penDocumentFromGraph' },
  { op: 'stringifyPenDocument', doc: JSON.parse(FIX_BUTTON) }
])
script([...quiet, { op: 'stringifyPenDocument', doc: 'bad' }])

// ============================================================================
// 5. penAssets
// ============================================================================

// 5.1 empty doc
script([...quiet, { op: 'penAssets', doc: { version: '2.21', children: [] } }])
// 5.2 all icon libraries, variable icon/library/weight, unknown library, bare icon in descendants, non-icon with icon prop
script([
  ...quiet,
  {
    op: 'penAssets',
    doc: {
      ...VAR_DOC,
      children: [
        { id: 'i1', type: 'icon', library: '$iconLib', icon: '$iconName', weight: '$iconWeight' },
        { id: 'i2', type: 'icon', library: 'feather', icon: 'check' },
        { id: 'i3', type: 'icon', library: 'phosphor', icon: 'bell' },
        { id: 'i4', type: 'icon', library: 'Material Symbols Rounded', icon: 'home', weight: '$badWeight' },
        { id: 'i5', type: 'icon', library: 'Material Symbols Sharp', icon: 'search' },
        { id: 'i6', type: 'icon', library: 'unknown-lib', icon: 'x' },
        { id: 'i7', type: 'rectangle', library: 'lucide', icon: 'ignored-non-icon' },
        { id: 'ref1', type: 'ref', ref: 'c', descendants: { bare: { icon: 'plus', weight: 500 } } }
      ]
    }
  }
])
// 5.3 images (relative, data:, pen-import:, https:, /abs, ../escape, stroke vs legacy stroke, single vs array)
script([
  ...quiet,
  {
    op: 'penAssets',
    doc: {
      version: '2.21',
      children: [
        {
          id: 'img1',
          type: 'frame',
          fill: [
            { type: 'image', url: 'photos/hero.png' },
            { type: 'image', url: 'data:image/png;base64,AA==' },
            { type: 'image', url: 'pen-import:ui/logo.png' },
            { type: 'image', url: 'https://example.com/x.png' },
            { type: 'image', url: '/abs/path.png' },
            { type: 'image', url: '../escape/a.png' }
          ],
          stroke: { type: 'image', url: 'stroke/tex.png' }
        },
        {
          id: 'legacy',
          type: 'rectangle',
          stroke: { thickness: 2, fill: { type: 'image', url: 'ignored-legacy.png' } }
        }
      ]
    }
  }
])
// 5.4 shaders (fill, stroke, single effect, array effect, external ignored)
script([
  ...quiet,
  {
    op: 'penAssets',
    doc: {
      version: '2.21',
      children: [
        {
          id: 'sh1',
          type: 'frame',
          fill: { type: 'shader', url: 'fx/fill.sksl' },
          stroke: { type: 'shader', url: 'fx/stroke.sksl' },
          effect: { type: 'shader', url: 'fx/single.sksl' },
          children: [
            {
              id: 'sh2',
              type: 'rectangle',
              effect: [
                { type: 'shader', url: 'fx/arr.sksl' },
                { type: 'shader', url: 'https://example.com/ext.sksl' }
              ]
            }
          ]
        }
      ]
    }
  }
])
// 5.5 real fixture pen-imports.pen + error case
script([
  ...quiet,
  { op: 'penAssets', doc: JSON.parse(FIX_IMPORTS) },
  { op: 'penAssets', doc: 'bad' }
])

// ============================================================================
// 6. imports: withImports, importedDocument
// ============================================================================

// 6.1 withImports empty
script([...quiet, { op: 'withImports', doc: { version: '2.21', children: [] }, imports: {} }])
// 6.2 withImports single import (host var wins, themes merged, imports cleared)
script([...quiet, { op: 'withImports', doc: HOST_DOC, imports: { ui: IMPORTED_UI } }])
// 6.3 withImports multiple imports with overlapping theme axes
script([
  ...quiet,
  { op: 'withImports', doc: HOST_DOC, imports: { ui: IMPORTED_UI, ic: IMPORTED_ICONS } }
])
// 6.4 withImports no themes anywhere -> themes undefined
script([
  ...quiet,
  {
    op: 'withImports',
    doc: { version: '2.21', children: [{ id: 'a', type: 'rectangle' }] },
    imports: {
      m: { path: './m.pen', doc: { version: '2.21', children: [{ id: 'm:b', type: 'rectangle' }] } }
    }
  }
])
// 6.5 withImports errors
script([
  ...quiet,
  { op: 'withImports', doc: { version: '2.21', children: [] }, imports: 'bad' },
  { op: 'withImports', doc: { version: '2.21', children: [] }, imports: { ui: { path: 1 } } },
  { op: 'withImports', doc: 'bad', imports: {} }
])

// 6.6 importedDocument full doc with vars, slots, descendants, images
script([...quiet, { op: 'importedDocument', alias: 'ui', path: './ui.pen', doc: LIB_RAW }])
// 6.7 importedDocument with transitive imports
script([
  ...quiet,
  { op: 'importedDocument', alias: 'outer', path: './outer.pen', doc: HOST_DOC, imports: { ui: IMPORTED_UI } }
])
// 6.8 importedDocument minimal empty doc
script([
  ...quiet,
  { op: 'importedDocument', alias: 'empty', path: './empty.pen', doc: { version: '2.21', children: [] } }
])
// 6.9 importedDocument on real fixture pencil_button.pen
script([
  ...quiet,
  { op: 'importedDocument', alias: 'btn', path: './pencil_button.pen', doc: JSON.parse(FIX_BUTTON) }
])
// 6.10 importedDocument errors
script([
  ...quiet,
  { op: 'importedDocument', path: './a.pen', doc: { version: '2.21', children: [] } },
  { op: 'importedDocument', alias: 'a', doc: { version: '2.21', children: [] } },
  { op: 'importedDocument', alias: 'a', path: './a.pen', doc: 'bad' }
])

// ============================================================================
// 7. library: withUsedImports, createLibraryRoots, markLibraryRoots, importedComponentIds
// ============================================================================

// 7.1 withUsedImports empty imports
script([...quiet, { op: 'withUsedImports', doc: { version: '2.21', children: [] }, imports: {} }])
// 7.2 withUsedImports transitive ref (card -> btn, unused excluded)
script([...quiet, { op: 'withUsedImports', doc: HOST_DOC, imports: { ui: IMPORTED_UI } }])
// 7.3 withUsedImports via slot & descendants + nested reusable inside reusable
script([
  ...quiet,
  {
    op: 'withUsedImports',
    doc: {
      version: '2.21',
      children: [
        { id: 's', type: 'frame', slot: ['ui:nested'] },
        { id: 'r', type: 'ref', ref: 'local', descendants: { x: { ref: 'ic:check' } } }
      ]
    },
    imports: { ui: IMPORTED_UI, ic: IMPORTED_ICONS }
  }
])
// 7.4 withUsedImports when host references nothing from imports
script([
  ...quiet,
  {
    op: 'withUsedImports',
    doc: { version: '2.21', children: [{ id: 'plain', type: 'rectangle' }] },
    imports: { ui: IMPORTED_UI }
  }
])
// 7.5 withUsedImports error
script([...quiet, { op: 'withUsedImports', doc: HOST_DOC, imports: 'bad' }])

// 7.6 createLibraryRoots empty (no used roots)
script([
  ...quiet,
  { op: 'createLibraryRoots', doc: { version: '2.21', children: [] }, imports: { ui: IMPORTED_UI } }
])
// 7.7 createLibraryRoots with createSceneNode & ancestor theme
script([
  ...quiet,
  {
    op: 'buildVarContext',
    doc: { ...VAR_DOC, variables: { ...VAR_DOC.variables, 'ui:primary': { type: 'color', value: '#112233' } } }
  },
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'createSceneNode' }
])
// 7.8 createLibraryRoots with stub callback
script([
  ...quiet,
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'stub' }
])
// 7.9 createLibraryRoots multiple imports
script([
  ...quiet,
  {
    op: 'createLibraryRoots',
    doc: {
      version: '2.21',
      children: [
        { id: 'u1', type: 'ref', ref: 'ui:btn' },
        { id: 'u2', type: 'ref', ref: 'ic:check' }
      ]
    },
    imports: { ui: IMPORTED_UI, ic: IMPORTED_ICONS },
    createCallback: 'stub'
  }
])
// 7.10 createLibraryRoots errors
script([
  ...quiet,
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'badCb' },
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: 'bad' }
])

// 7.11 markLibraryRoots marks root & nested COMPONENT/COMPONENT_SET, skips non-components
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'ui:card' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'ui:card', overrides: { id: 'ui:rect' } },
  { op: 'createNode', type: 'COMPONENT', parent: 'ui:card', overrides: { id: 'ui:nested' } },
  { op: 'createNode', type: 'COMPONENT_SET', parent: 'ui:card', overrides: { id: 'ui:set' } },
  { op: 'markLibraryRoots', roots: [{ id: 'ui:card', alias: 'ui', path: './ui.pen' }] }
])
// 7.12 markLibraryRoots sanitizes special chars & leading non-alnum
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: '-bad!id' } },
  { op: 'markLibraryRoots', roots: [{ id: '-bad!id', alias: '!weird alias', path: './w.pen' }] }
])
// 7.13 markLibraryRoots missing root skipped
script([
  ...quiet,
  { op: 'markLibraryRoots', roots: [{ id: 'doesNotExist', alias: 'ui', path: './ui.pen' }] }
])
// 7.14 markLibraryRoots on real pencil_button.pen component T3Um0
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'markLibraryRoots', roots: [{ id: 'T3Um0', alias: 'kit', path: './pencil_button.pen' }] },
  { op: 'importedComponentIds', imports: { kit: './pencil_button.pen' } }
])
// 7.15 markLibraryRoots error
script([...quiet, { op: 'markLibraryRoots', roots: 'bad' }])

// 7.16 importedComponentIds empty imports
script([...quiet, { op: 'importedComponentIds', imports: {} }])
// 7.17 importedComponentIds matching & mismatched revisionId
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'ui:a' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'ui:b' } },
  {
    op: 'markLibraryRoots',
    roots: [
      { id: 'ui:a', alias: 'ui', path: './ui.pen' },
      { id: 'ui:b', alias: 'other', path: './old.pen' }
    ]
  },
  { op: 'importedComponentIds', imports: { ui: './ui.pen', other: './new.pen' } }
])
// 7.18 importedComponentIds after readPen with imports option (hidden library page)
script([
  ...quiet,
  {
    op: 'readPen',
    text: JSON.stringify({
      version: '2.21',
      imports: { btn: './pencil_button.pen' },
      children: [{ id: 'useBtn', type: 'ref', ref: 'btn:T3Um0' }]
    }),
    imports: { btn: { path: './pencil_button.pen', text: FIX_BUTTON } }
  },
  { op: 'importedComponentIds', imports: { btn: './pencil_button.pen' } }
])
// 7.19 importedComponentIds error
script([...quiet, { op: 'importedComponentIds', imports: 'bad' }])

// ============================================================================
// 8. variables: buildVarContext, bindIfVar, resolveNumber, resolveOptionalNumber,
//    resolveBoolean, resolveString, possibleValues, resolveColor
// ============================================================================

// 8.1 buildVarContext empty doc (no collection)
script([...quiet, { op: 'buildVarContext', doc: { version: '2.21', children: [] } }])
// 8.2 buildVarContext variables without themes -> default "Variables" collection
script([
  ...quiet,
  {
    op: 'buildVarContext',
    doc: {
      version: '2.21',
      variables: {
        a: { type: 'color', value: '#abcdef' },
        b: { type: 'number', value: '42' },
        c: { type: 'boolean', value: 'true' },
        d: { type: 'string', value: 123 }
      },
      children: []
    }
  }
])
// 8.3 buildVarContext coupled multi-axis themes + independent axis + modeConditions + codeSyntax
script([
  ...quiet,
  {
    op: 'buildVarContext',
    doc: {
      version: '2.21',
      themes: { A: ['1', '2'], B: ['x', 'y'], C: ['solo'], Empty: [] },
      modeConditions: { 'A / B': { '1 / x': '@media (min-width: 0px)' } },
      variables: {
        coupled: {
          type: 'string',
          value: [
            { value: 'base' },
            { value: 'a2bx', theme: { A: '2', B: 'x' } }
          ],
          codeSyntax: { WEB: '--coupled' }
        },
        indep: { type: 'number', value: [{ value: 10, theme: { C: 'solo' } }] },
        badAlias: { type: 'color', value: '$missing' },
        badNum: { type: 'number', value: 'NaN' },
        badColor: { type: 'color', value: 123 }
      },
      children: []
    }
  }
])
// 8.4 buildVarContext on real pen-variables.pen & pencil_button.pen
script([...quiet, { op: 'buildVarContext', doc: JSON.parse(FIX_VARS) }])
script([...quiet, { op: 'buildVarContext', doc: JSON.parse(FIX_BUTTON) }])

// 8.5 bindIfVar (5 scripts including real fixture node & error)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1' } },
  { op: 'bindIfVar', nodeId: 'r1', field: 'width', value: '$gap' },
  { op: 'bindIfVar', nodeId: 'r1', field: 'height', value: '$pad' }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1' } },
  { op: 'bindIfVar', nodeId: 'r1', field: 'width', value: '$missing' }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1' } },
  { op: 'bindIfVar', nodeId: 'r1', field: 'opacity', value: 0.5 },
  { op: 'bindIfVar', nodeId: 'r1', field: 'name', value: '$' }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_VARS },
  { op: 'buildVarContext', doc: JSON.parse(FIX_VARS) },
  { op: 'bindIfVar', nodeId: 'literal', field: 'fills/0/color', value: '$merk-blauw' }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'bindIfVar', nodeId: 'missing', field: 'width', value: '$gap' }
])

// 8.6 resolveNumber (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveNumber', value: '$gap', fallback: 4 }, { op: 'resolveNumber', value: '$aliasGap', fallback: 4 }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveNumber', value: '$label', fallback: 4 }, { op: 'resolveNumber', value: '$missing', fallback: 4 }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveNumber', value: 7.5 }, { op: 'resolveNumber', fallback: 9 }, { op: 'resolveNumber' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveNumber', value: '42.5', fallback: 4 }, { op: 'resolveNumber', value: '-3.25', fallback: 4 }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveNumber', value: 'nope', fallback: 4 }, { op: 'resolveNumber', value: 'Infinity', fallback: 5 }])

// 8.7 resolveOptionalNumber (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveOptionalNumber', value: '$gap' }, { op: 'resolveOptionalNumber', value: '$aliasGap' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveOptionalNumber', value: '$label' }, { op: 'resolveOptionalNumber', value: '$missing' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveOptionalNumber', value: 19 }, { op: 'resolveOptionalNumber' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveOptionalNumber', value: '12.5' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveOptionalNumber', value: 'nope' }, { op: 'resolveOptionalNumber', value: 'Infinity' }])

// 8.8 resolveBoolean (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveBoolean', value: '$shown', fallback: false }, { op: 'resolveBoolean', value: '$partialBool', fallback: true }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveBoolean', value: '$falseStr', fallback: true }, { op: 'resolveBoolean', value: '$label', fallback: false }, { op: 'resolveBoolean', value: '$missing', fallback: true }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveBoolean', value: true, fallback: false }, { op: 'resolveBoolean', value: false, fallback: true }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveBoolean', value: 'TRUE', fallback: false }, { op: 'resolveBoolean', value: 'false', fallback: true }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveBoolean', value: 'yes', fallback: false }, { op: 'resolveBoolean', fallback: false }, { op: 'resolveBoolean' }])

// 8.9 resolveString (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveString', value: '$label' }, { op: 'resolveString', value: '$aliasLabel' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveString', value: '$gap' }, { op: 'resolveString', value: '$missing' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveString', value: '$cycA' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveString', value: 'plain' }, { op: 'resolveString', value: '$' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveString' }])

// 8.10 possibleValues (5 scripts)
script([...quiet, { op: 'possibleValues', value: '$label', doc: VAR_DOC }, { op: 'possibleValues', value: '$aliasLabel', doc: VAR_DOC }])
script([...quiet, { op: 'possibleValues', value: '$partialStr', doc: VAR_DOC }, { op: 'possibleValues', value: '$partialNum', doc: VAR_DOC }, { op: 'possibleValues', value: '$partialBool', doc: VAR_DOC }, { op: 'possibleValues', value: '$partialColor', doc: VAR_DOC }])
script([...quiet, { op: 'possibleValues', value: '$cycA', doc: VAR_DOC }, { op: 'possibleValues', value: '$missing', doc: VAR_DOC }])
script([...quiet, { op: 'possibleValues', value: 'literal', doc: VAR_DOC }, { op: 'possibleValues', doc: VAR_DOC }])
script([...quiet, { op: 'possibleValues', value: '$--font-primary', doc: JSON.parse(FIX_BUTTON) }])

// 8.11 resolveColor (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveColor', value: '$brand' }, { op: 'resolveColor', value: '$aliasBrand' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveColor', value: '$gap' }, { op: 'resolveColor', value: '$missing' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveColor', value: '#123456' }, { op: 'resolveColor', value: '#12345680' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveColor', value: 'rgb(10, 20, 30)' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'resolveColor', value: 123 }])

// ============================================================================
// 9. layout & geometry: applyCornerRadius, applyPadding, parseSize, ellipseArc
// ============================================================================

// 9.1 applyCornerRadius (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyCornerRadius', nodeId: 'f1', radius: 12 }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyCornerRadius', nodeId: 'f1', radius: '$gap' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyCornerRadius', nodeId: 'f1', radius: [2, '$gap', 6, '$pad'] }])
script([...quiet, { op: 'readPen', text: FIX_LAYOUT }, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'applyCornerRadius', nodeId: 'fixed-child', radius: [4, 8, 12, 16] }])
script([...quiet, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyCornerRadius', nodeId: 'f1' }, { op: 'applyCornerRadius', nodeId: 'missing', radius: 4 }])

// 9.2 applyPadding (5 scripts)
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyPadding', nodeId: 'f1', padding: '$gap' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyPadding', nodeId: 'f1', padding: [4, '$gap'] }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyPadding', nodeId: 'f1', padding: [1, 2, '$gap', 4] }])
script([...quiet, { op: 'readPen', text: FIX_LAYOUT }, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'applyPadding', nodeId: 'section', padding: [10, 20] }])
script([...quiet, { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } }, { op: 'applyPadding', nodeId: 'f1' }, { op: 'applyPadding', nodeId: 'missing', padding: 8 }])

// 9.3 parseSize (5 scripts)
script([...quiet, { op: 'parseSize', fallback: 100 }, { op: 'parseSize', value: 50, fallback: 100 }])
script([...quiet, { op: 'parseSize', value: 'fill_container', fallback: 100 }, { op: 'parseSize', value: 'fit_content', fallback: 100 }, { op: 'parseSize', value: 'hug_content', fallback: 100 }])
script([...quiet, { op: 'parseSize', value: 'fill_container(80)', fallback: 100 }, { op: 'parseSize', value: 'fit_content( 40 )', fallback: 100 }, { op: 'parseSize', value: 'hug_content(30)', fallback: 100 }])
script([...quiet, { op: 'parseSize', value: 'fit_content()', fallback: 100 }, { op: 'parseSize', value: 'fit_content(abc)', fallback: 100 }, { op: 'parseSize', value: 'fill_container(Infinity)', fallback: 100 }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'parseSize', value: '$gap', fallback: 100, withCtx: true }, { op: 'parseSize', value: '$gap', fallback: 100, withCtx: false }, { op: 'parseSize', value: '25.5', fallback: 100 }, { op: 'parseSize', value: 'bad', fallback: 100 }])

// 9.4 ellipseArc (5 scripts)
script([...quiet, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse' } }])
script([...quiet, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', innerRadius: 0.5 } }])
script([...quiet, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', startAngle: 90, sweepAngle: 180, innerRadius: 0.25 } }])
script([...quiet, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', startAngle: -45, sweepAngle: 999, innerRadius: -1 } }, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', sweepAngle: -999, innerRadius: 2.5 } }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', startAngle: '$gap', sweepAngle: '$pad', innerRadius: 0.3 } }])

// ============================================================================
// 10. convertEffects (BIG OP — 8 scripts)
// ============================================================================

script([...quiet, { op: 'convertEffects' }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'convertEffects', effect: { type: 'blur', radius: '$gap', enabled: '$shown', blendMode: 'multiply' } }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'convertEffects', effect: { type: 'background_blur', radius: 12, enabled: false, blendMode: 'unknownBlend' } }])
script([...quiet, { op: 'buildVarContext', doc: VAR_DOC }, { op: 'convertEffects', effect: { type: 'shadow', blur: 8 } }])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertEffects',
    effect: {
      type: 'shadow',
      shadowType: 'inner',
      color: '$brand',
      offset: { x: '$gap', y: '$pad' },
      blur: '$gap',
      spread: 2,
      blendMode: 'screen'
    }
  }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertEffects',
    effect: [
      { type: 'shader', url: 'fx.sksl', blendMode: 'overlay', enabled: true },
      { type: 'shader', url: 'missing.sksl' },
      { type: 'shader' }
    ],
    shaders: { 'fx.sksl': 'half4 main(float2 p) { return half4(1); }' }
  }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertEffects',
    effect: [
      { type: 'blur', radius: 4 },
      { type: 'unknown' },
      { type: 'shadow', color: '#112233', offset: { x: 2, y: 3 }, blur: 5, spread: 1 }
    ]
  }
])
script([
  ...quiet,
  { op: 'convertEffects', effect: { type: 'blur', radius: 2 }, shaders: 'bad' },
  { op: 'convertEffects', effect: { type: 'blur', radius: 2 }, shaders: { a: 123 } }
])

// ============================================================================
// 11. createImageStore & imagePaint
// ============================================================================

// 11.1 createImageStore (5 scripts)
script([...quiet, { op: 'createImageStore', files: { 'a.png': PNG_1X1 }, urls: ['a.png', 'a.png'] }])
script([...quiet, { op: 'createImageStore', files: { 'raw.bin': RAW_BYTES }, urls: ['raw.bin'] }])
script([...quiet, { op: 'createImageStore', files: { 'a.png': PNG_1X1 }, urls: ['missing.png', 'missing.png'] }])
script([...quiet, { op: 'createImageStore', files: { 'a.png': PNG_1X1, 'b.png': PNG_2X1 }, urls: ['a.png', 'b.png'] }])
script([
  ...quiet,
  { op: 'createImageStore', files: 'bad', urls: [] },
  { op: 'createImageStore', files: { a: 123 }, urls: [] },
  { op: 'createImageStore', urls: 'bad' }
])

// 11.2 imagePaint (6 scripts)
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png' }, image: { hash: 'h1', size: { width: 10, height: 20 } }, box: { width: 100, height: 50 }, opacity: 0.8 }])
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png', mode: 'contain' }, image: { hash: 'h1', size: null }, box: { width: 100, height: 50 }, opacity: 1 }])
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png', mode: 'stretch' }, image: { hash: 'h1', size: { width: 10, height: 10 } }, box: { width: 100, height: 50 }, opacity: 1 }])
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png', mode: 'cover', transform: [0.5, 0, 0, 0.5, 0.25, 0.25] }, image: { hash: 'h1', size: { width: 100, height: 100 } }, box: { width: 200, height: 100 }, opacity: 0.5 }])
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png', mode: 'stretch', transform: [0.5, 0, 0, 0.5, 0.1, 0.2] }, image: { hash: 'h1', size: { width: 100, height: 100 } }, box: { width: 200, height: 100 }, opacity: 1 }])
script([...quiet, { op: 'imagePaint', paint: { type: 'image', url: 'a.png', mode: 'cover', transform: [0, 0, 0, 0, 0, 0] }, image: { hash: 'h1', size: { width: 100, height: 100 } }, box: { width: 200, height: 100 }, opacity: 1 }])

// ============================================================================
// 12. convertPaints (BIG OP — 10 scripts)
// ============================================================================

script([...quiet, { op: 'convertPaints', field: 'fills' }])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1' } },
  { op: 'convertPaints', field: 'fills', nodeId: 'b1', paints: '$brand' },
  { op: 'convertPaints', field: 'strokes', nodeId: 'b1', paints: [{ type: 'color', color: '$brand', enabled: false, blendMode: 'multiply' }, { type: 'color', color: 123 }] }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertPaints',
    field: 'fills',
    paints: [
      { type: 'gradient', gradientType: 'linear', rotation: 45, center: { x: 0.25, y: 0.75 }, size: { width: 0.8, height: 0.6 }, opacity: 0.9, colors: [{ color: '#000', position: 0 }, { color: '$brand', position: 1 }] },
      { type: 'gradient', gradientType: 'radial', colors: [{ color: '#fff', position: 0 }, { color: '#000', position: 1 }] },
      { type: 'gradient', gradientType: 'angular', rotation: 90, colors: [{ color: '#f00', position: 0 }, { color: '#0f0', position: 1 }] },
      { type: 'gradient', gradientType: 'diamond', colors: [{ color: '#00f', position: 0 }, { color: '#fff', position: 1 }] },
      { type: 'gradient', gradientType: 'weird', colors: [{ color: '#111', position: 0 }] }
    ]
  }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1', width: 100, height: 50 } },
  {
    op: 'convertPaints',
    field: 'fills',
    nodeId: 'b1',
    files: { 'a.png': PNG_1X1 },
    paints: [
      { type: 'image', url: 'a.png', mode: 'contain', opacity: 0.7, enabled: true, blendMode: 'screen' },
      { type: 'image', url: 'missing.png' },
      { type: 'image' }
    ]
  }
])
// mesh_gradient: point-count (columns+1)*(rows+1) with array positions
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertPaints',
    field: 'fills',
    paints: {
      type: 'mesh_gradient',
      columns: 1,
      rows: 1,
      colors: ['#ff0000', '#00ff00', '#0000ff', '$brand'],
      points: [[0, 0], [1, 0], [0, 1], [1, 1]],
      opacity: 0.85,
      blendMode: 'overlay'
    }
  }
])
// mesh_gradient: cell-count columns*rows (columns>1, rows>1) with {position: [x,y]} objects
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertPaints',
    field: 'fills',
    paints: {
      type: 'mesh_gradient',
      columns: 2,
      rows: 2,
      colors: ['#ff0000', '#00ff00', '#0000ff', '#ffffff'],
      points: [{ position: [0, 0] }, { position: [1, 0] }, { position: [0, 1] }, { position: [1, 1] }]
    }
  }
])
// mesh_gradient: invalid cases (mismatched count, empty, non-string color, bad position, wrong grid size)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'convertPaints',
    field: 'fills',
    paints: [
      { type: 'mesh_gradient', columns: 1, rows: 1, colors: [], points: [] },
      { type: 'mesh_gradient', columns: 1, rows: 1, colors: ['#fff'], points: [[0, 0], [1, 1]] },
      { type: 'mesh_gradient', columns: 1, rows: 1, colors: [123, '#fff', '#fff', '#fff'], points: [[0, 0], [1, 0], [0, 1], [1, 1]] },
      { type: 'mesh_gradient', columns: 1, rows: 1, colors: ['#fff', '#fff', '#fff', '#fff'], points: [[0], [1, 0], [0, 1], [1, 1]] },
      { type: 'mesh_gradient', columns: 1, rows: 1, colors: ['#fff', '#fff', '#fff', '#fff'], points: [['a', 0], [1, 0], [0, 1], [1, 1]] },
      { type: 'mesh_gradient', columns: 3, rows: 3, colors: ['#fff', '#fff'], points: [[0, 0], [1, 1]] }
    ]
  }
])
// shader paint (no shaders -> null) & unknown paint type -> null
script([
  ...quiet,
  { op: 'convertPaints', field: 'fills', paints: [{ type: 'shader', url: 'a.sksl' }, { type: 'unknown_paint' }] }
])
// real fixture nodes from pen-layout-defaults.pen & pencil_button.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'convertPaints', field: 'fills', nodeId: 'fixed-child', paints: ['$brand', '#3355aa'] }
])
// error cases
script([
  ...quiet,
  { op: 'convertPaints', field: 'fills', nodeId: 'missing', paints: '#fff' },
  { op: 'convertPaints', field: 'fills', files: 'bad', paints: '#fff' }
])

// ============================================================================
// 13. applyStroke
// ============================================================================

script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1' } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: '#000' } },
  { op: 'applyStroke', nodeId: 'b1', fields: { width: 2 } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: '#000', width: 0 } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: '#000', width: -3 } }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1' } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: '$brand', width: '$gap', alignment: 'inner', cap: 'round', join: 'bevel' } }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1' } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: '#111', width: { top: 1, right: '$gap', bottom: 0, left: 2 }, alignment: 'outer', cap: 'square', join: 'round' } }
])
script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'b1', width: 40, height: 40 } },
  { op: 'applyStroke', nodeId: 'b1', fields: { paints: { type: 'image', url: 'a.png' }, width: 3, alignment: 'unknown', cap: 'unknown', join: 'unknown' }, files: { 'a.png': PNG_1X1 } }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'buildVarContext', doc: JSON.parse(FIX_BUTTON) },
  { op: 'applyStroke', nodeId: 'fd4qq', fields: { paints: '$--primary-foreground', width: { top: 0, right: 0, bottom: 0, left: 0 } } },
  { op: 'applyStroke', nodeId: 'fd4qq', fields: { paints: '$--primary-foreground', width: 2, alignment: 'inside', cap: 'butt', join: 'miter' } }
])
script([...quiet, { op: 'applyStroke', nodeId: 'missing', fields: { paints: '#000', width: 1 } }])

// ============================================================================
// 14. applyPlaceholderLook
// ============================================================================

script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ph', layoutMode: 'VERTICAL' } },
  { op: 'applyPlaceholderLook', nodeId: 'ph', pen: { id: 'ph', type: 'script', scriptUri: 'a.js' } }
])
script([
  ...quiet,
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:1',
    overrides: {
      id: 'ph',
      layoutMode: 'HORIZONTAL',
      strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 2, align: 'CENTER', dashPattern: [] }]
    }
  },
  { op: 'applyPlaceholderLook', nodeId: 'ph', pen: { id: 'ph', type: 'browser', fill: '#ff0000', padding: 12, clip: false } }
])
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ph', layoutMode: 'NONE' } },
  { op: 'applyPlaceholderLook', nodeId: 'ph', pen: { id: 'ph', type: 'frame', unresolvedRef: 'ui:missing' } }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_IMPORTS },
  { op: 'applyPlaceholderLook', nodeId: 'chart', pen: { id: 'chart', type: 'script' } },
  { op: 'applyPlaceholderLook', nodeId: 'site', pen: { id: 'site', type: 'browser' } }
])
script([...quiet, { op: 'applyPlaceholderLook', nodeId: 'missing', pen: { id: 'm', type: 'script' } }])

// ============================================================================
// 15. placeLayers (BIG OP — 8 scripts)
// ============================================================================

// 15.1 rotated non-group in free layout
script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1', x: 10, y: 20, width: 60, height: 30 } },
  { op: 'placeLayers', placements: { r1: { x: 10, y: 20, rotation: 90, flipX: false, flipY: false } }, groupIds: [] }
])
// 15.2 flipped (flipX, flipY, both) in free layout
script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1', width: 40, height: 20 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r2', width: 40, height: 20 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r3', width: 40, height: 20 } },
  {
    op: 'placeLayers',
    placements: {
      r1: { x: 0, y: 0, rotation: 0, flipX: true, flipY: false },
      r2: { x: 10, y: 10, rotation: 0, flipX: false, flipY: true },
      r3: { x: 20, y: 20, rotation: 30, flipX: true, flipY: true }
    },
    groupIds: []
  }
])
// 15.3 inFlow (auto-layout parent, keeps x/y) vs ABSOLUTE (updates x/y)
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'auto', layoutMode: 'HORIZONTAL', width: 200, height: 100 } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'auto', overrides: { id: 'flowChild', x: 50, y: 10, width: 30, height: 20, layoutPositioning: 'AUTO' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'auto', overrides: { id: 'absChild', x: 50, y: 10, width: 30, height: 20, layoutPositioning: 'ABSOLUTE' } },
  {
    op: 'placeLayers',
    placements: {
      flowChild: { x: 5, y: 5, rotation: 45, flipX: false, flipY: false },
      absChild: { x: 5, y: 5, rotation: 45, flipX: false, flipY: false }
    },
    groupIds: []
  }
])
// 15.4 plain placement & missing node skipped
script([
  ...quiet,
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1', x: 15, y: 25, width: 40, height: 20 } },
  {
    op: 'placeLayers',
    placements: {
      r1: { x: 15, y: 25, rotation: 0, flipX: false, flipY: false },
      missing: { x: 0, y: 0, rotation: 90, flipX: false, flipY: false }
    },
    groupIds: []
  }
])
// 15.5 plain group fitted to children (no rotation)
script([
  ...quiet,
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'g1', x: 0, y: 0 } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'g1', overrides: { id: 'c1', x: 10, y: 20, width: 30, height: 40 } },
  { op: 'placeLayers', placements: { g1: { x: 0, y: 0, rotation: 0, flipX: false, flipY: false } }, groupIds: ['g1'] }
])
// 15.6 rotated & flipped group with offset
script([
  ...quiet,
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'g1', x: 10, y: 20 } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'g1', overrides: { id: 'c1', x: 5, y: 5, width: 40, height: 20 } },
  {
    op: 'placeLayers',
    placements: {
      c1: { x: 5, y: 5, rotation: 90, flipX: true, flipY: false },
      g1: { x: 10, y: 20, rotation: 45, flipX: false, flipY: false }
    },
    groupIds: ['g1']
  }
])
// 15.7 nested groups (outer before inner -> reversed processes inner first)
script([
  ...quiet,
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'outer', x: 0, y: 0 } },
  { op: 'createNode', type: 'GROUP', parent: 'outer', overrides: { id: 'inner', x: 10, y: 10 } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'inner', overrides: { id: 'leaf', x: 5, y: 5, width: 20, height: 10 } },
  {
    op: 'placeLayers',
    placements: {
      outer: { x: 0, y: 0, rotation: 15, flipX: false, flipY: false },
      inner: { x: 10, y: 10, rotation: 30, flipX: false, flipY: false }
    },
    groupIds: ['outer', 'inner']
  }
])
// 15.8 real nodes from pen-layout-defaults.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  {
    op: 'placeLayers',
    placements: { 'fixed-child': { x: 0, y: 0, rotation: 15, flipX: true, flipY: false } },
    groupIds: []
  }
])

// ============================================================================
// 16. plugin-data: writeIconOrigin, readIconOrigin, applyPenPluginData
// ============================================================================

// 16.1 writeIconOrigin & readIconOrigin full + overwrite preserving other pluginData
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'c1', pluginData: [{ pluginId: 'other', key: 'k', value: 'v' }] } },
  { op: 'writeIconOrigin', nodeId: 'c1', origin: { library: 'lucide', icon: 'star', weight: 400 } },
  { op: 'readIconOrigin', nodeId: 'c1' },
  { op: 'writeIconOrigin', nodeId: 'c1', origin: { icon: 'heart' } },
  { op: 'readIconOrigin', nodeId: 'c1' }
])
// 16.2 readIconOrigin missing entry, missing node, omitted nodeId
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'c1' } },
  { op: 'readIconOrigin', nodeId: 'c1' },
  { op: 'readIconOrigin', nodeId: 'missing' },
  { op: 'readIconOrigin' }
])
// 16.3 readIconOrigin corrupt JSON & schema-failing JSON
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'bad1', pluginData: [{ pluginId: 'pen', key: 'pen/pen/iconOrigin', value: '{broken' }] } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'bad2', pluginData: [{ pluginId: 'pen', key: 'pen/pen/iconOrigin', value: '{"icon":""}' }] } },
  { op: 'readIconOrigin', nodeId: 'bad1' },
  { op: 'readIconOrigin', nodeId: 'bad2' }
])
// 16.4 writeIconOrigin & readIconOrigin on real node fd4qq from pencil_button.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'writeIconOrigin', nodeId: 'fd4qq', origin: { library: 'lucide', icon: 'plus' } },
  { op: 'readIconOrigin', nodeId: 'fd4qq' }
])
// 16.5 writeIconOrigin with weighted Material Symbols origin + readIconOrigin on real node from pen-imports.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_IMPORTS },
  { op: 'writeIconOrigin', nodeId: 'cta', origin: { library: 'Material Symbols Outlined', icon: 'home', weight: 500 } },
  { op: 'readIconOrigin', nodeId: 'cta' }
])
// 16.6 writeIconOrigin minimal (icon only) on real node from pen-layout-defaults.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'writeIconOrigin', nodeId: 'fixed-child', origin: { icon: 'check' } },
  { op: 'readIconOrigin', nodeId: 'fixed-child' }
])
// 16.7 writeIconOrigin error
script([...quiet, { op: 'writeIconOrigin', nodeId: 'missing', origin: { icon: 'x' } }])

// 16.6 applyPenPluginData plain frame no-op early return
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } },
  { op: 'applyPenPluginData', nodeId: 'f1', pen: { id: 'f1', type: 'frame' } }
])
// 16.7 applyPenPluginData kept types: prompt, context, script, browser
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'p1' } },
  { op: 'applyPenPluginData', nodeId: 'p1', pen: { id: 'p1', type: 'prompt', model: 'gpt', context: 'c', metadata: { a: 1 }, placeholder: true, slot: ['x'] } },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'b1' } },
  { op: 'applyPenPluginData', nodeId: 'b1', pen: { id: 'b1', type: 'browser', url: 'https://example.com', deviceId: 'ios', zoom: 1.5, scrollX: 10, scrollY: 20 } }
])
// 16.8 applyPenPluginData unresolvedRef + preserves non-pen pluginData + replaces old pen entries
script([
  ...quiet,
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:1',
    overrides: {
      id: 'u1',
      pluginData: [
        { pluginId: 'other', key: 'keep', value: '1' },
        { pluginId: 'pen', key: 'pen/context', value: '"old"' }
      ]
    }
  },
  { op: 'applyPenPluginData', nodeId: 'u1', pen: { id: 'u1', type: 'frame', unresolvedRef: 'ui:btn', generated: 'placeholder' } }
])
// 16.9 applyPenPluginData on real nodes chart & site from pen-imports.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_IMPORTS },
  { op: 'applyPenPluginData', nodeId: 'chart', pen: { id: 'chart', type: 'script', scriptUri: './new.js', inputs: { k: 2 } } },
  { op: 'applyPenPluginData', nodeId: 'site', pen: { id: 'site', type: 'frame' } }
])
// 16.10 applyPenPluginData error
script([...quiet, { op: 'applyPenPluginData', nodeId: 'missing', pen: { id: 'm', type: 'script' } }])

// ============================================================================
// 17. applyTextProps (BIG OP — 9 scripts)
// ============================================================================

// 17.1 minimal defaults
script([
  ...quiet,
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text' } }
])
// 17.2 fontWeight branches (number, numeric string, named weights, unknown, var string/number)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'A', fontWeight: 600 } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'B', fontWeight: '800' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'C', fontWeight: 'extrabold' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'D', fontWeight: '$weightStr' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'E', fontWeight: '$weightName' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'F', fontWeight: '$iconWeight' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'G', fontWeight: 'bogus' } }
])
// 17.3 icon_font with default & explicit iconFontFamily, weight fallback, ignores fonts map & href
script([
  ...quiet,
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'icon_font', iconFontName: 'home', weight: 500, href: 'https://ignored' }, fonts: { 'Material Symbols Sharp': { family: 'Ignored', style: 'Bold' } } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't2' } },
  { op: 'applyTextProps', nodeId: 't2', pen: { id: 't2', type: 'icon_font', iconFontName: 'star', iconFontFamily: 'Lucide', fontWeight: 700 } }
])
// 17.4 bundled fonts map match overrides family/style/weight/italic and omits fontFamily binding
script([
  ...quiet,
  { op: 'buildVarContext', doc: { version: '2.21', variables: { f: { type: 'string', value: 'Geist-Bold' } }, children: [] } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  {
    op: 'applyTextProps',
    nodeId: 't1',
    pen: { id: 't1', type: 'text', content: 'Bundled', fontFamily: '$f', fontSize: 16 },
    fonts: { 'Geist-Bold': { family: 'Geist', style: 'Bold Italic' } }
  }
])
// 17.5 all alignments, vertical alignments, textGrowth, italic var
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'X', textAlign: 'justify', textAlignVertical: 'bottom', textGrowth: 'fixed-width-height', fontStyle: '$italicVar' } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't2' } },
  { op: 'applyTextProps', nodeId: 't2', pen: { id: 't2', type: 'text', content: 'Y', textAlign: 'right', textAlignVertical: 'middle', textGrowth: 'fixed-width', fontStyle: 'normal' } }
])
// 17.6 lineHeight & letterSpacing (literal & var)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'Spaced', lineHeight: 1.5, letterSpacing: '$gap' } }
])
// 17.7 href link: valid var href, empty content -> [], whitespace href -> []
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text', content: 'Link', href: '$hrefVar' } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't2' } },
  { op: 'applyTextProps', nodeId: 't2', pen: { id: 't2', type: 'text', content: '', href: 'https://pairdraw.com' } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't3' } },
  { op: 'applyTextProps', nodeId: 't3', pen: { id: 't3', type: 'text', content: 'NoLink', href: '   ' } }
])
// 17.8 real text nodes from pencil_button.pen (8RtfK) & pen-variables.pen (literal-text)
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'buildVarContext', doc: JSON.parse(FIX_BUTTON) },
  { op: 'applyTextProps', nodeId: '8RtfK', pen: { id: '8RtfK', type: 'text', content: 'Updated Button', fontFamily: '$--font-primary', fontSize: 16, fontWeight: 'bold', href: 'https://pairdraw.com' } }
])
// 17.9 error cases
script([
  ...quiet,
  { op: 'applyTextProps', nodeId: 'missing', pen: { id: 'm', type: 'text' } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  { op: 'applyTextProps', nodeId: 't1', pen: { id: 't1', type: 'text' }, fonts: 'bad' }
])

// ============================================================================
// 18. annotations: createAnnotation, applyAnnotation
// ============================================================================

// 18.1 createAnnotation note/prompt/context/unknown colors
script([
  ...quiet,
  { op: 'createAnnotation', pen: { id: 'n1', type: 'note', width: 200 }, parentId: '0:1' },
  { op: 'createAnnotation', pen: { id: 'p1', type: 'prompt', width: 200 }, parentId: '0:1' },
  { op: 'createAnnotation', pen: { id: 'c1', type: 'context', width: 200 }, parentId: '0:1' },
  { op: 'createAnnotation', pen: { id: 'u1', type: 'other', width: 200 }, parentId: '0:1' }
])
// 18.2 createAnnotation wide vs narrow & scale clamping (MIN_SCALE 0.25, MAX_SCALE 4)
script([
  ...quiet,
  { op: 'createAnnotation', pen: { id: 'tiny', type: 'note', width: 10 }, parentId: '0:1' },
  { op: 'createAnnotation', pen: { id: 'wide', type: 'note', width: 420 }, parentId: '0:1' },
  { op: 'createAnnotation', pen: { id: 'huge', type: 'note', width: 5000 }, parentId: '0:1' }
])
// 18.3 createAnnotation non-fixed width falls back to STICKY_SIZE
script([
  ...quiet,
  { op: 'createAnnotation', pen: { id: 'fill', type: 'note', width: 'fill_container' }, parentId: '0:1' }
])
// 18.4 createAnnotation inside real frame from pen-layout-defaults.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'createAnnotation', pen: { id: 'an1', type: 'prompt', width: 320 }, parentId: 'screen' }
])
// 18.5 createAnnotation with var width
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createAnnotation', pen: { id: 'vw', type: 'note', width: '$gap' }, parentId: '0:1' }
])

// 18.6 applyAnnotation fixed height vs hug/omitted height vs fit_content(120)
script([
  ...quiet,
  { op: 'createAnnotation', pen: { id: 'n1', type: 'note', width: 240 }, parentId: '0:1' },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', x: 10, y: 20, width: 240, height: 180, content: 'Fixed' } },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', width: 'fit_content', height: 'fit_content(120)', content: 'HugFallback' } },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', content: 'HugDefault' } }
])
// 18.7 applyAnnotation inside auto-layout parent (fill width/height) & absolute positioning
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'row', layoutMode: 'HORIZONTAL' } },
  { op: 'createAnnotation', pen: { id: 'n1', type: 'note' }, parentId: 'row' },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', width: 'fill_container', height: 'fill_container', content: 'Fill' } },
  { op: 'createAnnotation', pen: { id: 'n2', type: 'prompt' }, parentId: 'row' },
  { op: 'applyAnnotation', nodeId: 'n2', pen: { id: 'n2', type: 'prompt', layoutPosition: 'absolute', width: 'fill_container', content: 'Abs' } }
])
// 18.8 applyAnnotation variable bindings + enabled/opacity vars + unchanged content
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createAnnotation', pen: { id: 'n1', type: 'context' }, parentId: '0:1' },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'context', width: '$gap', height: '$pad', enabled: '$shown', opacity: 0.7, content: 'Same' } },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'context', content: 'Same' } }
])
// 18.9 applyAnnotation inside real pen-layout-defaults.pen frame
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'createAnnotation', pen: { id: 'n1', type: 'note', width: 300 }, parentId: 'screen' },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', width: 'fill_container', content: 'In Screen' } }
])
// 18.10 applyAnnotation error
script([...quiet, { op: 'applyAnnotation', nodeId: 'missing', pen: { id: 'm', type: 'note' } }])

// ============================================================================
// 19. icons: insideComponent, drawIcon, useIconComponent, removeUnusedIconComponents
// ============================================================================

// 19.1 insideComponent (5 scripts)
script([...quiet, { op: 'insideComponent', parentId: '0:1' }])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'c1' } },
  { op: 'createNode', type: 'FRAME', parent: 'c1', overrides: { id: 'f1' } },
  { op: 'insideComponent', parentId: 'c1' },
  { op: 'insideComponent', parentId: 'f1' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT_SET', parent: '0:1', overrides: { id: 'cs1' } },
  { op: 'createNode', type: 'FRAME', parent: 'cs1', overrides: { id: 'f1' } },
  { op: 'insideComponent', parentId: 'f1' }
])
script([...quiet, { op: 'insideComponent', parentId: 'nonexistent' }])
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'insideComponent', parentId: 'T3Um0' },
  { op: 'insideComponent', parentId: 'NWqkO' }
])

// 19.2 drawIcon (6 scripts)
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 32, height: 24, fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] } },
  { op: 'drawIcon', nodeId: 'ic', pen: { id: 'ic', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 24, height: 24 } },
  { op: 'drawIcon', nodeId: 'ic', pen: { id: 'ic', type: 'icon', library: 'Material Symbols Outlined', icon: '$iconName', weight: '$iconWeight' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 24, height: 24 } },
  { op: 'drawIcon', nodeId: 'ic', pen: { id: 'ic', type: 'icon', library: 'lucide', icon: 'missing-glyph' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 0, height: 24 } },
  { op: 'drawIcon', nodeId: 'ic', pen: { id: 'ic', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic2', width: 24, height: 24 } },
  { op: 'drawIcon', nodeId: 'ic2', pen: { id: 'ic2', type: 'icon', library: 'unknown', icon: 'star' }, icons: 'rect' },
  { op: 'drawIcon', nodeId: 'ic2', pen: { id: 'ic2', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'none' }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'drawIcon', nodeId: 'fd4qq', pen: { id: 'fd4qq', type: 'icon', library: 'lucide', icon: 'plus' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'drawIcon', nodeId: 'missing', pen: { id: 'm', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 24, height: 24 } },
  { op: 'drawIcon', nodeId: 'ic', pen: { id: 'ic', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'bad' }
])

// 19.3 useIconComponent (5 scripts)
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24, opacity: 0.5, fills: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }] } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i2', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  // Reuses cached component
  { op: 'useIconComponent', nodeId: 'i2', pen: { id: 'i2', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', name: 'MyIcon', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'Material Symbols Outlined', icon: 'home', weight: 400 }, icons: 'rect' },
  // Swaps to different icon -> swapInstanceComponent + keepName
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'heart' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  // Add an orphan child to trigger showsReplacedGlyph === true on same component
  { op: 'createNode', type: 'RECTANGLE', parent: 'i1', overrides: { id: 'extraGlyph' } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'useIconComponent', nodeId: 'missing', pen: { id: 'm', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'bad' }
])

// 19.4 removeUnusedIconComponents (5 scripts)
script([...quiet, { op: 'removeUnusedIconComponents' }])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'removeUnusedIconComponents' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'heart' }, icons: 'rect' },
  { op: 'removeUnusedIconComponents' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'deleteNode', id: 'i1' },
  { op: 'removeUnusedIconComponents' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i1', width: 24, height: 24 } },
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'i2', width: 24, height: 24 } },
  { op: 'useIconComponent', nodeId: 'i1', pen: { id: 'i1', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'useIconComponent', nodeId: 'i2', pen: { id: 'i2', type: 'icon', library: 'lucide', icon: 'check' }, icons: 'rect' },
  { op: 'useIconComponent', nodeId: 'i2', pen: { id: 'i2', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'removeUnusedIconComponents' }
])

// ============================================================================
// 20. slots: createPenSlot, claimSlot
// ============================================================================

// 20.1 createPenSlot (5 scripts)
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'comp1' } },
  { op: 'createNode', type: 'FRAME', parent: 'comp1', overrides: { id: 'sf' } },
  {
    op: 'createPenSlot',
    nodeId: 'sf',
    pen: { id: 'sf', type: 'frame', slot: ['comp1', 'nonFrame'] },
    components: {
      comp1: { id: 'comp1', type: 'frame', reusable: true },
      nonFrame: { id: 'nonFrame', type: 'rectangle', reusable: true }
    }
  }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'comp1' } },
  { op: 'createNode', type: 'FRAME', parent: 'comp1', overrides: { id: 'sf' } },
  { op: 'createPenSlot', nodeId: 'sf', pen: { id: 'sf', type: 'frame', slot: [] } }
])
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'outside' } },
  { op: 'createPenSlot', nodeId: 'outside', pen: { id: 'outside', type: 'frame', slot: [] } }
])
script([
  ...quiet,
  { op: 'readPen', text: FIX_BUTTON },
  { op: 'createPenSlot', nodeId: 'fd4qq', pen: { id: 'fd4qq', type: 'frame', slot: ['T3Um0'] }, components: { T3Um0: { id: 'T3Um0', type: 'frame', reusable: true } } }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'comp1' } },
  { op: 'createNode', type: 'FRAME', parent: 'comp1', overrides: { id: 'sf' } },
  { op: 'createPenSlot', nodeId: 'sf', pen: { id: 'sf', type: 'frame' } },
  { op: 'createPenSlot', nodeId: 'missing', pen: { id: 'm', type: 'frame', slot: [] } }
])

// 20.2 claimSlot (5 scripts)
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'sc' } },
  { op: 'createNode', type: 'FRAME', parent: 'sc', overrides: { id: 'sf' } },
  { op: 'createPenSlot', nodeId: 'sf', pen: { id: 'sf', type: 'frame', slot: [] } },
  { op: 'createInstance', componentId: 'sc', parent: '0:1', overrides: { id: 'inst' } },
  { op: 'claimSlot', instanceId: 'inst', targetId: '0:2' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'sc' } },
  { op: 'createInstance', componentId: 'sc', parent: '0:1', overrides: { id: 'inst' } },
  { op: 'claimSlot', instanceId: 'inst', targetId: '0:1' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'sc' } },
  { op: 'createNode', type: 'FRAME', parent: 'sc', overrides: { id: 'sf' } },
  { op: 'createPenSlot', nodeId: 'sf', pen: { id: 'sf', type: 'frame', slot: [] } },
  { op: 'createInstance', componentId: 'sc', parent: '0:1', overrides: { id: 'inst1' } },
  { op: 'createInstance', componentId: 'sc', parent: '0:1', overrides: { id: 'inst2' } },
  // Wrong instance (0:2 belongs to inst1, not inst2)
  { op: 'claimSlot', instanceId: 'inst2', targetId: '0:2' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'sc' } },
  { op: 'createNode', type: 'FRAME', parent: 'sc', overrides: { id: 'sf' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'sf', overrides: { id: 'inside' } },
  { op: 'createPenSlot', nodeId: 'sf', pen: { id: 'sf', type: 'frame', slot: [] } },
  { op: 'createInstance', componentId: 'sc', parent: '0:1', overrides: { id: 'inst' } },
  // Child inside slot (0:3 is child of 0:2) -> scope.frame.id !== target.id -> false
  { op: 'claimSlot', instanceId: 'inst', targetId: '0:3' }
])
script([
  ...quiet,
  { op: 'claimSlot', instanceId: 'missing', targetId: '0:1' },
  { op: 'claimSlot', instanceId: '0:1', targetId: 'missing' }
])

// ============================================================================
// 21. fieldsSetBy & redrawIconAtLaidOutSize
// ============================================================================

// 21.1 fieldsSetBy (5 scripts)
script([...quiet, { op: 'fieldsSetBy', pen: {} }])
script([...quiet, { op: 'fieldsSetBy', pen: { name: 'A', fill: '#fff', content: 'hi', fontFamily: 'Inter', href: 'https://x', status: 'done', theme: { Mode: 'Dark' }, clip: true } }])
script([...quiet, { op: 'fieldsSetBy', pen: { x: 1, stroke: '#000', strokeWidth: 2, cornerRadius: 4, padding: 8, effect: [] } }])
script([...quiet, { op: 'fieldsSetBy', pen: { reusable: true, underline: true, strikethrough: true, library: 'lucide', icon: 'star', weight: 400, ref: 'c1' } }])
script([...quiet, { op: 'fieldsSetBy', pen: { unknownKey: 1, anotherUnknown: 2, polygonCount: 5, geometry: 'M0 0' } }])

// 21.2 redrawIconAtLaidOutSize (5 scripts)
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 24, height: 24 } },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'ic', pen: { id: 'ic', type: 'icon', width: 24, height: 24, library: 'lucide', icon: 'star', fill: '#ff0000' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 32, height: 32 } },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'ic', pen: { id: 'ic', type: 'icon', width: 'fill_container', height: 32, library: 'lucide', icon: 'star', fill: '#ff0000' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { id: 'ic', width: 28, height: 28 } },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'ic', pen: { id: 'ic', type: 'icon', width: 28, height: 'fit_content', library: 'lucide', icon: 'heart', fill: '#0000ff' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 20, height: 20 } },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'ic', pen: { id: 'ic', type: 'icon', width: 'fill_container', height: 'fill_container', library: 'lucide', icon: '$iconName', fill: '$brand' }, icons: 'rect' }
])
script([
  ...quiet,
  { op: 'redrawIconAtLaidOutSize', nodeId: 'missing', pen: { id: 'm', type: 'icon', width: 'fill_container', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic', width: 20, height: 20 } },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'ic', pen: { id: 'ic', type: 'icon', width: 'fill_container', library: 'lucide', icon: 'star' }, icons: 'bad' }
])

// ============================================================================
// 22. applyPenProperties (BIG OP — 10 scripts)
// ============================================================================

// 22.1 STICKY delegates to applyAnnotation
script([
  ...quiet,
  { op: 'createAnnotation', pen: { id: 'st1', type: 'context' }, parentId: '0:1' },
  { op: 'applyPenProperties', nodeId: 'st1', pen: { id: 'st1', type: 'context', content: 'Delegated' } }
])
// 22.2 auto-layout HORIZONTAL & VERTICAL, space_between HUG -> MIN vs FIXED -> SPACE_BETWEEN
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'fHug' } },
  { op: 'applyPenProperties', nodeId: 'fHug', pen: { id: 'fHug', type: 'frame', layout: 'horizontal', justifyContent: 'space_between', alignItems: 'center', gap: '$gap', padding: '$pad', layoutIncludeStroke: true, clip: true } },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'fFixed' } },
  { op: 'applyPenProperties', nodeId: 'fFixed', pen: { id: 'fFixed', type: 'frame', layout: 'vertical', width: 200, height: 300, justifyContent: 'space_between', alignItems: 'end' } }
])
// 22.3 fit_content(N) with children vs without children (minWidth/minHeight)
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'empty' } },
  { op: 'applyPenProperties', nodeId: 'empty', pen: { id: 'empty', type: 'frame', width: 'fit_content(80)', height: 'fit_content(40)' } },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'nonEmpty' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'nonEmpty', overrides: { id: 'child' } },
  { op: 'applyPenProperties', nodeId: 'nonEmpty', pen: { id: 'nonEmpty', type: 'frame', width: 'fit_content(80)', height: 'fit_content(40)' } }
])
// 22.4 fill_container inside auto-layout (HORIZONTAL & VERTICAL) vs absolute vs non-layout parent
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'hParent', layoutMode: 'HORIZONTAL' } },
  { op: 'createNode', type: 'FRAME', parent: 'hParent', overrides: { id: 'c1' } },
  { op: 'applyPenProperties', nodeId: 'c1', pen: { id: 'c1', type: 'frame', width: 'fill_container', height: 'fill_container' } },
  { op: 'createNode', type: 'FRAME', parent: 'hParent', overrides: { id: 'cAbs' } },
  { op: 'applyPenProperties', nodeId: 'cAbs', pen: { id: 'cAbs', type: 'frame', layoutPosition: 'absolute', width: 'fill_container', height: 'fill_container' } },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'free' } },
  { op: 'applyPenProperties', nodeId: 'free', pen: { id: 'free', type: 'frame', width: 'fill_container', height: 'fill_container' } }
])
// 22.5 LINE forces stroke align CENTER
script([
  ...quiet,
  { op: 'createNode', type: 'LINE', parent: '0:1', overrides: { id: 'ln1' } },
  { op: 'applyPenProperties', nodeId: 'ln1', pen: { id: 'ln1', type: 'line', stroke: '#000', strokeWidth: 2, strokeAlignment: 'inside' } }
])
// 22.6 ELLIPSE arc, POLYGON pointCount (default, <3 clamped, 8), TEXT & icon_font
script([
  ...quiet,
  { op: 'createNode', type: 'ELLIPSE', parent: '0:1', overrides: { id: 'el1' } },
  { op: 'applyPenProperties', nodeId: 'el1', pen: { id: 'el1', type: 'ellipse', startAngle: 0, sweepAngle: 180, innerRadius: 0.5 } },
  { op: 'createNode', type: 'POLYGON', parent: '0:1', overrides: { id: 'pg1' } },
  { op: 'applyPenProperties', nodeId: 'pg1', pen: { id: 'pg1', type: 'polygon', polygonCount: 1 } },
  { op: 'createNode', type: 'POLYGON', parent: '0:1', overrides: { id: 'pg2' } },
  { op: 'applyPenProperties', nodeId: 'pg2', pen: { id: 'pg2', type: 'polygon', polygonCount: 8 } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 'icf' } },
  { op: 'applyPenProperties', nodeId: 'icf', pen: { id: 'icf', type: 'icon_font', iconFontName: 'menu' } },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 'icf2' } },
  { op: 'applyPenProperties', nodeId: 'icf2', pen: { id: 'icf2', type: 'icon_font' } }
])
// 22.7 GROUP & rotated/flipped placements + icon drawIconLayer
script([
  ...quiet,
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'g1' } },
  { op: 'applyPenProperties', nodeId: 'g1', pen: { id: 'g1', type: 'group', x: 10, y: 20, rotation: 45, flipX: true } },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ic1' } },
  { op: 'applyPenProperties', nodeId: 'ic1', pen: { id: 'ic1', type: 'icon', width: 24, height: 24, library: 'lucide', icon: 'star', fill: '#ff0000' }, icons: 'rect' }
])
// 22.8 placeholder + theme + status + var bindings
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ph' } },
  {
    op: 'applyPenProperties',
    nodeId: 'ph',
    pen: {
      id: 'ph',
      type: 'script',
      scriptUri: 'run.js',
      theme: { Mode: 'Dark' },
      enabled: '$shown',
      opacity: '$gap',
      width: '$gap',
      height: '$pad'
    }
  }
])
// 22.9 real nodes from pen-layout-defaults.pen & pencil_button.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'applyPenProperties', nodeId: 'fixed-child', pen: { id: 'fixed-child', type: 'frame', width: 'fill_container', height: 200, fill: '#112233', cornerRadius: 16 } }
])
// 22.10 error case
script([...quiet, { op: 'applyPenProperties', nodeId: 'missing', pen: { id: 'm', type: 'frame' } }])

// ============================================================================
// 23. createSceneNode (BIG OP — 10 scripts)
// ============================================================================

// 23.1 all standard node types (frame, reusable, line flat vs vector, rectangle, ellipse, polygon, group, text, icon_font, path, sticky)
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'f1', type: 'frame' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'c1', type: 'frame', reusable: true } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'lFlat', type: 'line', width: 100, height: 0 } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'lDiag', type: 'line', width: 100, height: 40 } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'r1', type: 'rectangle' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'e1', type: 'ellipse' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'p1', type: 'polygon', polygonCount: 5 } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'g1', type: 'group' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 't1', type: 'text', content: 'Hi' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'if1', type: 'icon_font', iconFontName: 'check' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'pa1', type: 'path', geometry: 'M0 0 L10 10' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'sk1', type: 'sticky' } }
])
// 23.2 annotations (note, prompt, context)
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'an1', type: 'note', content: 'N' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'an2', type: 'prompt', content: 'P' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'an3', type: 'context', content: 'C' } }
])
// 23.3 icon outside component (FRAME) vs inside component (INSTANCE)
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'icOut', type: 'icon', width: 24, height: 24, library: 'lucide', icon: 'star' }, icons: 'rect' },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'comp',
      type: 'frame',
      reusable: true,
      children: [{ id: 'icIn', type: 'icon', width: 24, height: 24, library: 'lucide', icon: 'star' }]
    },
    icons: 'rect'
  }
])
// 23.4 ref to frame component (INSTANCE with theme merge & name inherit)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      c1: { id: 'c1', type: 'frame', reusable: true, name: 'Card', theme: { Mode: 'Dark' }, fill: '$brand' }
    },
    pen: { id: 'c1', type: 'frame', reusable: true, name: 'Card', theme: { Mode: 'Dark' }, fill: '$brand' }
  },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'i1', type: 'ref', ref: 'c1', theme: { Density: 'Compact' } } }
])
// 23.5 ref to non-frame component -> plain copy with `${pen.id}/${child.id}`
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      rectComp: { id: 'rectComp', type: 'rectangle', reusable: true, fill: '#ff0000', children: [{ id: 'sub', type: 'text', content: 'Sub' }] }
    },
    pen: { id: 'rUse', type: 'ref', ref: 'rectComp' }
  }
])
// 23.6 unresolved ref -> placeholder frame + #label child
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'badRef', type: 'ref', ref: 'ui:missing' } }
])
// 23.7 embed placeholders (script/browser without children -> #label; with children -> no #label)
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'sEmpty', type: 'script', scriptUri: 'chart.js' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'sFull', type: 'script', scriptUri: 'chart.js', children: [{ id: 'gen', type: 'rectangle' }] } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'br1', type: 'browser', url: 'https://pairdraw.com' } }
])
// 23.8 duplicate ID minting & unknown node type warning
script([
  ...quiet,
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dup', type: 'rectangle' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dup', type: 'ellipse' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'unk', type: 'mystery_widget' } }
])
// 23.9 nested theme propagation & slot creation inside component
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: { c1: { id: 'c1', type: 'frame', reusable: true } },
    pen: {
      id: 'c1',
      type: 'frame',
      reusable: true,
      theme: { Mode: 'Dark' },
      children: [
        { id: 'slotChild', type: 'frame', slot: ['c1'], fill: '$brand' }
      ]
    }
  }
])
// 23.10 createSceneNode inside real frame from pen-layout-defaults.pen
script([
  ...quiet,
  { op: 'readPen', text: FIX_LAYOUT },
  { op: 'createSceneNode', parentId: 'section', pen: { id: 'newChild', type: 'frame', width: 'fill_container', height: 100, fill: '#22aa55' } }
])

// ============================================================================
// 24. inAncestorThemes
// ============================================================================

// 24.1 no themed ancestors -> Light default
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'plain', type: 'frame', children: [{ id: 'ch', type: 'rectangle' }] } },
  { op: 'inAncestorThemes', nodeId: 'ch', callback: 'resolveColor', ref: '$brand' }
])
// 24.2 single Dark ancestor -> all 3 callbacks
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dark', type: 'frame', theme: { Mode: 'Dark' }, children: [{ id: 'ch', type: 'rectangle' }] } },
  { op: 'inAncestorThemes', nodeId: 'ch', callback: 'resolveColor', ref: '$brand' },
  { op: 'inAncestorThemes', nodeId: 'ch', callback: 'resolveString', ref: '$label' },
  { op: 'inAncestorThemes', nodeId: 'ch', callback: 'resolveNumber', ref: '$gap' }
])
// 24.3 nested themed ancestors (inner overrides outer axis, outer keeps other axis)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'outer',
      type: 'frame',
      theme: { Mode: 'Dark', Density: 'Compact' },
      children: [
        {
          id: 'inner',
          type: 'frame',
          theme: { Mode: 'Light' },
          children: [{ id: 'leaf', type: 'rectangle' }]
        }
      ]
    }
  },
  { op: 'inAncestorThemes', nodeId: 'leaf', callback: 'resolveColor', ref: '$brand' },
  { op: 'inAncestorThemes', nodeId: 'leaf', callback: 'resolveNumber', ref: '$pad' }
])
// 24.4 verifies theme restored after callback (finally)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dark', type: 'frame', theme: { Mode: 'Dark' }, children: [{ id: 'ch', type: 'rectangle' }] } },
  { op: 'inAncestorThemes', nodeId: 'ch', callback: 'resolveColor', ref: '$brand' },
  { op: 'resolveColor', value: '$brand' }
])
// 24.5 error cases (unknown node, unknown callback)
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'inAncestorThemes', nodeId: 'missing', callback: 'resolveColor', ref: '$brand' },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1' } },
  { op: 'inAncestorThemes', nodeId: 'r1', callback: 'bad', ref: '$brand' }
])

// ============================================================================
// 25. populateInstances (BIG OP — 10 scripts)
// ============================================================================

// 25.1 simple ref with descendant text/fill override + own width/height override
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      cCard: { id: 'cCard', type: 'frame', reusable: true, width: 200, height: 100, children: [{ id: 'cTitle', type: 'text', content: 'Default' }] }
    },
    pen: { id: 'cCard', type: 'frame', reusable: true, width: 200, height: 100, children: [{ id: 'cTitle', type: 'text', content: 'Default' }] }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'iCard', type: 'ref', ref: 'cCard', width: 300, descendants: { cTitle: { content: 'Overridden', fill: '$brand' } } }
  },
  { op: 'populateInstances' }
])
// 25.2 nested instance inside component (inner populated first) + deep path override
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      badge: { id: 'badge', type: 'frame', reusable: true, children: [{ id: 'bTxt', type: 'text', content: 'New' }] },
      card: { id: 'card', type: 'frame', reusable: true, children: [{ id: 'bRef', type: 'ref', ref: 'badge' }] }
    },
    pen: { id: 'badge', type: 'frame', reusable: true, children: [{ id: 'bTxt', type: 'text', content: 'New' }] }
  },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'card', type: 'frame', reusable: true, children: [{ id: 'bRef', type: 'ref', ref: 'badge' }] } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'cardInst', type: 'ref', ref: 'card', descendants: { 'bRef/bTxt': { content: 'Hot' } } } },
  { op: 'populateInstances' }
])
// 25.3 replaceLayer: descendant override with `type` replaces non-instance child & detaches instance
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      box: { id: 'box', type: 'frame', reusable: true, children: [{ id: 'first', type: 'rectangle' }, { id: 'second', type: 'text', content: 'Keep' }] }
    },
    pen: { id: 'box', type: 'frame', reusable: true, children: [{ id: 'first', type: 'rectangle' }, { id: 'second', type: 'text', content: 'Keep' }] }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'boxInst', type: 'ref', ref: 'box', descendants: { first: { type: 'ellipse', id: 'repEllipse', width: 40, height: 40 } } }
  },
  { op: 'populateInstances' }
])
// 25.4 swapLayer: descendant override with `type: 'ref'` swaps nested INSTANCE for another frame component (stays INSTANCE!)
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      iconA: { id: 'iconA', type: 'frame', reusable: true, children: [{ id: 'aLeaf', type: 'text', content: 'A' }] },
      iconB: { id: 'iconB', type: 'frame', reusable: true, children: [{ id: 'bLeaf', type: 'text', content: 'B' }] },
      btn: { id: 'btn', type: 'frame', reusable: true, children: [{ id: 'ic', type: 'ref', ref: 'iconA' }] }
    },
    pen: { id: 'iconA', type: 'frame', reusable: true, children: [{ id: 'aLeaf', type: 'text', content: 'A' }] }
  },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'iconB', type: 'frame', reusable: true, children: [{ id: 'bLeaf', type: 'text', content: 'B' }] } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'btn', type: 'frame', reusable: true, children: [{ id: 'ic', type: 'ref', ref: 'iconA' }] } },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'btnInst',
      type: 'ref',
      ref: 'btn',
      descendants: { ic: { type: 'ref', ref: 'iconB', opacity: 0.7, descendants: { bLeaf: { content: 'B2' } } } }
    }
  },
  { op: 'populateInstances' }
])
// 25.5 swapLayer returns false (target ref missing/non-frame) -> falls back to replaceLayer & detaches
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      iconA: { id: 'iconA', type: 'frame', reusable: true },
      btn: { id: 'btn', type: 'frame', reusable: true, children: [{ id: 'ic', type: 'ref', ref: 'iconA' }] }
    },
    pen: { id: 'iconA', type: 'frame', reusable: true }
  },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'btn', type: 'frame', reusable: true, children: [{ id: 'ic', type: 'ref', ref: 'iconA' }] } },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'btnInst', type: 'ref', ref: 'btn', descendants: { ic: { type: 'ref', ref: 'missingComp' } } }
  },
  { op: 'populateInstances' }
])
// 25.6 descendant `children` filling a slot -> claimSlot true -> stays INSTANCE
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      sc: { id: 'sc', type: 'frame', reusable: true, children: [{ id: 'sf', type: 'frame', slot: [] }] }
    },
    pen: { id: 'sc', type: 'frame', reusable: true, children: [{ id: 'sf', type: 'frame', slot: [] }] }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'si', type: 'ref', ref: 'sc', descendants: { sf: { children: [{ id: 'slotted', type: 'text', content: 'In Slot' }] } } }
  },
  { op: 'populateInstances' }
])
// 25.7 descendant `children` on non-slot frame -> claimSlot false -> detaches instance
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      nc: { id: 'nc', type: 'frame', reusable: true, children: [{ id: 'box', type: 'frame', children: [{ id: 'old', type: 'rectangle' }] }] }
    },
    pen: { id: 'nc', type: 'frame', reusable: true, children: [{ id: 'box', type: 'frame', children: [{ id: 'old', type: 'rectangle' }] }] }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'ni', type: 'ref', ref: 'nc', descendants: { box: { children: [{ id: 'rep', type: 'text', content: 'Replaced' }] } } }
  },
  { op: 'populateInstances' }
])
// 25.8 ref.children on instance itself -> overrides children & detaches
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      c1: { id: 'c1', type: 'frame', reusable: true, children: [{ id: 'orig', type: 'rectangle' }] }
    },
    pen: { id: 'c1', type: 'frame', reusable: true, children: [{ id: 'orig', type: 'rectangle' }] }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'i1', type: 'ref', ref: 'c1', children: [{ id: 'ownChild', type: 'text', content: 'Own' }] }
  },
  { op: 'populateInstances' }
])
// 25.9 descendant override with theme + missing path ignored + copy inherits groupIds & placements
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      c1: {
        id: 'c1',
        type: 'frame',
        reusable: true,
        children: [
          { id: 'grp', type: 'group', rotation: 15, children: [{ id: 'box', type: 'rectangle', fill: '$brand' }] }
        ]
      }
    },
    pen: {
      id: 'c1',
      type: 'frame',
      reusable: true,
      children: [
        { id: 'grp', type: 'group', rotation: 15, children: [{ id: 'box', type: 'rectangle', fill: '$brand' }] }
      ]
    }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'i1',
      type: 'ref',
      ref: 'c1',
      descendants: {
        box: { theme: { Mode: 'Dark' }, fill: '$brand' },
        noSuchPath: { opacity: 0.1 }
      }
    }
  },
  { op: 'populateInstances' }
])
// 25.10 replacement layer is itself a `ref` (joins instances map during populateInstances)
script([
  ...quiet,
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      inner: { id: 'inner', type: 'frame', reusable: true, children: [{ id: 'inTxt', type: 'text', content: 'Injected' }] },
      outer: { id: 'outer', type: 'frame', reusable: true, children: [{ id: 'holder', type: 'rectangle' }] }
    },
    pen: { id: 'inner', type: 'frame', reusable: true, children: [{ id: 'inTxt', type: 'text', content: 'Injected' }] }
  },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'outer', type: 'frame', reusable: true, children: [{ id: 'holder', type: 'rectangle' }] } },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'outerInst', type: 'ref', ref: 'outer', descendants: { holder: { type: 'ref', id: 'dynRef', ref: 'inner' } } }
  },
  { op: 'populateInstances' }
])

process.stdout.write(rows.map((row) => `${row}\n`).join(''))
