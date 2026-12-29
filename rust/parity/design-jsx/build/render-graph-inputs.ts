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
 *   node --import=$(sh rust/parity/node-tools.sh) rust/parity/design-jsx/build/render-graph-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'

import { isPlainObject } from 'es-toolkit/predicate'

const ROOT = new URL('../../../../', import.meta.url).pathname.replaceAll('%20', ' ')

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
  // <Span> style runs and <Paragraph> styles.
  JSON.stringify({
    tree: {
      type: 'text',
      props: { w: 200 },
      children: [
        'plain ',
        { type: 'text-span', props: { fontSize: 20, italic: true }, children: ['big'] },
        ' after'
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: [
        { type: 'text-span', props: { fontWeight: 700 }, children: ['bold ', { type: 'text-span', props: { italic: true }, children: ['and italic'] }] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: [
        { type: 'text-span', props: { href: ' https://example.com ' }, children: ['link'] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: [
        { type: 'text-paragraph', props: { list: 'ordered', level: 2 }, children: ['one'] },
        { type: 'text-paragraph', props: { list: 'unordered' }, children: ['two'] },
        { type: 'text-paragraph', props: { spacing: 8, indent: 3 }, children: ['three'] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: [{ type: 'text-paragraph', props: { list: 'ordered', level: 9 }, children: ['deep'] }]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: { type: 'text', props: {}, children: ['mixed', { type: 'text-paragraph', props: {}, children: ['gone'] }] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: { type: 'text-paragraph', props: {}, children: ['outside'] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'text',
      props: {},
      children: [{ type: 'text-span', props: { bg: '#f00' }, children: ['x'] }]
    },
    options: { deferLayout: true }
  }),
  // defineVars() collections declared in the tree itself.
  ...[
    {
      definition: {
        name: 'Theme',
        modes: [{ name: 'Mode 1', values: { space: 4, brand: '#ff0000' } }]
      }
    },
    {
      definition: {
        name: 'Theme',
        modes: [
          { name: 'Mode 1', values: { space: 4 } },
          { name: 'Dark', values: { space: 12 } }
        ]
      }
    },
    {
      definition: {
        name: 'Aliased',
        modes: [{ name: 'Mode 1', values: { base: 5, doubled: 5 } }]
      }
    }
  ].flatMap(({ definition }) => [
    JSON.stringify({
      tree: {
        type: 'frame',
        props: { w: 280, h: 100, gap: { $var: 'space', collection: definition } },
        children: []
      },
      options: { deferLayout: true }
    }),
    JSON.stringify({
      tree: {
        type: 'frame',
        props: { w: 280, h: 100, bg: { $var: 'brand', collection: definition } },
        children: []
      },
      options: { deferLayout: true }
    }),
    JSON.stringify({
      tree: {
        type: 'frame',
        props: {
          w: 280,
          h: 100,
          gap: { $var: 'space', collection: definition },
          mode: { $mode: 'Dark', collection: definition }
        },
        children: []
      },
      options: { deferLayout: true }
    })
  ]),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        gap: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 4 } }] }
        },
        rowGap: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 4 } }] }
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
        gap: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 4 } }] }
        },
        rowGap: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 8 } }] }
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
        gap: {
          $var: 'space',
          collection: {
            name: 'Mixed',
            modes: [
              { name: 'Mode 1', values: { space: 4 } },
              { name: 'Two', values: { space: true } }
            ]
          }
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
        gap: { $var: 'nope', collection: { name: 'Bad', modes: [{ name: 'Mode 1', values: { x: 'not a colour' } }] } }
      },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        gap: {
          $var: 'base',
          collection: {
            name: 'Aliased',
            modes: [{ name: 'Mode 1', values: { base: 5 } }]
          }
        }
      },
      children: []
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
  // A colour the driver's `#rrggbb` regex does not match stores NaN channels, as
  // `parseInt('', 16)` does; gate's held-out drew this once and the Rust fixture refused it.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { w: 280, h: 100, bg: { $var: 'brand', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: 'line1\nline2' }]
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { w: 280, h: 100, bg: { $var: 'brand', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: '#fff' }]
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { w: 280, h: 100, bg: { $var: 'brand', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'brand', type: 'COLOR', value: '#FF00AA' }]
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
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {
        gap: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: null, values: { space: 4 } }] }
        }
      },
      children: []
    },
    options: { deferLayout: true }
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
  // Component definitions, instances, component properties, refs, order and component sets.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        {
          type: 'component',
          props: { name: 'Card' },
          children: [{ type: 'text', props: { name: 'label', text: 'Hello' }, children: [] }]
        },
        { type: 'instance', props: { of: 'Card' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // The instance is written before the component it names: RenderOrder renders the component first.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'instance', props: { of: 'Card' }, children: [] },
        {
          type: 'component',
          props: { name: 'Card' },
          children: [{ type: 'text', props: { name: 'label', text: 'Hello' }, children: [] }]
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // ref={card} marks the component; of={card} picks it, in any written order.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'instance', props: { of: { $ref: 'card' } }, children: [] },
        {
          type: 'component',
          props: { name: 'Ref Card', ref: { $ref: 'card' } },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // A ref that is not a ref() warns on the created layer's name.
  JSON.stringify({
    tree: { type: 'frame', props: { ref: 'nope' }, children: [] },
    options: { deferLayout: true }
  }),
  // One handle marking two layers warns and keeps the first.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'frame', props: { name: 'First', ref: { $ref: 'dup' } }, children: [] },
        { type: 'frame', props: { name: 'Second', ref: { $ref: 'dup' } }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // property() binds a text layer's characters to the component's TEXT property.
  JSON.stringify({
    tree: {
      type: 'component',
      props: { name: 'Button' },
      children: [
        {
          type: 'text',
          props: { text: { $property: { name: 'Title', defaultValue: 'Hello' } } },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // property() binds a layer's visibility to a BOOLEAN property.
  JSON.stringify({
    tree: {
      type: 'component',
      props: { name: 'Toggle' },
      children: [
        {
          type: 'frame',
          props: { visible: { $property: { name: 'Show', defaultValue: true } } },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // property() in `of` makes an INSTANCE_SWAP whose default names a component.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'component', props: { name: 'Circle' }, children: [] },
        {
          type: 'component',
          props: { name: 'Holder' },
          children: [
            {
              type: 'instance',
              props: { of: { $property: { name: 'Icon', defaultValue: 'Circle' } } },
              children: []
            }
          ]
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // `overrides` gives an instance's child a prop and records it in the instance override state.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        {
          type: 'component',
          props: { name: 'Override Card' },
          children: [{ type: 'text', props: { name: 'label', text: 'Old' }, children: [] }]
        },
        {
          type: 'instance',
          props: { of: 'Override Card', overrides: { 'label:text': 'New' } },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // A component set infers VARIANT properties from its variants' names.
  JSON.stringify({
    tree: {
      type: 'component-set',
      props: { name: 'Mode' },
      children: [
        { type: 'component', props: { name: 'State=On, Size=Large' }, children: [] },
        { type: 'component', props: { name: 'State=Off, Size=Small' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // An instance of a set picks the variant its properties name.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        {
          type: 'component-set',
          props: { name: 'Toggle' },
          children: [
            { type: 'component', props: { name: 'State=On' }, children: [] },
            { type: 'component', props: { name: 'State=Off' }, children: [] }
          ]
        },
        { type: 'instance', props: { of: 'Toggle', State: 'Off' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // property() outside a component, on the wrong node, and with a wrong default.
  JSON.stringify({
    tree: {
      type: 'text',
      props: { text: { $property: { name: 'T', defaultValue: 'x' } } },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { text: { $property: { name: 'T', defaultValue: 'x' } } },
      children: []
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'component',
      props: { name: 'Bad' },
      children: [
        {
          type: 'frame',
          props: { visible: { $property: { name: 'Show', defaultValue: 'yes' } } },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // Unknown components and refs that mark none.
  JSON.stringify({
    tree: { type: 'instance', props: { of: 'Nope' }, children: [] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: { type: 'instance', props: { of: { $ref: 'missing' } }, children: [] },
    options: { deferLayout: true }
  }),
  // Malformed markers.
  JSON.stringify({
    tree: { type: 'frame', props: { ref: { $ref: 5 } }, children: [] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { bg: { $property: { name: 5, defaultValue: 'x' } } },
      children: []
    },
    options: { deferLayout: true }
  }),
  // Own-layer sticky notes: body text, author, palette colour, wide, scale, name, text presets.
  JSON.stringify({
    tree: { type: 'sticky', props: {}, children: ['Remember the milk'] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'sticky',
      props: {
        author: 'Ada',
        color: 'yellow',
        wide: true,
        scale: 1.5,
        name: 'Groceries',
        x: 40,
        y: 12,
        visible: true,
        opacity: 0.75
      },
      children: ['Eggs, bread']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'sticky',
      props: { textSize: 'large', typeface: 'scribbled', color: '#00FF00' },
      children: ['  spaced  ']
    },
    options: { deferLayout: true }
  }),
  // A colour or preset string `v.is` cannot read is dropped, not raised.
  JSON.stringify({
    tree: {
      type: 'sticky',
      props: { color: 'not a colour', textSize: 'gigantic', typeface: 'fancy', scale: -1 },
      children: ['']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { flex: 'col', gap: 12 },
      children: [
        { type: 'sticky', props: { author: 'Bo', color: 'red' }, children: ['One'] },
        { type: 'sticky', props: { name: 'Named', wide: true }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // Own-layer FigJam shapes with text: label text, kind, truncation, size, paint and text presets.
  JSON.stringify({
    tree: { type: 'shape', props: {}, children: ['Decide'] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'shape',
      props: { kind: 'diamond', truncate: true, w: 200, h: 120, rounded: 8, name: 'Ask' },
      children: ['Yes or no']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'shape',
      props: {
        kind: 'ENG_DATABASE',
        bg: 'yellow',
        fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
        stroke: '#0000ff',
        strokeWidth: 2,
        strokeAlign: 'outside',
        strokeCap: 'round',
        strokeJoin: 'bevel',
        strokeDash: [4, 2],
        dashPattern: [1, 1]
      },
      children: ['Rows']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'shape',
      props: { textSize: 'extraLarge', typeface: 'bookish', kind: 'ellipse' },
      children: ['  labelled  ']
    },
    options: { deferLayout: true }
  }),
  // A kind, paint or stroke `v.is` cannot read is dropped, not raised.
  JSON.stringify({
    tree: {
      type: 'shape',
      props: {
        kind: 'octopus',
        bg: 7,
        fills: [{ nope: true }],
        stroke: 'not a colour',
        strokeWidth: 0,
        strokeAlign: 'sideways'
      },
      children: ['']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { flex: 'row', gap: 8 },
      children: [
        { type: 'shape', props: { kind: 'square' }, children: ['A'] },
        { type: 'shape', props: { kind: 'star', w: 90 }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // Own-layer FigJam connectors: ends by name, by ref, by point; line style; warnings.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { flex: 'row' },
      children: [
        { type: 'frame', props: { name: 'A', w: 100, h: 60 }, children: [] },
        { type: 'frame', props: { name: 'B', w: 100, h: 60 }, children: [] },
        { type: 'connector', props: { from: 'A', to: 'B' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'frame', props: { name: 'Start', ref: { $ref: 'start' } }, children: [] },
        {
          type: 'connector',
          props: {
            from: { $ref: 'start' },
            to: { x: 40, y: 40 },
            line: 'straight',
            startCap: 'circle_filled',
            endCap: 'diamond_filled',
            stroke: '#ff0000',
            strokeWidth: 8,
            dashPattern: [4, 3],
            textSize: 'large'
          },
          children: ['route']
        }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { flex: 'col' },
      children: [
        { type: 'frame', props: { name: 'A' }, children: [] },
        {
          type: 'connector',
          props: { from: 'Missing', to: { $ref: 'nothing' }, fromSide: 'top', toSide: 'left' },
          children: []
        }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'frame', props: { name: 'Same' }, children: [] },
        { type: 'frame', props: { name: 'Same' }, children: [] },
        { type: 'connector', props: { from: 'Same', to: 'Same' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // An end the schema cannot read (an unknown object key) still reports that it names no layer,
  // quoting the written value as `String(value)`.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { flex: 'col' },
      children: [
        { type: 'frame', props: { name: 'A' }, children: [] },
        { type: 'connector', props: { from: 'A', to: { '$-ef': 'nothing' } }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  // A connector with no ends at all reports both as `undefined`.
  JSON.stringify({
    tree: { type: 'frame', props: {}, children: [{ type: 'connector', props: {}, children: [] }] },
    options: { deferLayout: true }
  }),
  // A scalar prop holding a plain object (a `$var` key a fuzzer broke) is refused before the
  // graph, which cannot hold an object where the field takes a number.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: { gap: { '$v r': 'missing', collection: 'Theme' } },
      children: []
    },
    options: { deferLayout: true },
    vars: [{ collection: 'Theme', name: 'space', type: 'FLOAT', value: 4 }]
  }),
  // Reka behaviours: roots, parts (slots), inputs (text properties), repeats and variants.
  JSON.stringify({
    tree: {
      type: 'Switch.Root',
      props: {},
      children: [{ type: 'Switch.Thumb', props: {}, children: [] }]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'Button.Root',
      props: { name: 'Save' },
      children: ['Save']
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'Switch.Root',
      props: {},
      children: [
        {
          type: 'Component',
          props: { name: 'State=On' },
          children: [{ type: 'Switch.Thumb', props: {}, children: [] }]
        },
        { type: 'Component', props: { name: 'State=Off' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'Tabs.Root',
      props: {},
      children: [
        { type: 'Tabs.Trigger', props: {}, children: ['One'] },
        { type: 'Tabs.Trigger', props: {}, children: ['Two'] },
        { type: 'Tabs.Content', props: {}, children: ['First panel'] },
        { type: 'Tabs.Content', props: {}, children: ['Second panel'] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'NumberField.Root',
      props: {},
      children: [
        { type: 'NumberField.Input', props: {}, children: ['0'] },
        { type: 'NumberField.Increment', props: { name: 'Up' }, children: [] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'TextField.Root',
      props: {},
      children: [{ type: 'TextField.Input', props: {}, children: ['Email'] }]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'Accordion.Root',
      props: {},
      children: [
        { type: 'Accordion.Header', props: {}, children: ['Header'] },
        { type: 'Accordion.Trigger', props: {}, children: [] },
        { type: 'Accordion.Content', props: {}, children: ['Body'] }
      ]
    },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: {
      type: 'Frame.Root',
      props: {},
      children: []
    },
    options: { deferLayout: true }
  }),
  // A group item written on its own, naming an existing component, renders an instance.
  JSON.stringify({
    tree: {
      type: 'frame',
      props: {},
      children: [
        { type: 'component', props: { name: 'Option' }, children: [] },
        {
          type: 'RadioGroup.Root',
          props: {},
          children: [{ type: 'RadioGroup.Item', props: { of: 'Option' }, children: [] }]
        }
      ]
    },
    options: { deferLayout: true }
  }),
  // A part outside its root and a root binding a missing property.
  JSON.stringify({
    tree: { type: 'Switch.Thumb', props: {}, children: [] },
    options: { deferLayout: true }
  }),
  JSON.stringify({
    tree: { type: 'Switch.Root', props: { modelValue: 'Visibility' }, children: [] },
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
