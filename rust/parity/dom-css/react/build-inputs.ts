/**
 * Inputs for the React generator session driver (`../react.ts`): real `componentModel`s built by
 * the components driver's own graph script, then each stateful generator op over them.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { es } from '@pairdraw/emit'

import { decode } from '../../scene-graph/core/codec.ts'
import { runComponentsScript } from '../components.ts'

type Style = Record<string, string>

const variantProperty = (id: string, name: string, options: string[], defaultValue = options[0] ?? '') => ({
  id,
  name,
  type: 'VARIANT',
  defaultValue,
  variantOptions: options
})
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
const COMPONENT_SET = (name: string, definitions: unknown[]) => ({
  op: 'createNode',
  type: 'COMPONENT_SET',
  parent: '0:2',
  overrides: { name, componentPropertyDefinitions: definitions }
})
const COMPONENT = (parent: string, overrides: Record<string, unknown>) => ({
  op: 'createNode',
  type: 'COMPONENT',
  parent,
  overrides
})

/** The model the components driver builds for a script's `0:3`, as its serialized shape. */
function modelOf(script: unknown[], set = '0:3'): Record<string, unknown> {
  const reply = runComponentsScript(
    JSON.stringify({ op: 'graph', script: [...script, { op: 'componentModel', set, references: [] }] })
  )
  const decoded = decode(JSON.parse(reply)) as { results: { ok?: unknown }[] }
  const result = decoded.results.find((item) => item.ok !== undefined)
  if (!result) throw new Error(`no model: ${reply.slice(0, 300)}`)
  return result.ok as Record<string, unknown>
}

const BUTTON = modelOf([
  COMPONENT_SET('Button', [variantProperty('state', 'State', ['Rest', 'Hover', 'Disabled'], 'Rest')]),
  COMPONENT('0:3', { name: 'Rest', width: 60, height: 30, componentPropertyValues: { State: 'Rest' } }),
  COMPONENT('0:3', { name: 'Hover', width: 60, height: 30, componentPropertyValues: { State: 'Hover' } }),
  {
    op: 'updateNode',
    id: '0:3',
    changes: {
      pluginData: [
        store('behaviour', behaviour('button', { states: { propertyId: 'state', rest: 'Rest', disabled: 'Disabled' } }))
      ]
    }
  }
])

const SWITCH = modelOf([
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
        store('behaviour', behaviour('toggle', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } }))
      ]
    }
  }
])

const FIELD = modelOf([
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
      pluginData: [store('behaviour', behaviour('textField', { texts: { value: { propertyId: 't1' } } }))]
    }
  },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:3',
    overrides: { name: 'Label', characters: 'Hello', componentPropertyReferences: [{ field: 'TEXT', propertyId: 't1' }] }
  }
])

const SLIDER = modelOf([
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: {
      name: 'Volume',
      width: 200,
      height: 20,
      pluginData: [
        store('behaviour', behaviour('slider', { numbers: { value: { min: 0, max: 100, step: 5, default: 20 } } }))
      ]
    }
  }
])

const PROGRESS = modelOf([
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: {
      name: 'Progress',
      width: 200,
      height: 8,
      pluginData: [
        store('behaviour', behaviour('progress', { numbers: { value: { min: 10, max: 50, step: 2, default: 30 } } }))
      ]
    }
  }
])

const NUMBER = modelOf([
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: {
      name: 'Count',
      width: 80,
      height: 32,
      pluginData: [
        store('behaviour', behaviour('numberField', { numbers: { value: { min: 0, max: 9, step: 1, default: 2 } } }))
      ]
    }
  }
])

const PLAIN = modelOf([COMPONENT('0:2', { name: 'Card', width: 80, height: 40 })])

const element = (part: string | null, attrs: Style = {}) => ({
  type: 'element',
  part,
  tag: 'div',
  className: `c${part ?? 'x'}`,
  layerId: '0:9',
  attrs,
  bindings: [{ type: 'prop', prop: { name: 'size', property: 'Size', options: ['S', 'M'], default: 'M' }, attribute: 'data-size' }],
  children: []
})

