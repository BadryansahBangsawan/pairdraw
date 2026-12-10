/**
 * Writes the recording inputs of `pen-ops-rs` (`rust/parity/pen/ops.ts`) as JSON lines on stdout.
 *
 *     bun rust/parity/pen/build-ops-inputs.ts > rust/pen-ops-rs/inputs.jsonl
 */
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
// Arbitrary non-image bytes
const RAW_BYTES = 'aGVsbG8='

const VAR_DOC = {
  version: '2.21',
  themes: { Mode: ['Light', 'Dark'] },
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
    iconName: {
      type: 'string',
      value: [
        { value: 'star' },
        { value: 'heart', theme: { Mode: 'Dark' } }
      ]
    },
    iconWeight: {
      type: 'number',
      value: [
        { value: 300 },
        { value: 600, theme: { Mode: 'Dark' } }
      ]
    },
    aliasLabel: { type: 'string', value: '$label' },
    cycA: { type: 'string', value: '$cycB' },
    cycB: { type: 'string', value: '$cycA' }
  },
  children: []
}

// ---- 1. document-libraries: readPenImports, readSourceLibraryPublication, writeLibraryLinks ----
script([
  ...quiet,
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' },
  {
    op: 'writeLibraryLinks',
    doc: {
      imports: { ui: './ui.pen' },
      sourceLibraryPublication: {
        libraryId: 'lib-1',
        name: 'UI Kit',
        version: '1.0.0',
        publishedAt: '2026-01-01T00:00:00Z'
      },
      enabledLibraries: [{ libraryId: 'lib-2', enabled: true }]
    }
  },
  { op: 'readPenImports' },
  { op: 'readSourceLibraryPublication' },
  { op: 'writeLibraryLinks', doc: { imports: {} } },
  { op: 'writeLibraryLinks', doc: 'bad' }
])

// ---- 2. writtenNodeIds, penDocumentFromGraph, stringifyPenDocument ----
script([
  ...quiet,
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1', name: 'F1' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'f1', overrides: { id: 'r1' } },
  { op: 'createNode', type: 'STICKY', parent: '0:1', overrides: { id: 's1' } },
  { op: 'createNode', type: 'TEXT', parent: 's1', overrides: { id: 's1body' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'c1', name: 'C1' } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'c1', overrides: { id: 'c1child' } },
  { op: 'createInstance', componentId: 'c1', parent: '0:1', overrides: { id: 'i1' } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'hid', internalOnly: true } },
  { op: 'writtenNodeIds' },
  { op: 'penDocumentFromGraph' },
  { op: 'addPage', name: 'Page 2' },
  { op: 'penDocumentFromGraph' },
  { op: 'stringifyPenDocument', doc: { version: '2.21', name: 'Test', children: [] } },
  { op: 'stringifyPenDocument', doc: 'bad' }
])

// ---- 3. penAssets & possibleValues ----
script([
  ...quiet,
  {
    op: 'penAssets',
    doc: {
      ...VAR_DOC,
      children: [
        { id: 'ic1', type: 'icon', library: 'lucide', icon: '$iconName' },
        {
          id: 'ic2',
          type: 'icon',
          library: 'Material Symbols Outlined',
          icon: 'home',
          weight: '$iconWeight'
        },
        {
          id: 'img',
          type: 'frame',
          fill: [
            { type: 'image', url: 'photos/hero.png' },
            { type: 'image', url: 'data:image/png;base64,AA==' },
            { type: 'image', url: 'pen-import:ui/logo.png' },
            { type: 'image', url: 'https://example.com/x.png' },
            { type: 'shader', url: 'fx/glow.sksl' }
          ],
          stroke: { type: 'shader', url: 'fx/stroke.sksl' },
          effect: [{ type: 'shader', url: 'fx/eff.sksl' }]
        },
        {
          id: 'legacy',
          type: 'rectangle',
          stroke: { thickness: 2, fill: { type: 'image', url: 'ignored.png' } }
        },
        {
          id: 'ref1',
          type: 'ref',
          ref: 'c',
          descendants: { bare: { icon: 'check', weight: 500 } }
        }
      ]
    }
  },
  { op: 'possibleValues', value: '$label', doc: VAR_DOC },
  { op: 'possibleValues', value: '$aliasLabel', doc: VAR_DOC },
  { op: 'possibleValues', value: '$cycA', doc: VAR_DOC },
  { op: 'possibleValues', value: '$missing', doc: VAR_DOC },
  { op: 'possibleValues', value: 'literal', doc: VAR_DOC },
  { op: 'possibleValues', doc: VAR_DOC }
])

