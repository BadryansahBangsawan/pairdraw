/**
 * Builds the script corpus for `design-jsx-render-graph-rs` (`render-graph.ts`): the trees the
 * render driver recorded from the JSX corpus, kept where the Rust renderer covers the element
 * path, plus hand scripts for each shared branch and error.
 *
 * Sources: `rust/design-jsx-render-rs/cases.jsonl` (`runRenderScript` successes), filtered to the
 * element types and props the Rust port covers (see `renderer.rs`'s module comment). Features the
 * Rust port lists rather than fakes (Icon/svg/Instance/Sticky/Shape/Connector/Reka/ComponentSet,
 * variables, `<Span>`/`<Paragraph>`, vector paths) are not in this corpus.
 *
 * Output: `rust/parity/design-jsx/render-graph-inputs.jsonl`, one
 * `{"fn":"runRenderGraphScript","args":[script]}` per line.
 *
 * Run from the worktree root:
 *   node --import=$(sh rust/parity/node-tools.sh) rust/parity/design-jsx/build-render-graph-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'

import { isPlainObject } from 'es-toolkit/predicate'

const ROOT = new URL('../../../', import.meta.url).pathname.replaceAll('%20', ' ')

const SUPPORTED: Record<string, true> = {
  '': true,
  frame: true,
  text: true,
  rectangle: true,
  ellipse: true,
  line: true,
  star: true,
  polygon: true,
  group: true,
  section: true,
  component: true,
  div: true,
  main: true,
  header: true,
  footer: true,
  nav: true,
  article: true,
  aside: true,
  span: true,
  p: true,
  h1: true,
  h2: true,
  h3: true,
  h4: true,
  h5: true,
  h6: true
}

const REFUSED_PROPS: Record<string, true> = {
  mode: true,
  bind: true,
  properties: true,
  overrides: true,
  component: true,
  componentId: true,
  of: true,
  ref: true,
  d: true,
  paths: true
}

const EFFECT_TYPES: Record<string, true> = {
  DROP_SHADOW: true,
  INNER_SHADOW: true,
  LAYER_BLUR: true,
  BACKGROUND_BLUR: true,
  FOREGROUND_BLUR: true,
  NOISE: true,
  TEXTURE: true
}

/** An effect object where a paint goes: the JSX corpus's own invalid-input cases. */
function effectValue(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(effectValue)
  if (!isPlainObject(value)) return false
  if (typeof value.type === 'string' && value.type in EFFECT_TYPES) return true
  return Object.values(value).some(effectValue)
}

/** A handle or component property the JSON boundary would flatten, and Rust does not take yet. */
function refusedValue(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(refusedValue)
  if (!isPlainObject(value)) return false
  const keys = Object.keys(value)
  if (keys.includes('defaultValue') || keys.includes('modes')) return true
  // `designVar('Name')` keeps its symbol key off JSON, leaving `{name}`; a layer prop is never
  // such an object.
  if (keys.length === 1 && keys[0] === 'name') return true
  if (keys.includes('name') && keys.includes('collection')) return true
  return Object.values(value).some(refusedValue)
}

function supported(tree: unknown): boolean {
  if (!isPlainObject(tree)) return false
  const type = tree.type
  if (typeof type !== 'string' || !(type in SUPPORTED)) return false
  const props = isPlainObject(tree.props) ? tree.props : {}
  if (Object.keys(props).some((key) => key in REFUSED_PROPS)) return false
  if (Object.values(props).some(refusedValue) || Object.values(props).some(effectValue)) return false
  if (!Array.isArray(tree.children)) return false
  for (const child of tree.children) {
    if (typeof child === 'string') {
      if (type === 'component') return false
      continue
    }
    if (!isPlainObject(child)) return false
    if (child.type === 'text-span' || child.type === 'text-paragraph') return false
    if (!supported(child)) return false
  }
  return true
}

const cases = readFileSync(`${ROOT}/rust/design-jsx-render-rs/cases.jsonl`, 'utf8')
  .split('\n')
  .filter((line) => line.trim() !== '')
  .map((line) => JSON.parse(line) as { fn: string; ok?: string })

const trees: string[] = []
const seen = new Set<string>()
for (const line of cases) {
  if (line.fn !== 'runRenderScript' || typeof line.ok !== 'string') continue
  const reply = JSON.parse(line.ok) as { ok?: { tree?: unknown } }
  const tree = reply.ok?.tree
  if (!tree || !supported(tree)) continue
  const text = JSON.stringify(tree)
  if (seen.has(text)) continue
  seen.add(text)
  trees.push(text)
}

