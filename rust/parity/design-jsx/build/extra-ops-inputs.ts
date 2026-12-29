/**
 * Builds the script corpus for `design-jsx-extra-ops-rs` (`extra-ops.ts`): the graph-taking
 * design-jsx exports the renderer port unblocked, each on a small graph.
 *
 * Output: `rust/parity/design-jsx/extra-ops-inputs.jsonl`.
 *
 * Run from the worktree root:
 *   node --import=$(sh rust/parity/node-tools.sh) rust/parity/design-jsx/build/extra-ops-inputs.ts
 */
import { writeFileSync } from 'node:fs'

const ROOT = new URL('../../../../', import.meta.url).pathname.replaceAll('%20', ' ')

const behaviour = (value: unknown) => [
  { pluginId: 'pairdraw', key: 'behaviour', value: JSON.stringify(value) }
]

const scripts: unknown[] = [
  // sceneNodeToJSX and selectionToJSX over a component, a frame and a text layer.
  {
    nodes: [
      { key: 'card', type: 'COMPONENT', fields: { name: 'Card' } },
      { key: 'frame', type: 'FRAME', parent: 'card', fields: { name: 'Body', width: 120 } },
      { key: 'label', type: 'TEXT', parent: 'frame', fields: { name: 'Label', text: 'Hi' } }
    ],
    op: { name: 'sceneNodeToJSX', id: 'card' }
  },
  {
    nodes: [
      { key: 'frame', type: 'FRAME', fields: { name: 'Body', width: 120 } },
      { key: 'label', type: 'TEXT', parent: 'frame', fields: { name: 'Label', text: 'Hi' } }
    ],
    op: { name: 'selectionToJSX', ids: ['0:3', '0:4'] }
  },
  {
    nodes: [{ key: 'card', type: 'COMPONENT', fields: { name: 'Card' } }],
    op: { name: 'selectionToJSX', ids: [] }
  },
  // rekaExport: a button root, and a switch whose thumb is a slot frame.
  {
    nodes: [
      {
        key: 'button',
        type: 'COMPONENT',
        fields: {
          name: 'Button',
          pluginData: behaviour({ kind: 'button', booleans: {}, texts: {}, numbers: {}, parts: {} })
        }
      }
    ],
    op: { name: 'rekaExport', id: 'button' }
  },
  {
    nodes: [
      {
        key: 'switch',
        type: 'COMPONENT',
        fields: {
          name: 'Switch',
          componentPropertyDefinitions: [
            { id: 'slot', name: 'Thumb', type: 'SLOT', defaultValue: '' }
          ],
          pluginData: behaviour({
            kind: 'switch',
            booleans: {},
            texts: {},
            numbers: {},
            parts: { thumb: 'slot' }
          })
        }
      },
      {
        key: 'thumb',
        type: 'FRAME',
        parent: 'switch',
        fields: {
          name: 'Thumb',
          componentPropertyReferences: [{ propertyId: 'slot', field: 'SLOT_CONTENT' }]
        }
      }
    ],
    op: { name: 'rekaExport', id: 'switch' }
  },
  {
    nodes: [
      {
        key: 'plain',
        type: 'COMPONENT',
        fields: { name: 'Plain' }
      }
    ],
    op: { name: 'rekaExport', id: 'plain' }
  },
  // bindProperties: a visible boolean on a frame, text on a text layer, and errors.
  {
    nodes: [
      {
        key: 'owner',
        type: 'COMPONENT',
        fields: {
          name: 'Button',
          componentPropertyDefinitions: [
            { id: 'show', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }
          ]
        }
      }
    ],
    op: {
      name: 'bindProperties',
      parent: 'owner',
      nodeType: 'FRAME',
      props: { visible: { $property: { name: 'Show', defaultValue: true } } }
    }
  },
  {
    nodes: [
      {
        key: 'owner',
        type: 'COMPONENT',
        fields: {
          name: 'Button',
          componentPropertyDefinitions: [{ id: 'value', name: 'Value', type: 'TEXT', defaultValue: '' }]
        }
      }
    ],
    op: {
      name: 'bindProperties',
      parent: 'owner',
      nodeType: 'TEXT',
      props: { text: { $property: { name: 'Value', defaultValue: 'Hello' } } }
    }
  },
  {
    nodes: [
      {
        key: 'owner',
        type: 'COMPONENT',
        fields: { name: 'Button' }
      }
    ],
    op: {
      name: 'bindProperties',
      parent: 'owner',
      nodeType: 'FRAME',
      props: { text: { $property: { name: 'Value', defaultValue: 'Hello' } } }
    }
  },
  // inferComponentSetProperties: variant names become State values and definitions.
  {
    nodes: [
      {
        key: 'set',
        type: 'COMPONENT_SET',
        fields: { name: 'Mode' },
        children: []
      },
      { key: 'on', type: 'COMPONENT', parent: 'set', fields: { name: 'State=On' } },
      { key: 'off', type: 'COMPONENT', parent: 'set', fields: { name: 'State=Off' } }
    ],
    op: { name: 'inferComponentSetProperties', id: 'set' }
  },
  // elementOverrides: a frame's width and fill, and a text layer's characters.
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'elementOverrides',
      parent: 'parent',
      nodeType: 'FRAME',
      tree: { type: 'frame', props: { w: 20, bg: '#ff0000' }, children: [] }
    }
  },
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'elementOverrides',
      parent: 'parent',
      nodeType: 'TEXT',
      tree: { type: 'text', props: { text: 'Hello', fontSize: 18 }, children: [] }
    }
  },
  // own-layer renderers create their layers.
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'renderStickyNode',
      parent: 'parent',
      tree: { type: 'sticky', props: { author: 'Ada', color: 'yellow' }, children: ['Note'] }
    }
  },
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'renderShapeNode',
      parent: 'parent',
      tree: { type: 'shape', props: { kind: 'diamond', w: 80 }, children: ['Pick'] }
    }
  },
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'renderConnectorNode',
      parent: 'parent',
      tree: { type: 'connector', props: { from: { x: 0, y: 0 }, to: { x: 10, y: 10 } }, children: ['go'] }
    }
  },
  // renderTree with the host stand-ins.
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'renderTree',
      tree: { type: 'frame', props: { name: 'Card', w: 100 }, children: ['Hi'] }
    }
  },
  // applyVariableDefinitions creates the tree's collections and variables.
  {
    nodes: [],
    op: {
      name: 'applyVariableDefinitions',
      tree: {
        type: 'frame',
        props: {
          w: {
            $var: 'space',
            collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 4 } }] }
          }
        },
        children: []
      }
    }
  },
  // renderRoots: one tree, and a fragment whose children are the roots.
  {
    nodes: [],
    op: {
      name: 'renderRoots',
      tree: { type: 'frame', props: { name: 'Card', w: 100 }, children: ['Hi'] }
    }
  },
  {
    nodes: [],
    op: {
      name: 'renderRoots',
      tree: {
        type: '',
        props: {},
        children: [
          { type: 'frame', props: { name: 'A', w: 40 }, children: [] },
          { type: 'frame', props: { name: 'B', w: 60 }, children: [] }
        ]
      }
    }
  },
  // jsxNodeFields: the fields and bindings attributes would set.
  {
    nodes: [{ key: 'parent', type: 'FRAME', fields: { name: 'Parent' } }],
    op: {
      name: 'jsxNodeFields',
      parent: 'parent',
      nodeType: 'FRAME',
      attributes: [{ name: 'w', source: 'w={120}' }]
    }
  },
  {
    nodes: [],
    op: {
      name: 'jsxNodeFields',
      nodeType: 'TEXT',
      attributes: [
        { name: 'text', source: 'text="Hello"' },
        { name: 'fontSize', source: 'fontSize={18}' }
      ]
    }
  },
  // The node type is checked before the parent is read, as the driver does.
  {
    nodes: [{ key: 'row', type: 'GROUP', fields: { name: 'Row' } }],
    op: { name: 'jsxNodeFields', parent: 'root', nodeType: 'not a type', attributes: [] }
  },
  // No parent names the page, so an empty-string parent still reads as the first page.
  {
    nodes: [{ key: 'row', type: 'GROUP', fields: { name: 'Row' } }],
    op: {
      name: 'jsxNodeFields',
      parent: '',
      nodeType: 'RECTANGLE',
      attributes: [{ name: 'w', source: 'w={10}' }]
    }
  },
  {
    nodes: [],
    op: {
      name: 'jsxNodeFields',
      nodeType: 'RECTANGLE',
      attributes: [
        { name: 'bg', source: 'bg="#FF0000"' },
        { name: 'radius', source: 'radius={8}' }
      ]
    }
  },
  // Vector paths with a plain-data bounds host.
  {
    nodes: [{ key: 'vector', type: 'VECTOR', fields: { name: 'Shape', width: 100, height: 50 } }],
    op: {
      name: 'placeVectorPaths',
      id: 'vector',
      props: { d: 'M0 0 L100 0 L100 50 Z' },
      bounds: { x: 0, y: 0, width: 100, height: 50 }
    }
  },
  {
    nodes: [{ key: 'vector', type: 'VECTOR', fields: { name: 'Shape' } }],
    op: {
      name: 'placeVectorPaths',
      id: 'vector',
      props: { paths: [{ windingRule: 'NONZERO', data: 'M0 0 L40 0 L40 20 Z' }] },
      bounds: { x: 10, y: 20, width: 80, height: 40 }
    }
  },
  {
    nodes: [{ key: 'frame', type: 'FRAME', fields: { name: 'Body', width: 10, height: 10 } }],
    op: {
      name: 'placeVectorPaths',
      id: 'frame',
      props: { d: 'M0 0 L1 0 L1 1 Z' },
      bounds: { x: 0, y: 0, width: 1, height: 1 }
    }
  },
  // A missing bounds key reads as `undefined`: the axis it would size is dropped, and the
  // network's transformed coordinates JSON writes as null.
  {
    nodes: [{ key: 'vector', type: 'VECTOR', fields: { name: 'Shape', width: 100, height: 50 } }],
    op: {
      name: 'placeVectorPaths',
      id: 'vector',
      props: { d: 'M0 0 L100 0 L100 50 Z' },
      bounds: { x: 0, Z: 0, width: 100, height: 50 }
    }
  },
  // A renamed rendered list reads as `undefined.map` in the TS driver.
  {
    nodes: [
      { key: 'old', type: 'FRAME', fields: { name: 'Card' } },
      { key: 'new', type: 'STICKY', fields: { name: 'Card' } }
    ],
    op: { name: 'reconcileRenderedLayers', existing: ['old'], ren0ered: ['new'] }
  },
  // A renamed variable key reads as `undefined` in the TS driver.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    op: { name: 'resolveForLayer', variaBle: 'space', parent: 'root' }
  },
  // Invalid winding rule: the Valibot-style error, not a graph patch error.
  {
    nodes: [{ key: 'vector', type: 'VECTOR', fields: { name: 'Shape' } }],
    op: {
      name: 'placeVectorPaths',
      id: 'vector',
      props: { paths: [{ windingRule: '{name} has {count} items', data: 'M0 0 L40 0 L40 20 Z' }] },
      bounds: { x: 10, y: 20, width: 80, height: 40 }
    }
  },
  // A renamed required key: the object schema reports the missing key, not a default value.
  {
    nodes: [{ key: 'vector', type: 'VECTOR', fields: { name: 'Shape' } }],
    op: {
      name: 'placeVectorPaths',
      id: 'vector',
      props: { paths: [{ 'winaingRule': 'NONZERO', data: 'M0 0 L40 0 L40 20 Z' }] },
      bounds: { x: 10, y: 20, width: 80, height: 40 }
    }
  },
  // A collection whose mode lost its `values` key still declares the tree; the original throws
  // `Object.keys(undefined)` while applying it.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: 'space',
          collection: {
            name: 'Theme',
            modes: [{ name: 'Mode 1', 'valu/s': { space: 7, color: '#00FF00' } }]
          }
        }
      },
      children: []
    },
    op: {
      name: 'bindVariableProp',
      parent: 'root',
      target: { w: { $var: 'space' } },
      key: 'w',
      field: 'width'
    }
  },
  // A null literal is a COLOUR value the original stores as written; the op's own miss (a
  // parent that names no node) is what the script reports.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: 'space',
          collection: {
            name: 'Theme',
            modes: [{ name: 'Mode 1', values: { space: 4, color: null } }]
          }
        }
      },
      children: []
    },
    op: { name: 'resolveForLayer', variable: 'space', parent: 'कि ٣٤' }
  },
  // A `$var` marker with no name is not a handle: the tree declares no collection, so the
  // lookup misses before the parent is read.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: null,
          collection: {
            name: 'Theme',
            modes: [{ name: 'Mode 1', values: { space: 4, color: null } }]
          }
        }
      },
      children: []
    },
    op: { name: 'resolveForLayer', variable: 'space', parent: 'कि ٣٤' }
  },
  // Reka scope primitives.
  {
    nodes: [
      { key: 'owner', type: 'COMPONENT', fields: { name: 'Switch' } },
      { key: 'frame', type: 'FRAME', parent: 'owner', fields: { name: 'Thumb' } }
    ],
    op: { name: 'bindPart', kind: 'switch', owner: 'owner', frame: 'frame', part: 'thumb' }
  },
  {
    nodes: [
      { key: 'owner', type: 'COMPONENT', fields: { name: 'Switch' } },
      { key: 'text', type: 'TEXT', parent: 'owner', fields: { name: 'Label', text: 'On' } }
    ],
    op: { name: 'bindInput', kind: 'switch', owner: 'owner', text: 'text', value: 'on', propertyName: 'State' }
  },
  {
    nodes: [{ key: 'owner', type: 'COMPONENT', fields: { name: 'Switch' } }],
    op: { name: 'finishRoot', kind: 'switch', owner: 'owner', props: { checked: true } }
  },
  // Variable internals: resolve, bind and lift scalar bindings for an applied collection.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 4, color: '#FF0000' } }] }
        }
      },
      children: []
    },
    op: { name: 'resolveForLayer', variable: 'space', parent: 'root' }
  },
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 7, color: '#00FF00' } }] }
        }
      },
      children: []
    },
    op: {
      name: 'bindVariableProp',
      parent: 'root',
      target: { w: { $var: 'space' } },
      key: 'w',
      field: 'width'
    }
  },
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: {
        w: {
          $var: 'space',
          collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: 9, color: '#0000FF' } }] }
        }
      },
      children: []
    },
    op: {
      name: 'prepareScalarBindings',
      parent: 'root',
      props: { w: { $var: 'space' }, h: 12, grid: false },
      isText: false
    }
  },
  // Reconcile: a rendered tree updates the existing layers it replaces.
  {
    nodes: [
      { key: 'old', type: 'FRAME', fields: { name: 'Card', width: 100 } },
      { key: 'oldLabel', type: 'TEXT', parent: 'old', fields: { name: 'Title', text: 'Old' } },
      { key: 'new', type: 'FRAME', fields: { name: 'Card', width: 180 } },
      { key: 'newLabel', type: 'TEXT', parent: 'new', fields: { name: 'Title', text: 'New' } }
    ],
    op: { name: 'reconcileRenderedLayers', existing: ['old'], rendered: ['new'] }
  },
  {
    nodes: [
      { key: 'old', type: 'FRAME', fields: { name: 'Card' } },
      { key: 'new', type: 'STICKY', fields: { name: 'Card' } }
    ],
    op: { name: 'reconcileRenderedLayers', existing: ['old'], rendered: ['new'] }
  },
  {
    nodes: [
      { key: 'old', type: 'FRAME', fields: { name: 'A' } },
      { key: 'new', type: 'FRAME', fields: { name: 'A' } },
      { key: 'extra', type: 'FRAME', fields: { name: 'B' } }
    ],
    op: { name: 'reconcileRenderedLayers', existing: ['old'], rendered: ['new', 'extra'] }
  },
  // Selection with layer ids, with and without declarations.
  {
    nodes: [
      { key: 'frame', type: 'FRAME', fields: { name: 'Body', width: 120 } },
      { key: 'label', type: 'TEXT', parent: 'frame', fields: { name: 'Label', text: 'Hi' } }
    ],
    op: { name: 'selectionToJSXWithLayers', ids: ['0:3', '0:4'] }
  },
  {
    nodes: [
      { key: 'frame', type: 'FRAME', fields: { name: 'Body', width: 120 } },
      { key: 'label', type: 'TEXT', parent: 'frame', fields: { name: 'Label', text: 'Hi' } }
    ],
    op: { name: 'selectionToJSXWithLayers', ids: ['0:3'], declarations: false }
  },
  // Export printers: a sticky, a shape and a connector own their props; a text keeps content.
  {
    nodes: [
      { key: 'sticky', type: 'STICKY', fields: { name: 'Note', x: 10, y: 20 } }
    ],
    op: { name: 'sceneNodeAttributes', id: 'sticky' }
  },
  {
    nodes: [
      { key: 'shape', type: 'SHAPE_WITH_TEXT', fields: { name: 'Diamond', width: 80, height: 40 } }
    ],
    op: { name: 'designJSXElement', id: 'shape' }
  },
  {
    nodes: [
      { key: 'from', type: 'FRAME', fields: { name: 'A' } },
      { key: 'to', type: 'FRAME', fields: { name: 'B' } },
      { key: 'line', type: 'CONNECTOR', fields: { name: 'Line' } }
    ],
    op: { name: 'sceneNodeAttributes', id: 'line' }
  },
  {
    nodes: [
      { key: 'label', type: 'TEXT', fields: { name: 'Label', text: 'Hello' } }
    ],
    op: { name: 'designJSXElement', id: 'label' }
  },
  {
    nodes: [
      { key: 'frame', type: 'FRAME', fields: { name: 'Body', width: 120 } },
      { key: 'label', type: 'TEXT', parent: 'frame', fields: { name: 'Label', text: 'Hi' } }
    ],
    op: { name: 'designJSXElement', id: 'frame' }
  },
  // An unknown field leaves `nodeType`'s first code unit outside the ASCII letter check.
  {
    nodes: [{ key: 'a b', type: 'FRAME' }],
    op: {
      name: 'jsxNodeFields',
      parent: 'a b',
      nodeType: 'straße',
      attributes: [{ name: 'w', source: 'w={63}' }]
    }
  },
  // A connector's authored children are not rendered; its invalid child end must not warn.
  {
    nodes: [],
    op: {
      name: 'renderTree',
      tree: {
        type: 'connector',
        props: { from: { x: 0, y: 5 }, to: { x: 39, y: 47 } },
        children: [
          { type: 'shape', props: { kind: 'diamond', w: 81 }, children: [] },
          {
            type: 'connector',
            props: { from: { x: 7, y: 7 }, to: { x: 31, y: null } },
            children: []
          }
        ]
      }
    }
  },
  // A target whose handle survives the op keeps the handle's canonical JSON, not the `$var`
  // spelling the seam carries; the op's key names no prop, so nothing binds.
  {
    nodes: [{ key: 'root', type: 'FRAME', fields: { name: 'Root' } }],
    variables: {
      type: 'frame',
      props: { w: 10 },
      collection: {
        name: 'Theme',
        modes: [{ name: 'Mode 1', values: { space: 7, color: '#00FF00' } }]
      },
      children: []
    },
    op: {
      name: 'bindVariableProp',
      parent: 'root',
      key: 'src/a/b.ts',
      field: 'width',
      target: { w: { $var: 'space' } }
    }
  },
  // An absent `propertyName` is `undefined` in the original; its encoder writes `$undefined`.
  {
    nodes: [
      { key: 'owner', type: 'COMPONENT', fields: { name: 'Switch' } },
      { key: 'text', type: 'TEXT', parent: 'owner', fields: { name: 'Label', text: 'On' } }
    ],
    op: { name: 'bindInput', kind: 'switch', owner: 'owner', text: 'text', value: 'on' }
  },
  // Invalid scripts.
  {},
  { op: {} },
  { nodes: [{ key: 1, type: 'FRAME' }], op: { name: 'sceneNodeToJSX', id: 'x' } },
  { op: { name: 'nope' } }
]