// ---- 4. imports & library: withImports, importedDocument, withUsedImports, createLibraryRoots, markLibraryRoots, importedComponentIds ----
const LIB_RAW = {
  version: '2.21',
  themes: { Mode: ['Light', 'Dark'] },
  variables: {
    primary: { type: 'color', value: '#112233' },
    aliasPrimary: { type: 'color', value: '$primary' }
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
script([
  ...quiet,
  { op: 'importedDocument', alias: 'ui', path: './ui.pen', doc: LIB_RAW },
  { op: 'withImports', doc: { version: '2.21', children: [] }, imports: {} },
  { op: 'withUsedImports', doc: { version: '2.21', children: [] }, imports: {} },
  { op: 'withImports', doc: { version: '2.21', children: [] }, imports: 'bad' },
  { op: 'withImports', doc: { version: '2.21', children: [] }, imports: { ui: { path: 1 } } }
])

const IMPORTED_UI = {
  path: './ui.pen',
  doc: {
    version: '2.21',
    themes: { Mode: ['Light', 'Dark'] },
    variables: { 'ui:primary': { type: 'color', value: '#112233' } },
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
const HOST_DOC = {
  version: '2.21',
  imports: { ui: './ui.pen' },
  themes: { Density: ['Compact'] },
  variables: { own: { type: 'number', value: 10 } },
  children: [{ id: 'use1', type: 'ref', ref: 'ui:card' }]
}
script([
  ...quiet,
  { op: 'withImports', doc: HOST_DOC, imports: { ui: IMPORTED_UI } },
  { op: 'withUsedImports', doc: HOST_DOC, imports: { ui: IMPORTED_UI } },
  { op: 'buildVarContext', doc: { ...VAR_DOC, variables: { ...VAR_DOC.variables, 'ui:primary': { type: 'color', value: '#112233' } } } },
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'createSceneNode' },
  {
    op: 'markLibraryRoots',
    roots: [
      { id: 'ui:card', alias: 'ui', path: './ui.pen' },
      { id: 'ui:btn', alias: 'ui', path: './ui.pen' },
      { id: 'missing', alias: 'ui', path: './ui.pen' }
    ]
  },
  { op: 'importedComponentIds', imports: { ui: './ui.pen', other: './other.pen' } },
  { op: 'importedComponentIds', imports: {} },
  { op: 'markLibraryRoots', roots: 'bad' }
])
script([
  ...quiet,
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'stub' },
  { op: 'createLibraryRoots', doc: HOST_DOC, imports: { ui: IMPORTED_UI }, createCallback: 'badCb' }
])

// ---- 5. variables: buildVarContext, bindIfVar, resolve* ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'r1' } },
  { op: 'bindIfVar', nodeId: 'r1', field: 'width', value: '$gap' },
  { op: 'bindIfVar', nodeId: 'r1', field: 'height', value: '$missing' },
  { op: 'bindIfVar', nodeId: 'r1', field: 'opacity', value: 0.5 },
  { op: 'resolveNumber', value: '$gap', fallback: 4 },
  { op: 'resolveNumber', value: '$missing', fallback: 4 },
  { op: 'resolveNumber', value: '42.5', fallback: 4 },
  { op: 'resolveNumber', value: 'nope', fallback: 4 },
  { op: 'resolveNumber', value: 7 },
  { op: 'resolveNumber', fallback: 9 },
  { op: 'resolveOptionalNumber', value: '$gap' },
  { op: 'resolveOptionalNumber', value: '$label' },
  { op: 'resolveOptionalNumber', value: '12' },
  { op: 'resolveOptionalNumber', value: 'nope' },
  { op: 'resolveOptionalNumber' },
  { op: 'resolveBoolean', value: '$shown', fallback: false },
  { op: 'resolveBoolean', value: 'false', fallback: true },
  { op: 'resolveBoolean', value: 'TRUE', fallback: false },
  { op: 'resolveBoolean', value: 'yes', fallback: false },
  { op: 'resolveBoolean', fallback: false },
  { op: 'resolveString', value: '$label' },
  { op: 'resolveString', value: '$missing' },
  { op: 'resolveString', value: 'plain' },
  { op: 'resolveString' },
  { op: 'resolveColor', value: '$brand' },
  { op: 'resolveColor', value: '#123456' },
  { op: 'bindIfVar', nodeId: 'nope', field: 'width', value: '$gap' }
])