const hand = [
  // Errors both sides share.
  JSON.stringify({ tree: { type: 'nope', props: {}, children: [] }, options: { deferLayout: true } }),
  JSON.stringify({ tree: { type: 'text-span', props: {}, children: [] }, options: { deferLayout: true } }),
  JSON.stringify({
    tree: { type: 'text', props: {}, children: [{ type: 'rectangle', props: {}, children: [] }] },
    options: { deferLayout: true }
  }),
  JSON.stringify({ tree: { type: '', props: {}, children: [] }, options: { deferLayout: true } }),
  JSON.stringify({
    tree: { type: 'frame', props: { d: 'M0 0 L1 1' }, children: [] },
    options: { deferLayout: true }
  }),
  // The layout host: called without deferLayout, and not called with it.
  JSON.stringify({ tree: { type: 'frame', props: { w: 10 }, children: [] }, options: {} }),
  JSON.stringify({ tree: { type: 'frame', props: { w: 10 }, children: [] } }),
  // Root positions and options.
  JSON.stringify({
    tree: { type: 'frame', props: { name: 'At' }, children: [] },
    options: { deferLayout: true, x: 12, y: -3 }
  }),
  JSON.stringify({
    tree: {
      type: '',
      props: {},
      children: [
        { type: 'frame', props: { name: 'A' }, children: [] },
        { type: 'frame', props: { name: 'B' }, children: [] }
      ]
    },
    options: { deferLayout: true, positions: [{ x: 5 }, { y: 7.5 }] }
  }),
  // Structural text.
  JSON.stringify({
    tree: { type: 'text', props: { characters: 'from props' }, children: [] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: ['  line one  ', 'line two ', { type: 'span', props: {}, children: ['x'] }]
    },
    options: { deferLayout: true }
  }),
  // Variable binding through designVar()/`$var` markers, with the document's variables seeded.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { w: 280, h: 100, gap: { $var: 'space', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [
      { collection: 'Theme', name: 'space', type: 'FLOAT', value: 4 },
      { collection: 'Theme', name: 'brand', type: 'COLOR', value: '#ff0000' }
    ]
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { w: 280, h: 100, bg: { $var: 'brand', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: '#ff0000' }]
  }),
  JSON.stringify({
    tree: { type: 'frame', props: { w: { $var: 'space', collection: 'Theme' } }, children: [] },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'space', type: 'FLOAT', value: 4 }]
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: { color: { $var: 'brand', collection: 'Theme' } },
      children: ['branded']
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: '#00ff00' }]
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { gap: { $var: 'brand', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: '#ff0000' }]
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { gap: { $var: 'missing', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'space', type: 'FLOAT', value: 4 }]
  }),
  // Paint shapes the graph's strict patch decoder refuses, refused at the seam on both sides.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        fills: [
          {
            type: 'bom',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 1,
            visible: true
          }
        ]
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        fills: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1, '-': 1 },
            opacity: 1,
            visible: true
          }
        ]
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { bg: { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, radius: 8 } },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        bg: {
          type: 'GRADIENT_LINEAR',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          gradientStops: [{ color: { r: 1, g: 1, b: 1, a: 1, '-': 1 }, position: 0 }],
          gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
        }
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        fills: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: '1',
            visible: true
          }
        ]
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        fills: [
          {
            type: 'IMAGE',
            color: { r: 0, g: 0, b: 0, a: 0 },
            opacity: 1,
            visible: true,
            imageHash: 'abc',
            imageScaleMode: 'FILL',
            filters: { exposure: 1, nope: 2 }
          }
        ]
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        fills: [
          {
            type: 'IMAGE',
            color: { r: 0, g: 0, b: 0, a: 0 },
            opacity: 1,
            visible: true,
            imageHash: '9f253fdcb83e2f24fa5934fcc482b87edd90537e',
            imageScaleMode: 'FILL',
            shader: { image: '9f253fdcb83e2f24fa5934fcc482b87edd90537e', preset: { components: [{ type: 'Aurora' }] } }
          }
        ]
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        bg: {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 0 },
          opacity: 1,
          visible: true,
          imageHash: 'abc',
          imageScaleMode: 'FéLL'
        }
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  // Invalid scripts.
  '',
  '{}',
  '{"tree": 1}',
  '{"tree": {"type": 1, "props": {}, "children": []}}',
  '{"tree": {"type": "frame", "props": {}, "children": [1]}}'
]

const lines = [
  ...trees.map((tree) =>
    JSON.stringify({
      fn: 'runRenderGraphScript',
      args: [JSON.stringify({ tree: JSON.parse(tree), options: { deferLayout: true } })]
    })
  ),
  ...hand.map((script) => JSON.stringify({ fn: 'runRenderGraphScript', args: [script] }))
]

const out = `${ROOT}/rust/parity/design-jsx/render-graph-inputs.jsonl`
writeFileSync(out, lines.join('\n') + '\n')
console.log(`${out}: ${lines.length} (${trees.length} trees from the render corpus)`)