// ---- seeded cases ---------------------------------------------------------------------------

const mulberry32 = (seed: number) => () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}

const random = mulberry32(20261212)
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]!
const between = (min: number, max: number) => min + Math.floor(random() * (max - min + 1))

const NAMES = ['Card', 'Body', 'Label', 'Button', 'Thumb', 'Row', 'Group', 'Note'] as const
const COLORS = [
  { r: 1, g: 0, b: 0, a: 1 },
  { r: 0, g: 0.5, b: 1, a: 1 },
  { r: 0.2, g: 0.8, b: 0.3, a: 0.5 }
] as const

const randomDefinition = () =>
  pick([
    { id: 'show', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' },
    { id: 'label', name: 'Label', type: 'TEXT', defaultValue: 'Hi' },
    { id: 'size', name: 'Size', type: 'NUMBER', defaultValue: '12' },
    { id: 'thumb', name: 'Thumb', type: 'SLOT', defaultValue: '' }
  ] as const)

const randomBehaviour = () =>
  pick([
    { kind: 'button', booleans: {}, texts: {}, numbers: {}, parts: {} },
    { kind: 'switch', booleans: {}, texts: {}, numbers: {}, parts: {} },
    { kind: 'checkbox', booleans: { checked: 'show' }, texts: {}, numbers: {}, parts: {} },
    { kind: 'slider', booleans: {}, texts: {}, numbers: { value: 'size' }, parts: {} },
    { kind: 'tabs', booleans: {}, texts: {}, numbers: {}, parts: {} }
  ] as const)

interface SeededNode {
  key: string
  type: string
  parent?: string
  fields: Record<string, unknown>
}

const randomSetup = (kind: 'component' | 'set' | 'plain' | 'text'): SeededNode[] => {
  const nodes: SeededNode[] = []
  const push = (node: SeededNode) => {
    nodes.push(node)
    return node.key
  }
  if (kind === 'component') {
    const definitions = random() < 0.7 ? [randomDefinition()] : []
    const hasBehaviour = random() < 0.55
    const root = push({
      key: 'root',
      type: 'COMPONENT',
      fields: {
        name: pick(NAMES),
        width: between(10, 200),
        height: between(10, 200),
        visible: random() < 0.8,
        componentPropertyDefinitions: definitions,
        ...(hasBehaviour ? { pluginData: behaviour(randomBehaviour()) } : {})
      }
    })
    if (random() < 0.6) {
      const definition = definitions[0]
      push({
        key: 'child',
        type: pick(['FRAME', 'TEXT'] as const),
        parent: root,
        fields: {
          name: pick(NAMES),
          ...(definition
            ? { componentPropertyReferences: [{ propertyId: definition.id, field: 'SLOT_CONTENT' }] }
            : {})
        }
      })
    }
    return nodes
  }
  if (kind === 'set') {
    const root = push({
      key: 'set',
      type: 'COMPONENT_SET',
      fields: { name: pick(NAMES), width: between(10, 200) }
    })
    const properties = pick([
      ['State'],
      ['State', 'Size'],
      ['Type']
    ] as const)
    for (const property of properties) {
      const count = between(2, 3)
      for (let index = 0; index < count; index++) {
        const value = property === 'Size' ? ['Small', 'Medium', 'Large'][index]! : ['On', 'Off'][index % 2]!
        push({
          key: `${property}-${index}`,
          type: 'COMPONENT',
          parent: root,
          fields: { name: `${property}=${value}` }
        })
      }
    }
    return nodes
  }
  if (kind === 'text') {
    push({
      key: 'root',
      type: 'FRAME',
      fields: { name: pick(NAMES), width: between(10, 200), height: between(10, 200) }
    })
    push({
      key: 'label',
      type: 'TEXT',
      parent: 'root',
      fields: { name: pick(NAMES), text: pick(['Hi', 'Hello', 'A longer label'] as const) }
    })
    return nodes
  }
  push({
    key: 'root',
    type: pick(['FRAME', 'GROUP', 'RECTANGLE', 'STICKY'] as const),
    fields: {
      name: pick(NAMES),
      width: between(10, 200),
      height: between(10, 200),
      visible: random() < 0.5
    }
  })
  return nodes
}

const randomTree = (depth = 0): Record<string, unknown> => {
  const kind = pick(['frame', 'text', 'sticky', 'shape', 'connector'] as const)
  const children = depth > 0 ? [] : Array.from({ length: between(0, 2) }, () => randomTree(depth + 1))
  if (kind === 'text')
    return { type: 'text', props: { text: pick(['Hi', 'Hello', 'Wrap me'] as const), fontSize: between(8, 32) }, children }
  if (kind === 'sticky')
    return { type: 'sticky', props: { author: pick(['Ada', 'Bo'] as const), color: pick(['yellow', 'blue'] as const) }, children }
  if (kind === 'shape')
    return { type: 'shape', props: { kind: pick(['diamond', 'triangle', 'star'] as const), w: between(20, 120) }, children }
  if (kind === 'connector')
    return { type: 'connector', props: { from: { x: between(0, 10), y: between(0, 10) }, to: { x: between(20, 50), y: between(20, 50) } }, children }
  return { type: 'frame', props: { name: pick(NAMES), w: between(20, 200), h: between(20, 200), bg: pick(COLORS) }, children }
}

const randomSeeded = (): unknown[] => {
  const cases: unknown[] = []
  for (let index = 0; index < 240; index++) {
    const op = pick([
      'sceneNodeToJSX',
      'selectionToJSX',
      'rekaExport',
      'bindProperties',
      'inferComponentSetProperties',
      'elementOverrides',
      'applyVariableDefinitions',
      'renderStickyNode',
      'renderShapeNode',
      'renderConnectorNode',
      'renderTree',
      'renderRoots',
      'jsxNodeFields',
      'sceneNodeAttributes',
      'designJSXElement',
      'selectionToJSXWithLayers'
    ] as const)
    switch (op) {
      case 'sceneNodeToJSX': {
        const nodes = randomSetup(pick(['component', 'text', 'plain'] as const))
        cases.push({ nodes, op: { name: op, id: nodes[0]!.key } })
        break
      }
      case 'selectionToJSX': {
        const nodes = randomSetup(pick(['component', 'text', 'plain'] as const))
        const ids = nodes.map((_, at) => `0:${3 + at}`)
        cases.push({ nodes, op: { name: op, ids: ids.slice(0, between(1, ids.length)) } })
        break
      }
      case 'rekaExport': {
        const nodes = randomSetup(pick(['component', 'plain'] as const))
        cases.push({ nodes, op: { name: op, id: nodes[0]!.key } })
        break
      }
      case 'bindProperties': {
        const nodes = randomSetup('component')
        const nodeType = pick(['FRAME', 'TEXT', 'INSTANCE'] as const)
        const props = pick([
          { visible: { $property: { name: 'Show', defaultValue: true } } },
          { text: { $property: { name: 'Label', defaultValue: 'Hi' } } },
          { width: { $property: { name: 'Size', defaultValue: 10 } } },
          { fills: [{ type: 'SOLID', color: pick(COLORS), opacity: 1, visible: true }] },
          { text: 'Plain text' }
        ] as const)
        cases.push({
          nodes,
          op: { name: op, parent: nodes[0]!.key, nodeType, props }
        })
        break
      }
      case 'inferComponentSetProperties': {
        const nodes = randomSetup('set')
        cases.push({ nodes, op: { name: op, id: nodes[0]!.key } })
        break
      }
      case 'elementOverrides': {
        const nodes = randomSetup('plain')
        const nodeType = pick(['FRAME', 'TEXT', 'RECTANGLE'] as const)
        const tree =
          nodeType === 'TEXT'
            ? { type: 'text', props: { text: pick(['Hi', 'Hello'] as const), fontSize: between(8, 32) }, children: [] }
            : { type: 'frame', props: { w: between(20, 200), h: between(20, 200), bg: pick(COLORS) }, children: [] }
        cases.push({ nodes, op: { name: op, parent: nodes[0]!.key, nodeType, tree } })
        break
      }
      case 'applyVariableDefinitions': {
        const tree = {
          type: 'frame',
          props: {
            w: {
              $var: 'space',
              collection: { name: 'Theme', modes: [{ name: 'Mode 1', values: { space: between(1, 20) } }] }
            }
          },
          children: []
        }
        cases.push({ nodes: [], op: { name: op, tree } })
        break
      }
      case 'renderStickyNode':
      case 'renderShapeNode':
      case 'renderConnectorNode': {
        const nodes = randomSetup('plain')
        const tree = randomTree()
        cases.push({ nodes, op: { name: op, parent: nodes[0]!.key, tree } })
        break
      }
      case 'renderTree': {
        cases.push({ nodes: [], op: { name: op, tree: randomTree() } })
        break
      }
      case 'selectionToJSXWithLayers': {
        const nodes = randomSetup(pick(['component', 'text', 'plain'] as const))
        const ids = nodes.map((_, at) => `0:${3 + at}`).slice(0, between(1, nodes.length))
        cases.push({ nodes, op: { name: op, ids, declarations: random() < 0.5 } })
        break
      }
      case 'sceneNodeAttributes':
      case 'designJSXElement': {
        const nodes = randomSetup(pick(['component', 'text', 'plain'] as const))
        cases.push({ nodes, op: { name: op, id: nodes[0]!.key } })
        break
      }
      case 'jsxNodeFields': {
        const nodes = randomSetup('plain')
        const nodeType = pick(['FRAME', 'TEXT', 'RECTANGLE'] as const)
        const attributes = [
          { name: 'w', source: `w={${between(20, 200)}}` },
          ...(nodeType === 'TEXT' ? [{ name: 'text', source: `text="${pick(['Hi', 'Hello'])}"` }] : []),
          ...(random() < 0.5 ? [{ name: 'visible', source: `visible={${random() < 0.5}}` }] : [])
        ]
        cases.push({ nodes, op: { name: op, parent: nodes[0]!.key, nodeType, attributes } })
        break
      }
      case 'renderRoots': {
        const tree = {
          type: 'frame',
          props: { name: pick(NAMES), w: between(20, 200), h: between(20, 200) },
          children: []
        }
        cases.push({ nodes: [], op: { name: op, tree } })
        break
      }
    }
  }
  return cases
}

// Lone surrogates: a JS string holds them, so the print keeps them raw and JSON escapes them.
scripts.push(
  {
    nodes: [{ key: 'text', type: 'TEXT', fields: { name: 'Label', text: 'a\uD800b' } }],
    op: { name: 'sceneNodeToJSX', id: '0:3' }
  },
  {
    nodes: [{ key: 'text', type: 'TEXT', fields: { name: 'Label', text: 'ok \uDC00 end' } }],
    op: { name: 'sceneNodeAttributes', id: '0:3' }
  },
  {
    nodes: [{ key: 'text', type: 'TEXT', fields: { name: 'Label', text: 'end \uD800' } }],
    op: { name: 'designJSXElement', id: '0:3' }
  },
  {
    nodes: [{ key: 'box', type: 'RECTANGLE', fields: { name: 'x\uD800y' } }],
    op: { name: 'sceneNodeToJSX', id: '0:3' }
  },
  {
    nodes: [
      { key: 'note', type: 'STICKY', fields: { name: 'Note' } },
      { key: 'body', type: 'TEXT', parent: 'note', fields: { name: 'Note text', text: 'sticky \uD800 body' } }
    ],
    op: { name: 'sceneNodeToJSX', id: '0:3' }
  },
  {
    nodes: [
      { key: 'note', type: 'STICKY', fields: { name: 'Note' } },
      { key: 'body', type: 'TEXT', parent: 'note', fields: { name: 'Note text', text: 'sticky \uDC00 body' } }
    ],
    op: { name: 'designJSXElement', id: '0:3' }
  }
)

// A paint with no helper prints its fields in the order the paint holds them.
scripts.push(
  {
    nodes: [
      {
        key: 'pic',
        type: 'RECTANGLE',
        fields: {
          name: 'Pic',
          fills: [
            {
              visible: true,
              type: 'IMAGE',
              opacity: 1,
              imageHash: 'abc',
              imageScaleMode: 'FILL',
              color: { r: 1, g: 0, b: 0, a: 1 }
            }
          ]
        }
      }
    ],
    op: { name: 'sceneNodeToJSX', id: '0:3' }
  },
  {
    nodes: [
      {
        key: 'dot',
        type: 'RECTANGLE',
        fields: {
          name: 'Dot',
          fills: [
            {
              type: 'PATTERN',
              visible: true,
              opacity: 1,
              color: { r: 0, g: 1, b: 0, a: 1 },
              patternTileType: 'HEXAGONS',
              spacing: 8,
              scale: 1
            }
          ]
        }
      }
    ],
    op: { name: 'sceneNodeAttributes', id: '0:3' }
  }
)

scripts.push(...randomSeeded())

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runExtraOpsScript', args: [JSON.stringify(script)] })
)
const out = `${ROOT}/rust/parity/design-jsx/extra-ops-inputs.jsonl`
writeFileSync(out, lines.join('\n') + '\n')
console.log(`${out}: ${lines.length}`)