// ---- 6. layout & geometry: applyCornerRadius, applyPadding, parseSize, ellipseArc ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'f1' } },
  { op: 'applyCornerRadius', nodeId: 'f1', radius: '$gap' },
  { op: 'applyCornerRadius', nodeId: 'f1', radius: [2, '$gap', 6, 8] },
  { op: 'applyCornerRadius', nodeId: 'f1' },
  { op: 'applyPadding', nodeId: 'f1', padding: '$gap' },
  { op: 'applyPadding', nodeId: 'f1', padding: [4, '$gap'] },
  { op: 'applyPadding', nodeId: 'f1', padding: [1, 2, 3, 4] },
  { op: 'applyPadding', nodeId: 'f1' },
  { op: 'parseSize', fallback: 100 },
  { op: 'parseSize', value: 50, fallback: 100 },
  { op: 'parseSize', value: 'fill_container', fallback: 100 },
  { op: 'parseSize', value: 'fit_content', fallback: 100 },
  { op: 'parseSize', value: 'hug_content', fallback: 100 },
  { op: 'parseSize', value: 'fill_container(80)', fallback: 100 },
  { op: 'parseSize', value: 'fit_content(40)', fallback: 100 },
  { op: 'parseSize', value: 'hug_content(30)', fallback: 100 },
  { op: 'parseSize', value: '$gap', fallback: 100, withCtx: true },
  { op: 'parseSize', value: '$gap', fallback: 100, withCtx: false },
  { op: 'parseSize', value: '25', fallback: 100 },
  { op: 'parseSize', value: 'bad', fallback: 100 },
  { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse' } },
  { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', startAngle: 90, sweepAngle: 180, innerRadius: 0.5 } },
  { op: 'ellipseArc', pen: { id: 'e', type: 'ellipse', startAngle: '$gap', sweepAngle: 999, innerRadius: -1 } }
])

