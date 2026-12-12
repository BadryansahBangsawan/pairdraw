/**
 * Generates `rust/parity/scene-graph/extra/inputs.jsonl`: hand cases covering all 53 ported
 * scene-graph exports in `extra.rs` (21 constants + 32 functions) plus deterministic seeded
 * generator cases.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

type Op = Record<string, unknown>

function line(ops: Op[]): string {
  return JSON.stringify({ fn: 'runExtraScript', args: [JSON.stringify(ops)] })
}

function mulberry32(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const EMPTY_MEMORY = {
  version: 1,
  colors: { enforcement: 'warn', values: [] },
  fonts: { enforcement: 'warn', values: [] },
  fontSizes: { enforcement: 'warn', values: [] },
  spacing: { enforcement: 'warn', values: [] },
  radii: { enforcement: 'warn', values: [] },
  decisions: [],
  examples: []
}

const handCases: Op[][] = [
  // 1. All 21 constants
  [{ op: 'constants' }],

  // 2. copyStroke & copyStrokes
  [
    {
      op: 'copyStroke',
      stroke: {
        type: 'SOLID',
        color: { r: 0.2, g: 0.4, b: 0.6, a: 1 },
        weight: 2,
        opacity: 0.8,
        visible: true,
        align: 'CENTER',
        dashPattern: [4, 2]
      }
    },
    {
      op: 'copyStroke',
      stroke: {
        type: 'SOLID',
        color: { r: 1, g: 0, b: 0, a: 0.5 },
        weight: 1,
        opacity: 1,
        visible: false,
        align: 'INSIDE',
        cap: 'ROUND',
        join: 'BEVEL'
      }
    },
    {
      op: 'copyStrokes',
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 1,
          opacity: 1,
          visible: true,
          align: 'OUTSIDE',
          dashPattern: [8, 4, 2, 4]
        },
        {
          type: 'SOLID',
          color: { r: 1, g: 1, b: 1, a: 0.25 },
          weight: 3,
          opacity: 0.5,
          visible: true,
          align: 'CENTER'
        }
      ]
    },
    { op: 'copyStrokes', strokes: [] }
  ],

  // 3. copyDerivedGlyphs
  [
    { op: 'copyDerivedGlyphs', glyphs: [] },
    {
      op: 'copyDerivedGlyphs',
      glyphs: [
        {
          commandsBlob: { $bytes: [1, 2, 3] },
          x: 10,
          y: 20,
          fontSize: 16,
          firstCharacter: 0,
          rotation: 0
        },
        {
          commandsBlob: { $bytes: [4, 5, 6] },
          x: 18.5,
          y: 20,
          fontSize: 16,
          firstCharacter: 1,
          rotation: 0.5
        }
      ]
    }
  ],

  // 4. isShapeWithTextType
  [
    'SQUARE',
    'ELLIPSE',
    'DIAMOND',
    'TRIANGLE_UP',
    'TRIANGLE_DOWN',
    'ROUNDED_RECTANGLE',
    'PARALLELOGRAM_RIGHT',
    'PARALLELOGRAM_LEFT',
    'ENG_DATABASE',
    'ENG_QUEUE',
    'ENG_FILE',
    'ENG_FOLDER',
    'TRAPEZOID',
    'PREDEFINED_PROCESS',
    'SHIELD',
    'DOCUMENT_SINGLE',
    'DOCUMENT_MULTIPLE',
    'MANUAL_INPUT',
    'HEXAGON',
    'CHEVRON',
    'PENTAGON',
    'OCTAGON',
    'STAR',
    'PLUS',
    'ARROW_LEFT',
    'ARROW_RIGHT',
    'SUMMING_JUNCTION',
    'OR',
    'SPEECH_BUBBLE',
    'INTERNAL_STORAGE',
    'UNKNOWN',
    '',
    null,
    42,
    true
  ].map((value) => ({ op: 'isShapeWithTextType', value })),

  // 5. figmaDevStatusOf
  ['ready-for-dev', 'completed', 'done', 'draft', '', null, { $undefined: true }].map(
    (stateId) => ({ op: 'figmaDevStatusOf', stateId })
  ),

  // 6. percentLength
  [0, 100, -50, 12.5, { $num: 'NaN' }, { $num: 'Infinity' }, { $num: '-0' }].map((value) => ({
    op: 'percentLength',
    value
  })),

  // 7. isUnsupportedVariableValue
  [
    {
      expression: 'UNSUPPORTED',
      function: 'VAR_MODE_LOOKUP',
      value: {},
      references: [],
      modes: []
    },
    { aliasId: 'v1' },
    { r: 1, g: 0, b: 0, a: 1 },
    42,
    'hello',
    true,
    { $undefined: true },
    // The check reads `expression` only: renamed or missing fields still count (held-out 2026-12-12).
    {
      expression: 'UNSUPPORTED',
      function: 'VAR_MODE_LOOKUP',
      value: {},
      referencés: [],
      modes: []
    },
    { expression: 'UNSUPPORTED' },
    { expression: 'unsupported' },
    [],
    null
  ].map((value) => ({ op: 'isUnsupportedVariableValue', value })),

  // 8. generatedFrameKind, generatedFrameText, layerResizes
  [
    { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Plain' } },
    { op: 'createNode', type: 'STICKY', parent: '0:2', overrides: { name: 'Note' } },
    { op: 'createNode', type: 'TEXT', parent: '0:4', overrides: { name: 'Body', text: 'hi' } },
    { op: 'createNode', type: 'TEXT', parent: '0:4', overrides: { name: 'Author', text: 'me' } },
    { op: 'createNode', type: 'SHAPE_WITH_TEXT', parent: '0:2', overrides: { name: 'Box' } },
    { op: 'createNode', type: 'TEXT', parent: '0:7', overrides: { name: 'Label', text: 'ok' } },
    { op: 'createNode', type: 'CONNECTOR', parent: '0:2', overrides: { name: 'Conn' } },
    {
      op: 'createNode',
      type: 'VECTOR',
      parent: '0:9',
      overrides: {
        name: 'Line',
        vectorNetwork: {
          vertices: [
            { x: 0, y: 0 },
            { x: 100, y: 50 }
          ],
          segments: [{ start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }],
          regions: []
        }
      }
    },
    { op: 'createNode', type: 'TEXT', parent: '0:9', overrides: { name: 'Label', text: 'edge' } },
    { op: 'generatedFrameKind', id: '0:3' },
    { op: 'generatedFrameKind', id: '0:4' },
    { op: 'generatedFrameKind', id: '0:7' },
    { op: 'generatedFrameKind', id: '0:9' },
    { op: 'generatedFrameText', id: '0:3' },
    { op: 'generatedFrameText', id: '0:4' },
    { op: 'generatedFrameText', id: '0:7' },
    { op: 'generatedFrameText', id: '0:9' },
    { op: 'layerResizes', id: '0:3' },
    { op: 'layerResizes', id: '0:4' },
    { op: 'layerResizes', id: '0:7' },
    { op: 'layerResizes', id: '0:9' },
    { op: 'connectorLineEnds', id: '0:9' },
    { op: 'connectorLineEnds', id: '0:3' }
  ],

  // 9. partBinding, textBinding, renameBehaviourProperties
  [
    {
      op: 'partBinding',
      behaviour: {
        kind: 'button',
        parts: { label: 'Label', icon: 'Icon' },
        texts: { label: { propertyId: 'p1', fallback: 'Click' } },
        booleans: { disabled: { propertyId: 'p2' } },
        states: { propertyId: 'p3' }
      },
      part: 'label'
    },
    {
      op: 'partBinding',
      behaviour: {
        kind: 'button',
        parts: { label: 'Label' }
      },
      part: 'missing'
    },
    {
      op: 'textBinding',
      behaviour: {
        kind: 'button',
        parts: {},
        texts: { title: { propertyId: 'prop-title' } }
      },
      part: 'title'
    },
    {
      op: 'textBinding',
      behaviour: {
        kind: 'button',
        parts: {},
        texts: { title: { propertyId: 'prop-title' } }
      },
      part: 'other'
    },
    {
      op: 'renameBehaviourProperties',
      behaviour: {
        kind: 'toggle',
        parts: { thumb: 'Thumb' },
        booleans: { checked: { propertyId: 'old-b' }, disabled: { propertyId: 'keep-b' } },
        texts: { label: { propertyId: 'old-t' } },
        states: { propertyId: 'old-s' }
      },
      map: { 'old-b': 'new-b', 'old-t': 'new-t', 'old-s': 'new-s' }
    }
  ],

  // 10. editCommentThread
  [
    {
      op: 'editCommentThread',
      threads: [
        { id: 't1', text: 'first', resolved: false, updatedAt: '2026-01-01T00:00:00Z' },
        { id: 't2', text: 'second', resolved: true, updatedAt: '2026-01-01T00:00:00Z' }
      ],
      threadId: 't1',
      now: '2026-05-01T12:00:00Z',
      mode: 'resolve'
    },
    {
      op: 'editCommentThread',
      threads: [
        { id: 't1', text: 'first', resolved: false, updatedAt: '2026-01-01T00:00:00Z' },
        { id: 't2', text: 'second', resolved: true, updatedAt: '2026-01-01T00:00:00Z' }
      ],
      threadId: 't2',
      now: '2026-05-01T12:05:00Z',
      mode: 'reopen'
    },
    {
      op: 'editCommentThread',
      threads: [{ id: 't1', text: 'hello', resolved: false, updatedAt: '2026-01-01T00:00:00Z' }],
      threadId: 't1',
      now: '2026-05-01T12:10:00Z',
      mode: 'rename'
    },
    {
      op: 'editCommentThread',
      threads: [{ id: 't1', text: 'hello', resolved: false, updatedAt: '2026-01-01T00:00:00Z' }],
      threadId: 'missing',
      now: '2026-05-01T12:10:00Z',
      mode: 'resolve'
    },
    // `rename` appends to `String(thread.text)`: a null text is "null" (held-out 2026-12-12).
    {
      op: 'editCommentThread',
      threads: [
        { id: 'c1', text: null, resolved: true, updatedAt: '2026-01-01T00:00:00Z' },
        { id: 'c2', text: 'b', resolved: false, updatedAt: '2026-01-01T00:00:00Z' }
      ],
      threadId: 'c1',
      now: '2026-06-23T00:00:00Z',
      mode: 'rename'
    }
  ],

  // 11. normalizeDesignValue
  [
    { op: 'normalizeDesignValue', group: 'colors', value: '#ff00aa' },
    { op: 'normalizeDesignValue', group: 'colors', value: '  #abc  ' },
    { op: 'normalizeDesignValue', group: 'colors', value: 'rgb(255, 0, 128)' },
    { op: 'normalizeDesignValue', group: 'colors', value: 'not-a-color' },
    { op: 'normalizeDesignValue', group: 'colors', value: 123 },
    { op: 'normalizeDesignValue', group: 'fonts', value: '  Inter  ' },
    { op: 'normalizeDesignValue', group: 'fonts', value: '   ' },
    { op: 'normalizeDesignValue', group: 'fonts', value: 'x'.repeat(101) },
    { op: 'normalizeDesignValue', group: 'fonts', value: 42 },
    { op: 'normalizeDesignValue', group: 'fontSizes', value: 16 },
    { op: 'normalizeDesignValue', group: 'fontSizes', value: '24' },
    { op: 'normalizeDesignValue', group: 'fontSizes', value: 0 },
    { op: 'normalizeDesignValue', group: 'fontSizes', value: -4 },
    { op: 'normalizeDesignValue', group: 'spacing', value: 0 },
    { op: 'normalizeDesignValue', group: 'spacing', value: '8' },
    { op: 'normalizeDesignValue', group: 'spacing', value: '' },
    { op: 'normalizeDesignValue', group: 'spacing', value: -1 },
    { op: 'normalizeDesignValue', group: 'radii', value: 0 },
    { op: 'normalizeDesignValue', group: 'radii', value: 12.5 },
    { op: 'normalizeDesignValue', group: 'radii', value: 'abc' }
  ],

  // 12. addDesignDecision & pinDesignExample
  [
    { op: 'addDesignDecision', memory: EMPTY_MEMORY, text: '  Use 8px grid  ', author: 'person' },
    { op: 'addDesignDecision', memory: EMPTY_MEMORY, text: '   ', author: 'agent' },
    {
      op: 'addDesignDecision',
      memory: EMPTY_MEMORY,
      text: `${'a'.repeat(399)}  extra`,
      author: 'agent'
    },
    {
      op: 'addDesignDecision',
      memory: {
        ...EMPTY_MEMORY,
        decisions: Array.from({ length: 40 }, (_, i) => ({
          id: `000000${String(i).padStart(2, '0')}`,
          text: `d${i}`,
          author: 'person'
        }))
      },
      text: 'overflow',
      author: 'person'
    },
    { op: 'pinDesignExample', memory: EMPTY_MEMORY, nodeId: '0:3' },
    {
      op: 'pinDesignExample',
      memory: { ...EMPTY_MEMORY, examples: [{ nodeId: '0:3' }] },
      nodeId: '0:3'
    },
    {
      op: 'pinDesignExample',
      memory: {
        ...EMPTY_MEMORY,
        examples: Array.from({ length: 12 }, (_, i) => ({ nodeId: `0:${i}` }))
      },
      nodeId: '0:99'
    }
  ],

  // 13. clearInstanceOverrides
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Comp' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Child' } },
    { op: 'createInstance', componentId: '0:3', parent: '0:2' },
    { op: 'recordInstanceOverride', id: '0:5', fields: ['name'] },
    { op: 'recordInstanceOverride', id: '0:6', fields: ['fills'] },
    { op: 'clearInstanceOverrides', id: '0:5' },
    { op: 'clearInstanceOverrides', id: '0:5' }
  ],

  // 14. contentPluginData
  [
    { op: 'contentPluginData', entries: [] },
    {
      op: 'contentPluginData',
      entries: [
        { pluginId: 'pairdraw', key: 'icon', value: '{"name":"lucide:home"}' },
        { pluginId: 'pairdraw', key: 'comments', value: '[]' },
        { pluginId: 'pairdraw', key: 'status', value: '"draft"' },
        { pluginId: 'pairdraw', key: 'behaviour', value: '{}' },
        { pluginId: 'open-pencil', key: 'okhcl', value: '{}' },
        { pluginId: 'other-plugin', key: 'z-key', value: '1' },
        { pluginId: 'other-plugin', key: 'a-key', value: '2' },
        { pluginId: 'alpha-plugin', key: 'comments', value: 'kept-because-other-plugin' }
      ]
    }
  ],

  // 15. presetAnimates
  [
    { op: 'presetAnimates', preset: { id: 'p1', components: [] }, motion: {} },
    {
      op: 'presetAnimates',
      preset: { id: 'p2', components: [{ type: 'mesh', props: { speed: 0 } }] },
      motion: { mesh: { animates: false, speed: true } }
    },
    {
      op: 'presetAnimates',
      preset: { id: 'p3', components: [{ type: 'mesh', props: { speed: 1.5 } }] },
      motion: { mesh: { animates: false, speed: true } }
    },
    {
      op: 'presetAnimates',
      preset: { id: 'p4', components: [{ type: 'static', props: { animated: true } }] },
      motion: { static: { animates: false, speed: false } }
    },
    {
      op: 'presetAnimates',
      preset: {
        id: 'p5',
        components: [
          {
            type: 'group',
            props: { speed: 0 },
            children: [{ type: 'wave', props: {} }]
          }
        ]
      },
      motion: { group: { animates: false, speed: false }, wave: { animates: true, speed: false } }
    },
    {
      op: 'presetAnimates',
      preset: { id: 'p6', components: [{ type: 'unknown-shader', props: {} }] },
      motion: {}
    }
  ],

  // 16. All 9 paragraph functions
  [
    { op: 'paragraphIndexAt', text: 'abc\ndef\nghi', offset: 0 },
    { op: 'paragraphIndexAt', text: 'abc\ndef\nghi', offset: 3 },
    { op: 'paragraphIndexAt', text: 'abc\ndef\nghi', offset: 4 },
    { op: 'paragraphIndexAt', text: 'abc\ndef\nghi', offset: 99 },
    { op: 'paragraphIndexAt', text: 'abc\ndef\nghi', offset: -5 },
    { op: 'paragraphIndexAt', text: 'a😀\nb', offset: 3 },
    { op: 'paragraphIndexAt', text: 'a😀\nb', offset: 4 },
    {
      op: 'withParagraphSpacing',
      style: { listType: 'NONE', indentation: 0 },
      field: 'paragraphSpacing',
      value: 12
    },
    {
      op: 'withParagraphSpacing',
      style: { listType: 'UNORDERED', indentation: 1, paragraphSpacing: 12, listSpacing: 4 },
      field: 'paragraphSpacing'
    },
    {
      op: 'withParagraphSpacing',
      style: { listType: 'NONE', indentation: 0 },
      field: 'paragraphIndent',
      value: 8
    },
    {
      op: 'withListType',
      style: { listType: 'NONE', indentation: 0 },
      listType: 'UNORDERED'
    },
    {
      op: 'withListType',
      style: { listType: 'ORDERED', indentation: 3 },
      listType: 'NONE'
    },
    {
      op: 'withListType',
      style: { listType: 'ORDERED', indentation: 9 },
      listType: 'UNORDERED'
    },
    {
      op: 'withIndentation',
      style: { listType: 'NONE', indentation: 0 },
      indentation: 2.6
    },
    {
      op: 'withIndentation',
      style: { listType: 'UNORDERED', indentation: 1 },
      indentation: 0
    },
    {
      op: 'withIndentation',
      style: { listType: 'ORDERED', indentation: 2 },
      indentation: 10
    },
    {
      op: 'paragraphStylesWithoutSpacing',
      paragraphs: [
        { listType: 'NONE', indentation: 0, paragraphSpacing: 10 },
        { listType: 'UNORDERED', indentation: 1, paragraphSpacing: 10, listSpacing: 4 },
        { listType: 'NONE', indentation: 0, paragraphSpacing: 8 }
      ],
      field: 'paragraphSpacing'
    },
    {
      op: 'paragraphStylesAfterEdit',
      paragraphs: [
        { listType: 'UNORDERED', indentation: 1 },
        { listType: 'ORDERED', indentation: 2 }
      ],
      text: 'one\ntwo',
      start: 2,
      end: 5,
      inserted: 'X\nY\nZ'
    },
    {
      op: 'paragraphStylesAfterEdit',
      paragraphs: [],
      text: 'one\ntwo',
      start: 0,
      end: 3,
      inserted: 'a\nb'
    },
    {
      op: 'paragraphStylesInRange',
      paragraphs: [{ listType: 'NONE', indentation: 0 }],
      text: 'one\ntwo\nthree',
      start: 4,
      end: 8,
      mode: 'setBullet'
    },
    {
      op: 'paragraphStylesInRange',
      paragraphs: [
        { listType: 'NONE', indentation: 0, paragraphSpacing: 12 },
        { listType: 'NONE', indentation: 0, paragraphSpacing: 12 }
      ],
      text: 'one\ntwo',
      start: 0,
      end: 7,
      mode: 'clearSpacing'
    },
    {
      op: 'paragraphStylesAfterTextChange',
      paragraphs: [
        { listType: 'UNORDERED', indentation: 1 },
        { listType: 'ORDERED', indentation: 2 }
      ],
      before: 'hello\nworld',
      after: 'hello\nbeautiful\nworld'
    },
    {
      op: 'paragraphStylesAfterTextChange',
      paragraphs: [{ listType: 'UNORDERED', indentation: 1 }],
      before: 'same',
      after: 'same'
    }
  ],

  // 17. sharedParagraphSpacing on graph TEXT nodes
  [
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:2',
      overrides: {
        text: 'a\nb\nc',
        paragraphSpacing: 10,
        textParagraphs: [
          { listType: 'NONE', indentation: 0, paragraphSpacing: 12 },
          { listType: 'NONE', indentation: 0, paragraphSpacing: 12 },
          { listType: 'NONE', indentation: 0 }
        ]
      }
    },
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'paragraphSpacing' },
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'paragraphSpacing', first: 0, last: 1 },
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'paragraphSpacing', first: 1, last: 2 },
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'listSpacing' },
    // The driver validates `field` before it reads the node (held-out 2026-12-12).
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'héllo wörld' }
  ],
  [
    {
      op: 'createNode',
      type: 'héllo wörld',
      parent: '0:2',
      overrides: {
        text: 'a\nb\nc',
        paragraphSpacing: 10,
        textParagraphs: [
          { listType: 'NONE', indentation: 0, paragraphSpacing: 12 },
          { listType: 'NONE', indentation: 0, paragraphSpacing: 12 },
          { listType: 'NONE', indentation: 0 }
        ]
      }
    },
    { op: 'sharedParagraphSpacing', id: '0:3', field: 'paragraphSpacing', first: 0, last: null }
  ],

  // 18. resolvedIconBinding & collectionsBoundIn
  [
    {
      op: 'addCollection',
      collection: {
        id: 'c1',
        name: 'Icons',
        modes: [
          { modeId: 'm1', name: 'Light' },
          { modeId: 'm2', name: 'Dark' }
        ],
        defaultModeId: 'm1',
        variableIds: []
      }
    },
    {
      op: 'addCollection',
      collection: {
        id: 'c2',
        name: 'Fonts',
        modes: [{ modeId: 'm3', name: 'Default' }],
        defaultModeId: 'm3',
        variableIds: []
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: 'v_icon',
        name: 'nav/icon',
        type: 'STRING',
        collectionId: 'c1',
        valuesByMode: { m1: 'lucide:star', m2: '  lucide:moon  ' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: 'v_bad',
        name: 'nav/bad',
        type: 'STRING',
        collectionId: 'c1',
        valuesByMode: { m1: 'NOT VALID ICON' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: 'v_font',
        name: 'body/font',
        type: 'STRING',
        collectionId: 'c2',
        valuesByMode: { m3: 'Inter' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:2',
      overrides: {
        name: 'IconFrame',
        pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: '{"name":"lucide:home"}' }],
        boundVariables: { iconName: 'v_icon' }
      }
    },
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:2',
      overrides: {
        name: 'SameIconFrame',
        pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: '{"name":"lucide:star"}' }],
        boundVariables: { iconName: 'v_icon' }
      }
    },
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:2',
      overrides: {
        name: 'BadIconFrame',
        pluginData: [{ pluginId: 'pairdraw', key: 'icon', value: '{"name":"lucide:home"}' }],
        boundVariables: { iconName: 'v_bad' }
      }
    },
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:3',
      overrides: {
        text: 'hello',
        styleRuns: [{ start: 0, length: 5, style: { boundVariables: { fontFamily: 'v_font' } } }]
      }
    },
    { op: 'resolvedIconBinding', id: '0:3' },
    { op: 'resolvedIconBinding', id: '0:3', fallback: 'default' },
    { op: 'setActiveMode', collectionId: 'c1', modeId: 'm2' },
    { op: 'resolvedIconBinding', id: '0:3', fallback: 'active' },
    { op: 'resolvedIconBinding', id: '0:3', fallback: 'default' },
    { op: 'resolvedIconBinding', id: '0:4' },
    { op: 'resolvedIconBinding', id: '0:5' },
    { op: 'resolvedIconBinding', id: '0:6' },
    { op: 'collectionsBoundIn', roots: ['0:3'] },
    { op: 'collectionsBoundIn', roots: ['0:2'] },
    { op: 'collectionsBoundIn', roots: [] }
  ],

  // 19. Error paths
  [
    {
      op: 'withListType',
      style: { listType: 'NONE', indentation: 0 },
      listType: 'INVALID'
    },
    {
      op: 'editCommentThread',
      threads: [{ id: 't1', text: 'hi', resolved: false, updatedAt: '2026-01-01T00:00:00Z' }],
      threadId: 't1',
      now: '2026-01-02T00:00:00Z',
      mode: 'bad'
    },
    {
      op: 'paragraphStylesInRange',
      paragraphs: [{ listType: 'NONE', indentation: 0 }],
      text: 'hi',
      start: 0,
      end: 1,
      mode: 'bad'
    },
    { op: 'withIndentation', indentation: 1 },
    { op: 'generatedFrameKind', id: 'missing' }
  ]
]

// Seeded fuzz cases (82 cases -> total 100 cases)
const rng = mulberry32(0x56_32_20_26)
const pick = <T>(arr: readonly T[]): T => arr[Math.floor(rng() * arr.length)]
const randInt = (lo: number, hi: number): number => lo + Math.floor(rng() * (hi - lo + 1))

const generatedCases: Op[][] = []
const LIST_TYPES = ['NONE', 'ORDERED', 'UNORDERED'] as const
const SPACING_FIELDS = ['listSpacing', 'paragraphSpacing', 'paragraphIndent'] as const
const GROUPS = ['colors', 'fonts', 'fontSizes', 'spacing', 'radii'] as const
const AUTHORS = ['person', 'agent'] as const
const COMMENT_MODES = ['resolve', 'reopen', 'rename'] as const

for (let i = 0; i < 82; i++) {
  const ops: Op[] = []
  // Paragraph fuzz
  const lineCount = randInt(1, 5)
  const lines = Array.from({ length: lineCount }, () =>
    Array.from({ length: randInt(0, 6) }, () => pick(['a', 'b', 'c', 'x', '😀', ' '])).join('')
  )
  const txt = lines.join('\n')
  const paras = Array.from({ length: randInt(0, lineCount) }, () => {
    const p: Record<string, unknown> = {
      listType: pick(LIST_TYPES),
      indentation: randInt(0, 5)
    }
    if (rng() < 0.5) p.paragraphSpacing = randInt(0, 24)
    if (rng() < 0.3) p.listSpacing = randInt(0, 12)
    return p
  })
  const start = randInt(0, txt.length)
  const end = randInt(start, txt.length)
  const inserted = pick(['', 'hi', '\n', 'a\nb\nc', '😀\n'])
  ops.push({ op: 'paragraphIndexAt', text: txt, offset: randInt(-2, txt.length + 2) })
  ops.push({ op: 'paragraphStylesAfterEdit', paragraphs: paras, text: txt, start, end, inserted })
  ops.push({
    op: 'paragraphStylesInRange',
    paragraphs: paras,
    text: txt,
    start,
    end,
    mode: pick(['setSpacing', 'clearSpacing', 'setBullet']),
    spacing: randInt(0, 32)
  })
  ops.push({
    op: 'paragraphStylesWithoutSpacing',
    paragraphs: paras,
    field: pick(SPACING_FIELDS)
  })
  ops.push({
    op: 'paragraphStylesAfterTextChange',
    paragraphs: paras,
    before: txt,
    after: txt.slice(0, start) + inserted + txt.slice(end)
  })
  const singleStyle = {
    listType: pick(LIST_TYPES),
    indentation: randInt(0, 6)
  }
  ops.push({ op: 'withListType', style: singleStyle, listType: pick(LIST_TYPES) })
  ops.push({ op: 'withIndentation', style: singleStyle, indentation: randInt(-2, 8) + 0.5 })
  ops.push({
    op: 'withParagraphSpacing',
    style: singleStyle,
    field: pick(SPACING_FIELDS),
    ...(rng() < 0.7 ? { value: randInt(0, 20) } : {})
  })

  // Design memory fuzz
  const grp = pick(GROUPS)
  const val = pick(['#123456', '  #fff ', 'Inter', '', 0, -3, 14, '18', 'bad', null])
  ops.push({ op: 'normalizeDesignValue', group: grp, value: val })
  ops.push({
    op: 'addDesignDecision',
    memory: EMPTY_MEMORY,
    text: pick(['  rule  ', '', 'keep contrast high', 'x'.repeat(405)]),
    author: pick(AUTHORS)
  })
  ops.push({ op: 'pinDesignExample', memory: EMPTY_MEMORY, nodeId: `0:${randInt(1, 20)}` })

  // Comments & shaders & pluginData fuzz
  ops.push({
    op: 'editCommentThread',
    threads: [
      { id: 'c1', text: 'a', resolved: rng() < 0.5, updatedAt: '2026-01-01T00:00:00Z' },
      { id: 'c2', text: 'b', resolved: rng() < 0.5, updatedAt: '2026-01-01T00:00:00Z' }
    ],
    threadId: pick(['c1', 'c2', 'c3']),
    now: `2026-06-${String(randInt(1, 28)).padStart(2, '0')}T00:00:00Z`,
    mode: pick(COMMENT_MODES)
  })
  ops.push({
    op: 'presetAnimates',
    preset: {
      id: `p${i}`,
      components: [
        {
          type: pick(['mesh', 'wave', 'flat', 'custom']),
          props: rng() < 0.5 ? { speed: pick([0, 1, 2]) } : { animated: rng() < 0.5 }
        }
      ]
    },
    motion: {
      mesh: { animates: false, speed: true },
      wave: { animates: true, speed: false },
      flat: { animates: false, speed: false }
    }
  })

  generatedCases.push(ops)
}

const malformedLines = ['', 'not json', '{}', '"x"'].map((s) =>
  JSON.stringify({ fn: 'runExtraScript', args: [s] })
)
const allLines = [...handCases.map(line), ...malformedLines, ...generatedCases.map(line)]
const outPath = join(import.meta.dirname, 'inputs.jsonl')
writeFileSync(outPath, `${allLines.join('\n')}\n`)
console.log(`Wrote ${allLines.length} cases (${handCases.length} hand + ${generatedCases.length} generated) to ${outPath}`)