const jsxElement = (tag: string) => ({
  type: 'JSXElement',
  openingElement: {
    type: 'JSXOpeningElement',
    name: { type: 'JSXIdentifier', name: tag },
    attributes: [],
    selfClosing: true
  },
  closingElement: null,
  children: []
})

const rows: unknown[] = [
  { op: 'propsType', model: BUTTON },
  { op: 'propsType', model: SWITCH },
  { op: 'propsType', model: FIELD },
  { op: 'propsType', model: SLIDER },
  { op: 'propsType', model: PROGRESS },
  { op: 'propsType', model: NUMBER },
  { op: 'propsType', model: PLAIN },
  { op: 'parameters', model: SWITCH },
  { op: 'parameters', model: FIELD },
  { op: 'parameters', model: SLIDER },
  { op: 'parameters', model: PROGRESS },
  { op: 'parameters', model: NUMBER },
  { op: 'parameters', model: BUTTON },
  { op: 'kindParameters', model: SLIDER },
  { op: 'kindParameters', model: PROGRESS },
  { op: 'kindParameters', model: NUMBER },
  { op: 'kindParameters', model: FIELD },
  { op: 'valueArg', model: SWITCH },
  { op: 'valueArg', model: SLIDER },
  { op: 'valueArg', model: PROGRESS },
  { op: 'valueArg', model: FIELD },
  { op: 'valueArg', model: BUTTON },
  { op: 'reactImport', model: NUMBER, state: true, props: true, slots: false },
  { op: 'reactImport', model: NUMBER, state: false, props: false, slots: true },
  { op: 'reactImport', model: NUMBER, state: false, props: false, slots: false },
  { op: 'reactImport', model: NUMBER, state: true, props: false, slots: true },
  { op: 'partAttributes', model: PROGRESS, node: element('indicator') },
  { op: 'partAttributes', model: PROGRESS, node: element('root') },
  { op: 'partAttributes', model: NUMBER, node: element('increment') },
  { op: 'partAttributes', model: NUMBER, node: element('decrement') },
  { op: 'partAttributes', model: NUMBER, node: element(null) },
  { op: 'inputElement', model: SLIDER, className: 'volume__input', depth: 2 },
  { op: 'inputElement', model: FIELD, className: 'name__input', depth: 2 },
  { op: 'inputElement', model: FIELD, className: 'name__input', depth: 1, styling: 'tailwind' },
  { op: 'inputElement', model: NUMBER, className: 'count__input', depth: 2 },
  {
    op: 'drawing',
    model: SWITCH,
    nodes: [jsxElement('div'), jsxElement('span'), jsxElement('b')],
    layerIds: ['0:3', null, '0:4']
  },
  { op: 'elementLayers', model: SWITCH, nodes: [jsxElement('div'), jsxElement('span')], layerIds: ['0:5'] },
  {
    op: 'prepend',
    model: NUMBER,
    declaration: es.parseModule('export function Count(props) { return null }').body.at(-1),
    statements: [
      ...es.parseModule('const first = 1').body,
      ...es.parseModule('const second = 2').body
    ]
  },
  { op: 'prepend', model: NUMBER, declaration: es.parseModule('export function Count(props) { return null }').body.at(-1), statements: [] },
  { op: 'reactComponent', model: BUTTON },
  { op: 'reactComponent', model: SWITCH },
  { op: 'reactComponent', model: SWITCH, styling: 'tailwind' },
  { op: 'reactComponent', model: FIELD },
  { op: 'reactComponent', model: SLIDER },
  { op: 'reactComponent', model: PROGRESS },
  { op: 'reactComponent', model: NUMBER },
  { op: 'reactComponent', model: PLAIN },
  { op: 'reactComponent', model: SWITCH, icons: 'lucide' }
]

const text = `${rows.map((op) => JSON.stringify({ fn: 'runReactScript', args: [JSON.stringify(op)] })).join('\n')}\n`
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: rows.length }))