// ---- 7. effects, images, paints: convertEffects, createImageStore, imagePaint, convertPaints, applyStroke ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'convertEffects' },
  {
    op: 'convertEffects',
    effect: [
      { type: 'blur', radius: '$gap', enabled: '$shown', blendMode: 'multiply' },
      { type: 'background_blur', radius: 6 },
      { type: 'shadow', shadowType: 'inner', color: '$brand', offset: { x: 1, y: 2 }, blur: 4, spread: 1 },
      { type: 'shadow', blur: 8 },
      { type: 'shader', url: 'fx.sksl', blendMode: 'screen' },
      { type: 'shader', url: 'missing.sksl' },
      { type: 'unknown' }
    ],
    shaders: { 'fx.sksl': 'half4 main(float2 p) { return half4(1); }' }
  },
  { op: 'convertEffects', effect: { type: 'blur', radius: 2 }, shaders: 'bad' },
  {
    op: 'createImageStore',
    files: { 'a.png': PNG_1X1, 'raw.bin': RAW_BYTES },
    urls: ['a.png', 'a.png', 'raw.bin', 'missing.png']
  },
  { op: 'createImageStore', files: 'bad', urls: [] },
  { op: 'createImageStore', urls: 'bad' },
  {
    op: 'imagePaint',
    paint: { type: 'image', url: 'a.png', mode: 'cover' },
    image: { hash: 'h1', size: { width: 10, height: 20 } },
    box: { width: 100, height: 50 },
    opacity: 0.8
  },
  {
    op: 'imagePaint',
    paint: { type: 'image', url: 'a.png', mode: 'contain' },
    image: { hash: 'h1', size: null },
    box: { width: 100, height: 50 },
    opacity: 1
  },
  {
    op: 'imagePaint',
    paint: { type: 'image', url: 'a.png', mode: 'stretch' },
    image: { hash: 'h1', size: { width: 10, height: 10 } },
    box: { width: 100, height: 50 },
    opacity: 1
  },
  {
    op: 'imagePaint',
    paint: { type: 'image', url: 'a.png', mode: 'cover', transform: [0.5, 0, 0, 0.5, 0.25, 0.25] },
    image: { hash: 'h1', size: { width: 100, height: 100 } },
    box: { width: 200, height: 100 },
    opacity: 0.5
  },
  {
    op: 'imagePaint',
    paint: { type: 'image', url: 'a.png', mode: 'cover', transform: [0, 0, 0, 0, 0, 0] },
    image: { hash: 'h1', size: { width: 100, height: 100 } },
    box: { width: 200, height: 100 },
    opacity: 1
  },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { id: 'box', width: 100, height: 50 } },
  {
    op: 'convertPaints',
    field: 'fills',
    nodeId: 'box',
    files: { 'a.png': PNG_1X1 },
    paints: [
      '$brand',
      { type: 'color', color: '#00ff00', opacity: 0.5, blendMode: 'overlay' },
      {
        type: 'gradient',
        gradientType: 'linear',
        rotation: 90,
        colors: [
          { color: '#000', position: 0 },
          { color: '$brand', position: 1 }
        ]
      },
      { type: 'image', url: 'a.png', mode: 'contain' }
    ]
  },
  {
    op: 'applyStroke',
    nodeId: 'box',
    fields: { paints: '$brand', width: '$gap', alignment: 'inside', cap: 'round', join: 'bevel' }
  },
  {
    op: 'applyStroke',
    nodeId: 'box',
    fields: { paints: '#000', width: { top: 1, right: '$gap', bottom: 0, left: 2 }, alignment: 'outside' }
  },
  { op: 'applyStroke', nodeId: 'box', fields: { paints: '#000', width: 0 } }
])

// ---- 8. placeholders, placement, plugin-data, text ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'ph', layoutMode: 'VERTICAL' } },
  { op: 'applyPlaceholderLook', nodeId: 'ph', pen: { id: 'ph', type: 'script', scriptUri: 'a.js' } },
  { op: 'writeIconOrigin', nodeId: 'ph', origin: { library: 'lucide', icon: 'star', weight: 400 } },
  { op: 'readIconOrigin', nodeId: 'ph' },
  { op: 'readIconOrigin', nodeId: 'missing' },
  { op: 'readIconOrigin' },
  {
    op: 'applyPenPluginData',
    nodeId: 'ph',
    pen: { id: 'ph', type: 'script', scriptUri: 'a.js', context: 'ctx', placeholder: true }
  },
  { op: 'readIconOrigin', nodeId: 'ph' },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { id: 't1' } },
  {
    op: 'applyTextProps',
    nodeId: 't1',
    pen: {
      id: 't1',
      type: 'text',
      content: 'Click',
      fontFamily: 'Geist-Bold',
      fontSize: '$gap',
      fontWeight: 'semibold',
      fontStyle: 'italic',
      lineHeight: 1.5,
      letterSpacing: 0.5,
      textAlign: 'center',
      textAlignVertical: 'middle',
      textGrowth: 'fixed-width',
      href: 'https://pairdraw.com'
    },
    fonts: { 'Geist-Bold': { family: 'Geist', style: 'Bold Italic' } }
  },
  {
    op: 'applyTextProps',
    nodeId: 't1',
    pen: { id: 't1', type: 'icon_font', iconFontName: 'home', weight: 500 }
  },
  { op: 'createNode', type: 'GROUP', parent: '0:1', overrides: { id: 'g1', x: 10, y: 20 } },
  { op: 'createNode', type: 'RECTANGLE', parent: 'g1', overrides: { id: 'r1', x: 5, y: 5, width: 40, height: 20 } },
  {
    op: 'placeLayers',
    placements: {
      r1: { x: 5, y: 5, rotation: 90, flipX: true, flipY: false },
      g1: { x: 10, y: 20, rotation: 45, flipX: false, flipY: false }
    },
    groupIds: ['g1']
  }
])

