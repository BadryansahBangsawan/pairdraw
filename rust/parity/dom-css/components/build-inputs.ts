/**
 * Inputs for the `export/components` helpers driver (`../components.ts`): placement
 * declarations, placed layers, text layers, slug labels, tab parts and active triggers.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

type Style = Record<string, string>
const element = (
  key: string,
  name: string,
  base: Style = {},
  children: unknown[] = [],
  rules: unknown[] = []
) => ({ key, name, base, children, rules })

const TREE = element('root', 'Tabs', { display: 'flex', width: '100px', color: 'red' }, [
  element('list', 'List', { display: 'flex', gap: '4px' }, [
    element('t1', 'Tab one', { color: 'red', padding: '4px' }, ['One']),
    element('t2', 'Tab two', { color: 'blue', padding: '8px' }, ['Two']),
    element('t3', 'Tab three', { color: 'green' }, ['Three'])
  ]),
  element('panels', 'Panels', {}, [
    element('p1', 'Panel one', { margin: '0' }, ['First']),
    element('p2', 'Panel two', {}, ['Second'])
  ])
])

const PLACED = element('x', 'Button', { position: 'absolute', left: '4px', color: 'red', width: '10px' }, ['Go'], [
  { conditions: [{ type: 'state', value: 'open' }], style: { display: 'none', left: '8px', top: '2px', color: 'blue' } },
  { conditions: [], pseudo: 'placeholder', style: { color: 'gray' } }
])

const ACTIVE = element('tabs', 'Tabs', {}, [
  element('list', 'List', {}, [
    element('t1', 'Tab', { color: 'red', fontSize: '12px', left: '0px' }, ['A']),
    element('t2', 'Tab', { color: 'blue', fontSize: '14px', left: '10px' }, ['B']),
    element('t3', 'Tab', { color: 'green' }, ['C'])
  ])
])

const rows: unknown[] = [
  { op: 'isPlacement', property: 'position' },
  { op: 'isPlacement', property: 'margin' },
  { op: 'isPlacement', property: 'margin-top' },
  { op: 'isPlacement', property: 'max-width' },
  { op: 'isPlacement', property: 'flex-grow' },
  { op: 'isPlacement', property: 'flex-flow' },
  { op: 'isPlacement', property: 'grid-column' },
  { op: 'isPlacement', property: 'grid-column-start' },
  { op: 'isPlacement', property: 'transform-origin' },
  { op: 'isPlacement', property: 'color' },
  { op: 'isPlacement', property: 'display' },
  { op: 'isPlacement', property: 'min-height' },
  { op: 'isPlacement', property: 'align-self' },
  { op: 'isPlacement', property: 'border-radius' },
  { op: 'placementOnly', element: PLACED },
  { op: 'placementOnly', element: TREE },
  { op: 'textOf', node: 'hello' },
  { op: 'textOf', node: element('n', 'N', {}, ['a', element('m', 'M', {}, ['b']), 'c']) },
  { op: 'textOf', node: element('n', 'N', {}, []) },
  { op: 'slugValues', labels: ['Account settings', 'Billing', 'billing', ''] },
  { op: 'slugValues', labels: [] },
  { op: 'slugValues', labels: ['A/B', 'A B', 'aB'] },
  { op: 'tabParts', element: TREE, parts: [['list', 'list'], ['panels', 'panels']] },
  { op: 'tabParts', element: TREE, parts: [['list', 'list'], ['panels', 'panels']], variantOptions: ['x', 'y', 'z'] },
  { op: 'tabParts', element: TREE, parts: [] },
  { op: 'tabParts', element: TREE, parts: [['panels', 'panels']] },
  {
    op: 'activeTriggers',
    element: ACTIVE,
    repeated: [
      ['t1', { part: 'trigger', value: 'a' }],
      ['t2', { part: 'trigger', value: 'b' }]
    ]
  },
  {
    op: 'activeTriggers',
    element: ACTIVE,
    repeated: [
      ['t1', { part: 'trigger', value: 'a' }],
      ['t3', { part: 'trigger', value: 'b' }]
    ]
  },
  { op: 'activeTriggers', element: ACTIVE, repeated: [['t1', { part: 'trigger', value: 'a' }]] }
]

const node = (type: string, overrides: Style) => ({ op: 'createNode', type, parent: '0:2', overrides })
rows.push(
  {
    op: 'graph',
    script: [
      node('RECTANGLE', { width: 10, height: 10 }),
      node('RECTANGLE', { width: 10, height: 10 }),
      { op: 'drawsAsMain', instance: '0:3', main: '0:4' }
    ]
  },
  {
    op: 'graph',
    script: [
      node('RECTANGLE', { width: 10, height: 10, fills: [] }),
      node('RECTANGLE', { width: 10, height: 10, opacity: 0.5 }),
      { op: 'drawsAsMain', instance: '0:3', main: '0:4' }
    ]
  },
  {
    op: 'graph',
    script: [
      node('FRAME', { width: 20, height: 20 }),
      { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { width: 4, height: 4 } },
      node('FRAME', { width: 20, height: 20 }),
      { op: 'createNode', type: 'RECTANGLE', parent: '0:4', overrides: { width: 4, height: 4 } },
      { op: 'drawsAsMain', instance: '0:3', main: '0:4' }
    ]
  },
  {
    op: 'graph',
    script: [
      node('TEXT', { width: 10, height: 10, text: 'a' }),
      { op: 'createNode', type: 'TEXT', parent: '0:2', overrides: { width: 10, height: 10, text: 'a' } },
      { op: 'drawsAsMain', instance: '0:3', main: '0:4' }
    ]
  },
  { op: 'graph', script: [{ op: 'drawsAsMain', instance: '0:3', main: '0:4' }] }
)

const setNode = (definitions: unknown[], references: unknown[], extra: Style = {}) => ({
  op: 'createNode',
  type: 'COMPONENT',
  parent: '0:2',
  overrides: {
    name: 'Control',
    width: 100,
    height: 50,
    componentPropertyDefinitions: definitions,
    componentPropertyReferences: references,
    ...extra
  }
})
const definition = (id: string, name: string, type: string, defaultValue: string) => ({
  id,
  name,
  type,
  defaultValue,
  preferredValues: [],
  variantOptions: []
})
rows.push(
  {
    op: 'graph',
    script: [
      setNode([definition('t1', 'Label', 'TEXT', 'Hello')], [{ field: 'TEXT', propertyId: 't1' }]),
      { op: 'textProps', set: '0:3', elements: [''], taken: [] }
    ]
  },
  {
    op: 'graph',
    script: [
      setNode(
        [definition('t1', 'Label', 'TEXT', 'Hello'), definition('t2', 'Label', 'TEXT', 'Other')],
        [{ field: 'TEXT', propertyId: 't1' }]
      ),
      { op: 'textProps', set: '0:3', elements: [''], taken: [] }
    ]
  },
  {
    op: 'graph',
    script: [
      setNode([definition('t1', 'Label', 'TEXT', 'Hello')], [{ field: 'TEXT', propertyId: 't1' }]),
      { op: 'textProps', set: '0:3', elements: [''], taken: [], input: 't1' }
    ]
  },
  {
    op: 'graph',
    script: [
      setNode(
        [definition('b1', 'Shown', 'BOOLEAN', 'true'), definition('b2', 'Shown', 'BOOLEAN', 'false')],
        [{ field: 'VISIBLE', propertyId: 'b1' }]
      ),
      { op: 'booleanProps', set: '0:3', elements: [''], taken: [] }
    ]
  },
  {
    op: 'graph',
    script: [
      setNode([definition('s1', 'Content', 'SLOT', '')], [{ field: 'SLOT_CONTENT', propertyId: 's1' }]),
      { op: 'slotProps', set: '0:3', elements: [''], taken: [], parts: [] }
    ]
  },
  {
    op: 'graph',
    script: [
      setNode([definition('s1', 'Content', 'SLOT', '')], [{ field: 'SLOT_CONTENT', propertyId: 's1' }]),
      { op: 'slotProps', set: '0:3', elements: [''], taken: [], parts: [['', 'root']] }
    ]
  },
  { op: 'graph', script: [{ op: 'textProps', set: '0:3', elements: [''], taken: [] }] }
)

const FIELD = element('root', 'Field', {}, [
  element('label', 'Label', { display: 'none', color: 'blue' }, ['Name']),
  element('input', 'Input', { color: 'red', 'font-size': '12px' }, ['text'], [
    { conditions: [{ type: 'filled' }], style: { color: 'green', display: 'block' } }
  ]),
  element('other', 'Other', { color: 'gray', display: 'none' })
])
rows.push(
  { op: 'inputValue', kind: 'textField' },
  { op: 'inputValue', kind: 'textarea' },
  { op: 'inputValue', kind: 'numberField' },
  { op: 'inputValue', kind: 'button' },
  { op: 'rangeModel', kind: 'slider', behaviour: { numbers: { value: { min: 1, max: 9, step: 2, default: 3 } } } },
  { op: 'rangeModel', kind: 'progress', behaviour: { numbers: {} } },
  { op: 'rangeModel', kind: 'button', behaviour: { numbers: { value: { min: 1, max: 9, step: 2, default: 3 } } } },
  { op: 'textModel', kind: 'textField', definition: { defaultValue: 'Name' }, args: { filled: true } },
  { op: 'textModel', kind: 'textarea', definition: { defaultValue: 'Bio' }, args: { filled: false } },
  { op: 'textModel', kind: 'button', definition: { defaultValue: 'Go' }, args: {} },
  { op: 'inputLayers', element: FIELD, bound: ['label', 'input'] },
  { op: 'inputLayers', element: FIELD, bound: ['label', 'other'] },
  { op: 'inputLayers', element: FIELD, bound: [] },
  {
    op: 'numberInput',
    element: FIELD,
    input: { element: 'input' },
    range: { min: 1, max: 1000, step: 1, default: 1 }
  },
  {
    op: 'numberInput',
    element: element('root', 'F', {}, [element('input', 'Input', { width: '40px' })]),
    input: { element: 'input' },
    range: { min: 0, max: 9, step: 1, default: 0 }
  },
  { op: 'numberInput', element: FIELD, input: null, range: null },
  { op: 'blockRoot', kind: 'slider', element: element('root', 'R', {}) },
  { op: 'blockRoot', kind: 'slider', element: element('root', 'R', { display: 'flex' }) },
  { op: 'blockRoot', kind: 'button', element: element('root', 'R', {}) },
  {
    op: 'freePlacedParts',
    kind: 'slider',
    element: FIELD,
    parts: [['input', 'range'], ['label', 'thumb'], ['other', 'other']]
  },
  { op: 'freePlacedParts', kind: 'progress', element: FIELD, parts: [['input', 'indicator']] }
)

const SHADER_TREE = {
  className: 'root',
  shader: { preset: { effects: [] }, className: 'root-shader', positioned: false },
  children: [
    { className: 'child', children: [{ className: 'bare' }] },
    { className: 'nested', shader: { preset: { effects: [] }, className: 'nested-shader', positioned: true }, children: [] }
  ]
}
rows.push(
  { op: 'shaderLayer', element: element('a', 'A', { position: 'relative' }), className: 'card', preset: { effects: [] } },
  { op: 'shaderLayer', element: element('a', 'A', {}), className: 'card', preset: { effects: [] } },
  { op: 'shaderLayer', element: element('a', 'A', { position: 'absolute' }), className: 'card' },
  { op: 'shaderElements', tree: SHADER_TREE },
  { op: 'shaderElements', tree: { className: 'plain' } },
  { op: 'shaderCSS', tree: SHADER_TREE },
  { op: 'shaderCSS', tree: { className: 'plain', children: [] } }
)

const STYLES = {
  name: 'Tabs',
  restId: 'root',
  root: element('root', 'Tabs', { display: 'flex', color: 'red' }, [
    element('list', 'List', { gap: '4px' }, [])
  ])
}
const TREE_WITH_SHADER = {
  className: 'component',
  shader: { preset: { effects: [] }, className: 'component-shader', positioned: false },
  children: []
}
rows.push(
  { op: 'componentClasses', styling: 'css', styles: STYLES, tree: { className: 'component' } },
  { op: 'componentClasses', styling: 'tailwind', styles: STYLES, tree: { className: 'component' } },
  { op: 'componentClasses', styling: 'tailwind', styles: STYLES, tree: TREE_WITH_SHADER },
  { op: 'componentClasses', styling: 'tailwind', styles: { name: '', restId: 'root', root: {} }, tree: {} }
)

const DEFINED = {
  op: 'createNode',
  type: 'COMPONENT',
  parent: '0:2',
  overrides: {
    name: 'Control',
    componentPropertyDefinitions: [
      { id: 't1', name: 'Label', type: 'TEXT', defaultValue: 'Hi', preferredValues: [], variantOptions: [] }
    ],
    componentPropertyAssignments: { t1: 'Hello' }
  }
}
const DEFAULTED = {
  op: 'createNode',
  type: 'COMPONENT',
  parent: '0:2',
  overrides: {
    name: 'Control',
    componentPropertyDefinitions: [
      { id: 't1', name: 'Label', type: 'TEXT', defaultValue: 'Hi', preferredValues: [], variantOptions: [] }
    ],
    componentPropertyAssignments: { t1: 'Hi' }
  }
}
rows.push(
  { op: 'graph', script: [DEFINED, { op: 'shownText', instance: '0:3', property: 't1' }] },
  { op: 'graph', script: [DEFAULTED, { op: 'shownText', instance: '0:3', property: 't1' }] },
  { op: 'graph', script: [DEFINED, { op: 'shownText', instance: '0:3', property: 't2' }] },
  { op: 'graph', script: [{ op: 'shownText', instance: '0:3', property: 't1' }] }
)

const instanceNode = (values: object, assignments: object = {}) => ({
  op: 'createNode',
  type: 'COMPONENT',
  parent: '0:2',
  overrides: {
    name: 'Control',
    componentPropertyValues: values,
    componentPropertyAssignments: assignments,
    componentPropertyDefinitions: [
      { id: 't1', name: 'Label', type: 'TEXT', defaultValue: 'Hi', preferredValues: [], variantOptions: [] }
    ]
  }
})
rows.push(
  {
    op: 'graph',
    script: [
      instanceNode({ value: 'on' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Switch', model: 'checked', booleansArgs: [['value', { name: 'checked', on: 'on' }]] }
      }
    ]
  },
  {
    op: 'graph',
    script: [
      instanceNode({ value: 'on' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Item', valueProp: true, booleansArgs: [['value', { name: 'value', on: 'on' }]] }
      }
    ]
  },
  {
    op: 'graph',
    script: [
      instanceNode({ state: 'off' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Control', states: { property: 'state', disabled: 'off' }, booleansArgs: [] }
      }
    ]
  },
  {
    op: 'graph',
    script: [
      instanceNode({ tone: 'b' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Control', booleansArgs: [], props: [{ name: 'toneProp', property: 'tone', default: 'a' }] }
      }
    ]
  },
  {
    op: 'graph',
    script: [
      instanceNode({}, { b1: 'true' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Control', booleansArgs: [], booleans: [{ name: 'shown', id: 'b1', default: false }] }
      }
    ]
  },
  {
    op: 'graph',
    script: [
      instanceNode({}, { t1: 'Hello' }),
      {
        op: 'referenceValues',
        instance: '0:3',
        model: { name: 'Control', booleansArgs: [], texts: [{ name: 'label', id: 't1', default: 'Hi' }] }
      }
    ]
  },
  { op: 'graph', script: [{ op: 'referenceValues', instance: '0:3', model: {} }] }
)

rows.push({
  op: 'graph',
  script: [
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:2',
      overrides: { name: 'Icon', width: 24, height: 24 }
    },
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:3',
      overrides: {
        name: 'Sparkle',
        width: 16,
        height: 16,
        pluginData: [{ pluginId: 'pairdraw', value: { icon: { name: 'mdi:cat' } } }]
      }
    },
    {
      op: 'referencedLayers',
      element: { key: 'root', name: 'Root', children: [{ key: 'Sparkle', name: 'Sparkle', kind: 'RECTANGLE', children: [] }] },
      variants: ['0:3'],
      references: [],
      taken: []
    }
  ]
})

rows.push({
  op: 'graph',
  script: [
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:2',
      overrides: {
        name: 'Radio',
        width: 20,
        height: 20,
        componentPropertyDefinitions: [
          { id: 't1', name: 'Label', type: 'TEXT', defaultValue: 'A', preferredValues: [], variantOptions: [] }
        ]
      }
    },
    { op: 'createNode', type: 'INSTANCE', parent: '0:2', overrides: { name: 'Item A', componentId: '0:3', componentPropertyValues: { t1: 'A' } } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:2', overrides: { name: 'Item B', componentId: '0:3', componentPropertyValues: { t1: 'B' } } },
    {
      op: 'groupItems',
      variants: ['0:2'],
      items: { key: 'root', name: 'Root', children: [
        { key: 'Item A', name: 'Item A', kind: 'INSTANCE', children: [] },
        { key: 'Item B', name: 'Item B', kind: 'INSTANCE', children: [] }
      ] },
      model: { name: 'RadioItem', texts: [{ name: 'label', id: 't1', default: 'A' }] }
    }
  ]
})

const TREE_SPEC = {
  key: 'root',
  name: 'Root',
  tagName: 'section',
  base: {},
  attrs: { id: 'root' },
  children: [
    { key: 'label', name: 'Label', tagName: 'span', attrs: {}, base: {}, children: ['Hi'] },
    { key: 'icon', name: 'Icon', tagName: 'div', kind: 'RECTANGLE', attrs: {}, base: {}, children: [] },
    { key: 'input', name: 'Input', tagName: 'input', attrs: {}, base: {}, children: ['text'] }
  ]
}
rows.push(
  {
    op: 'componentTree',
    element: TREE_SPEC,
    classes: [['root', 'cmp'], ['label', 'cmp__label'], ['icon', 'cmp__icon'], ['input', 'cmp__input']],
    texts: [['label', 'label']],
    layerIds: [['root', '0:3'], ['label', '0:4']],
    used: [['icon', { type: 'icon', icon: 'mdi:cat', className: '' }]],
    repeated: [['root', { part: 'root', value: 'a' }]],
    input: { element: 'input', replaced: [] },
    parts: [['root', 'root']]
  },
  {
    op: 'componentTree',
    element: TREE_SPEC,
    classes: [['label', 'cmp__label']],
    input: { element: 'label', replaced: ['input'] }
  },
  { op: 'componentTree', element: TREE_SPEC }
)

// ---- componentModel: a set's generated component ----
const variantProperty = (
  id: string,
  name: string,
  options: string[],
  defaultValue: string = options[0] ?? ''
) => ({ id, name, type: 'VARIANT', defaultValue, permanent: false, variantOptions: options })
const store = (key: string, value: unknown) => ({
  pluginId: 'pairdraw',
  key,
  value: JSON.stringify(value)
})
const behaviour = (kind: string, extra: Record<string, unknown> = {}) => ({
  kind,
  booleans: {},
  numbers: {},
  parts: {},
  ...extra
})
const COMPONENT_SET = (name: string, definitions: unknown[], extra: Record<string, unknown> = {}) => ({
  op: 'createNode',
  type: 'COMPONENT_SET',
  parent: '0:2',
  overrides: { name, componentPropertyDefinitions: definitions, ...extra }
})
const COMPONENT = (parent: string, overrides: Record<string, unknown>) => ({
  op: 'createNode',
  type: 'COMPONENT',
  parent,
  overrides
})
const MODEL = (extra: Record<string, unknown> = {}) => ({ op: 'componentModel', set: '0:3', ...extra })
rows.push(
  // A component without a behaviour is plain: its properties are its props.
  { op: 'graph', script: [COMPONENT('0:2', { name: 'Card', width: 80, height: 40 }), MODEL()] },
  // A button set: the rest variant starts it, its parts are cleared, and it takes a disabled look.
  {
    op: 'graph',
    script: [
      COMPONENT_SET('Button', [variantProperty('state', 'State', ['Rest', 'Hover', 'Disabled'], 'Rest')]),
      COMPONENT('0:3', { name: 'Rest', width: 60, height: 30, componentPropertyValues: { State: 'Rest' } }),
      COMPONENT('0:3', { name: 'Hover', width: 60, height: 30, componentPropertyValues: { State: 'Hover' } }),
      {
        op: 'updateNode',
        id: '0:3',
        changes: {
          pluginData: [
            store(
              'behaviour',
              behaviour('button', { states: { propertyId: 'state', rest: 'Rest', disabled: 'Disabled' } })
            )
          ]
        }
      },
      MODEL()
    ]
  },
  // A switch binds its checked value two ways, and takes its variant props as data attributes.
  {
    op: 'graph',
    script: [
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'Switch',
          width: 40,
          height: 24,
          componentPropertyDefinitions: [
            variantProperty('checked', 'Checked', ['On', 'Off'], 'Off'),
            variantProperty('size', 'Size', ['S', 'M'], 'M')
          ],
          pluginData: [
            store(
              'behaviour',
              behaviour('toggle', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } })
            )
          ]
        }
      },
      MODEL()
    ]
  },
  // A text field binds its words, shows a placeholder when the design draws it empty, and its
  // bound text layer is its input rather than a prop.
  {
    op: 'graph',
    script: [
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'Name field',
          width: 120,
          height: 32,
          componentPropertyDefinitions: [
            { id: 't1', name: 'Label', type: 'TEXT', defaultValue: 'Hello', preferredValues: [], variantOptions: [] },
            { id: 'filled', name: 'Filled', type: 'BOOLEAN', defaultValue: 'false', preferredValues: [], variantOptions: [] }
          ],
          pluginData: [
            store(
              'behaviour',
              behaviour('textField', { texts: { value: { propertyId: 't1' } } })
            )
          ]
        }
      },
      {
        op: 'createNode',
        type: 'TEXT',
        parent: '0:3',
        overrides: {
          name: 'Label',
          characters: 'Hello',
          componentPropertyReferences: [{ field: 'TEXT', propertyId: 't1' }]
        }
      },
      MODEL(),
      MODEL({ name: 'Field' })
    ]
  },
  // A slider takes a range and binds its number as `value`.
  {
    op: 'graph',
    script: [
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'Volume',
          width: 200,
          height: 20,
          pluginData: [
            store(
              'behaviour',
              behaviour('slider', { numbers: { value: { min: 0, max: 100, step: 5, default: 20 } } })
            )
          ]
        }
      },
      MODEL()
    ]
  },
  // A radio is not generated on its own; as a group's item it takes the value it stands for.
  {
    op: 'graph',
    script: [
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'Radio',
          componentPropertyDefinitions: [variantProperty('checked', 'Checked', ['On', 'Off'], 'Off')],
          pluginData: [
            store(
              'behaviour',
              behaviour('radio', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } })
            )
          ]
        }
      },
      MODEL(),
      MODEL({ itemOf: 'radioGroup', name: 'Picked' })
    ]
  },
  // A missing set is an invalid op, as every other `"set" must be a layer` op is.
  { op: 'graph', script: [{ op: 'componentModel', set: '0:99' }] },
  // An instance of a generated component is used, not drawn, when the generator knows it.
  {
    op: 'graph',
    script: [
      COMPONENT('0:2', { name: 'Icon', width: 16, height: 16 }),
      COMPONENT_SET('Tile', []),
      COMPONENT('0:4', { name: 'Rest', width: 48, height: 48 }),
      { op: 'createInstance', componentId: '0:3', parent: '0:5' },
      MODEL({ set: '0:4' }),
      MODEL({ set: '0:4', references: [['0:3', { name: 'Icon' }]] })
    ]
  }
)

// ---- icons: where a component takes its icons from and how it imports them ----
const drawing = (source: string, imported: string, local: string = imported) => ({
  type: 'component',
  import: { source, imported, local }
})
rows.push(
  { op: 'isIconPackage', value: 'lucide' },
  { op: 'isIconPackage', value: 'react-icons' },
  { op: 'isIconPackage', value: 'iconify' },
  { op: 'isIconPackage', value: 'nope' },
  { op: 'iconPackagesFor', framework: 'react' },
  { op: 'iconPackagesFor', framework: 'vue' },
  { op: 'iconDrawing', icon: 'lucide:arrow-down-0-1', iconPackage: 'lucide', framework: 'react' },
  { op: 'iconDrawing', icon: 'lucide:arrow-down-0-1', iconPackage: 'lucide', framework: 'vue' },
  { op: 'iconDrawing', icon: 'tabler:home', iconPackage: 'lucide', framework: 'react' },
  { op: 'iconDrawing', icon: 'heroicons:x', iconPackage: 'heroicons', framework: 'react' },
  { op: 'iconDrawing', icon: 'heroicons:x-solid', iconPackage: 'heroicons', framework: 'vue' },
  { op: 'iconDrawing', icon: 'heroicons:x-20-solid', iconPackage: 'heroicons', framework: 'react' },
  { op: 'iconDrawing', icon: 'heroicons:x-16-solid', iconPackage: 'heroicons', framework: 'vue' },
  { op: 'iconDrawing', icon: 'heroicons:x', iconPackage: 'react-icons', framework: 'react' },
  { op: 'iconDrawing', icon: 'lucide:bell', iconPackage: 'react-icons', framework: 'react' },
  { op: 'iconDrawing', icon: 'lucide:bell', iconPackage: 'react-icons', framework: 'vue' },
  { op: 'iconDrawing', icon: 'fa6-solid:user', iconPackage: 'react-icons', framework: 'react' },
  { op: 'iconDrawing', icon: 'nope:user', iconPackage: 'react-icons', framework: 'react' },
  { op: 'iconDrawing', icon: 'fa6-solid:user', iconPackage: 'fontawesome', framework: 'react' },
  { op: 'iconDrawing', icon: 'fa6-regular:user', iconPackage: 'fontawesome', framework: 'vue' },
  { op: 'iconDrawing', icon: 'fa-brands:github', iconPackage: 'fontawesome', framework: 'react' },
  { op: 'iconDrawing', icon: 'fa6-regular:user', iconPackage: 'fontawesome', framework: 'vue', shadow: true },
  { op: 'iconDrawing', icon: 'nope:user', iconPackage: 'fontawesome', framework: 'react' },
  { op: 'iconDrawing', icon: 'lucide:bell', iconPackage: 'iconify', framework: 'react' },
  { op: 'iconDrawing', icon: 'nocolon', iconPackage: 'lucide', framework: 'react' },
  { op: 'iconDrawing', icon: ':name', iconPackage: 'lucide', framework: 'react' },
  { op: 'iconDrawing', icon: 'lucide:', iconPackage: 'lucide', framework: 'react' },
  {
    op: 'iconImportDeclarations',
    imports: [
      { source: 'lucide-vue-next', imported: 'LucideBell', local: 'LucideBell' },
      { source: '@heroicons/vue/24/outline', imported: 'BellIcon', local: 'BellIcon' },
      { source: 'lucide-vue-next', imported: 'LucideX', local: 'LucideX' },
      { source: '@heroicons/vue/24/outline', imported: 'XMarkIcon', local: 'XMarkIcon' },
      { source: 'lucide-vue-next', imported: 'LucideY', local: 'LucideBell' }
    ]
  },
  { op: 'iconImportDeclarations', imports: [] },
  { op: 'drawingImports', drawing: { type: 'component', import: { source: 'lucide-react', imported: 'LucideBell', local: 'LucideBell' } } },
  {
    op: 'drawingImports',
    drawing: {
      type: 'fontawesome',
      import: { source: '@fortawesome/free-solid-svg-icons', imported: 'faBell', local: 'faBell' },
      component: {
        source: '@fortawesome/react-fontawesome',
        imported: 'FontAwesomeIcon',
        local: 'FontAwesomeIcon'
      }
    }
  },
  {
    op: 'iconNamer',
    model: { name: 'BellIcon', itemName: 'BellIconItem', tree: { type: 'element', children: [{ type: 'reference', component: 'LuBell' }] } },
    reserved: ['LuBell'],
    drawings: [
      drawing('@heroicons/vue/24/outline', 'BellIcon'),
      drawing('lucide-vue-next', 'LucideBell'),
      drawing('@heroicons/vue/24/outline', 'BellIcon'),
      drawing('lucide-vue-next', 'LucideBell')
    ]
  },
  {
    op: 'iconNamer',
    model: { name: 'Bell', tree: { type: 'element', children: [] } },
    reserved: ['LucideBell'],
    drawings: [
      drawing('lucide-vue-next', 'LucideBell'),
      drawing('@fortawesome/free-solid-svg-icons', 'faBell', 'faBell'),
      drawing('@fortawesome/free-solid-svg-icons', 'faBell', 'faBell')
    ]
  }
)

const text = `${rows.map((op) => JSON.stringify({ fn: 'runComponentsScript', args: [JSON.stringify(op)] })).join('\n')}\n`
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: rows.length }))