// ---- 9. annotations, icons, slots, nodes, instances ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  { op: 'createAnnotation', pen: { id: 'n1', type: 'note', width: 320, content: 'Hello' }, parentId: '0:1' },
  { op: 'applyAnnotation', nodeId: 'n1', pen: { id: 'n1', type: 'note', x: 10, y: 20, width: 320, height: 'fit_content(120)', content: 'Updated' } },
  { op: 'createAnnotation', pen: { id: 'p1', type: 'prompt', width: 150 }, parentId: '0:1' },
  { op: 'applyAnnotation', nodeId: 'p1', pen: { id: 'p1', type: 'prompt', height: 200, content: 'Ask' } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { id: 'comp1', name: 'Comp' } },
  { op: 'createNode', type: 'FRAME', parent: 'comp1', overrides: { id: 'slotFrame' } },
  { op: 'insideComponent', parentId: '0:1' },
  { op: 'insideComponent', parentId: 'slotFrame' },
  {
    op: 'createPenSlot',
    nodeId: 'slotFrame',
    pen: { id: 'slotFrame', type: 'frame', slot: ['comp1', 'nonFrame'] },
    components: {
      comp1: { id: 'comp1', type: 'frame', reusable: true },
      nonFrame: { id: 'nonFrame', type: 'rectangle', reusable: true }
    }
  },
  { op: 'createInstance', componentId: 'comp1', parent: '0:1', overrides: { id: 'inst1' } },
  { op: 'claimSlot', instanceId: 'inst1', targetId: '0:1' },
  { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { id: 'icFrame', width: 32, height: 24, fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] } },
  { op: 'drawIcon', nodeId: 'icFrame', pen: { id: 'icFrame', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'drawIcon', nodeId: 'icFrame', pen: { id: 'icFrame', type: 'icon', library: 'lucide', icon: 'missing-x' }, icons: 'rect' },
  { op: 'drawIcon', nodeId: 'icFrame', pen: { id: 'icFrame', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'bad' },
  { op: 'createNode', type: 'INSTANCE', parent: 'comp1', overrides: { id: 'icInst', width: 24, height: 24, fills: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }] } },
  { op: 'useIconComponent', nodeId: 'icInst', pen: { id: 'icInst', type: 'icon', library: 'Material Symbols Outlined', icon: 'home', weight: 400 }, icons: 'rect' },
  { op: 'useIconComponent', nodeId: 'icInst', pen: { id: 'icInst', type: 'icon', library: 'lucide', icon: 'star' }, icons: 'rect' },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'icInst', pen: { id: 'icInst', type: 'icon', width: 'fill_container', height: 24, library: 'lucide', icon: 'heart', fill: '#0000ff' }, icons: 'rect' },
  { op: 'redrawIconAtLaidOutSize', nodeId: 'icInst', pen: { id: 'icInst', type: 'icon', width: 24, height: 24, library: 'lucide', icon: 'heart' }, icons: 'rect' },
  { op: 'removeUnusedIconComponents' }
])

// ---- 10. fieldsSetBy, createSceneNode, applyPenProperties, inAncestorThemes, populateInstances ----
script([
  ...quiet,
  { op: 'fieldsSetBy', pen: { fill: '#fff', strokeWidth: 2, content: 'hi', unknownKey: 1 } },
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: {
      id: 'darkWrap',
      type: 'frame',
      theme: { Mode: 'Dark' },
      children: [{ id: 'childBox', type: 'rectangle', fill: '$brand' }]
    }
  },
  { op: 'inAncestorThemes', nodeId: 'childBox', callback: 'resolveColor', ref: '$brand' },
  { op: 'inAncestorThemes', nodeId: 'childBox', callback: 'resolveString', ref: '$label' },
  { op: 'inAncestorThemes', nodeId: 'childBox', callback: 'resolveNumber', ref: '$gap' },
  { op: 'inAncestorThemes', nodeId: 'childBox', callback: 'bad', ref: '$gap' },
  {
    op: 'applyPenProperties',
    nodeId: 'childBox',
    pen: { id: 'childBox', type: 'polygon', polygonCount: 6, fill: '#abcdef' }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      cCard: {
        id: 'cCard',
        type: 'frame',
        reusable: true,
        children: [{ id: 'cTitle', type: 'text', content: 'Default' }]
      }
    },
    pen: {
      id: 'cCard',
      type: 'frame',
      reusable: true,
      children: [{ id: 'cTitle', type: 'text', content: 'Default' }]
    }
  },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    pen: { id: 'cInst', type: 'ref', ref: 'cCard', descendants: { cTitle: { content: 'Overridden' } } }
  },
  { op: 'populateInstances' }
])

// ---- 11. Extra edge cases: claimSlot true, malformed iconOrigin, empty libraryRoots, duplicate id, unresolved ref ----
script([
  ...quiet,
  { op: 'buildVarContext', doc: VAR_DOC },
  {
    op: 'createSceneNode',
    parentId: '0:1',
    components: {
      slotComp: {
        id: 'slotComp',
        type: 'frame',
        reusable: true,
        children: [{ id: 'sFrame', type: 'frame', slot: [] }]
      }
    },
    pen: {
      id: 'slotComp',
      type: 'frame',
      reusable: true,
      children: [{ id: 'sFrame', type: 'frame', slot: [] }]
    }
  },
  { op: 'createInstance', componentId: 'slotComp', parent: '0:1', overrides: { id: 'slotInst' } },
  // The cloned slot frame inside slotInst gets deterministic id 0:2 (since 0:1 is Page 1, 0:2 is the first minted id)
  { op: 'getChildren', id: 'slotInst' },
  { op: 'claimSlot', instanceId: 'slotInst', targetId: '0:2' },
  // Malformed iconOrigin pluginData -> readIconOrigin returns undefined
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:1',
    overrides: {
      id: 'badOrigin',
      pluginData: [{ pluginId: 'pen', key: 'pen/pen/iconOrigin', value: '{not-json' }]
    }
  },
  { op: 'readIconOrigin', nodeId: 'badOrigin' },
  // Empty createLibraryRoots (no imported components referenced)
  { op: 'createLibraryRoots', doc: { version: '2.21', children: [] }, imports: { ui: IMPORTED_UI } },
  // Duplicate id minting & unresolved ref & unknown node type
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dup', type: 'rectangle' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'dup', type: 'ellipse', startAngle: 0, sweepAngle: 90 } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'badRef', type: 'ref', ref: 'nope' } },
  { op: 'createSceneNode', parentId: '0:1', pen: { id: 'unk', type: 'mystery_widget' } },
  // applyPenProperties on LINE and STICKY
  { op: 'createNode', type: 'LINE', parent: '0:1', overrides: { id: 'ln1' } },
  { op: 'applyPenProperties', nodeId: 'ln1', pen: { id: 'ln1', type: 'line', stroke: '#000', strokeWidth: 2 } },
  { op: 'createAnnotation', pen: { id: 'st1', type: 'context' }, parentId: '0:1' },
  { op: 'applyPenProperties', nodeId: 'st1', pen: { id: 'st1', type: 'context', content: 'Note via applyPenProperties' } }
])

process.stdout.write(rows.map((row) => `${row}\n`).join(''))
