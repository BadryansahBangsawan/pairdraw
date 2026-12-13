/**
 * Inputs for the Vue generator session driver (`../vue.ts`): component models as the components
 * driver's `componentModel` serializes them, plus S1 graph scripts for the layers entry points.
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

type Spec = Record<string, unknown>

const state = (key: string, extra: Spec = {}) => ({
  type: 'element',
  key,
  name: key,
  tagName: extra.tagName ?? 'div',
  attrs: extra.attrs ?? {},
  base: extra.base ?? {},
  rules: extra.rules ?? [],
  children: extra.children ?? []
})

const element = (over: Spec) => ({
  type: 'element',
  part: null,
  tag: 'div',
  className: '',
  attrs: {},
  bindings: [],
  children: [],
  ...over
})

const label = (value: string) => ({ type: 'text', value })
const input = (className: string, layerId = '0:9') => ({ type: 'input', className, layerId })
const icon = (name: string, className: string) => ({ type: 'icon', icon: name, className, layerId: '0:9' })
const reference = (component: string, className: string, extra: Spec = {}) => ({
  type: 'reference',
  component,
  className,
  props: [],
  model: null,
  layerId: '0:9',
  ...extra
})

const styles = (name: string, restId: string, root: Spec) => ({ name, restId, root })

const model = (over: Spec): Spec => ({
  name: 'Thing',
  kind: 'button',
  styles: styles('thing', '0:3', state('0:3', { attrs: { class: 'thing' } })),
  tree: element({ part: 'root', tag: 'button', className: 'root' }),
  model: null,
  choice: null,
  range: null,
  text: null,
  valueProp: false,
  item: null,
  disabled: false,
  props: [],
  texts: [],
  booleans: [],
  slots: [],
  args: { booleans: [], states: {}, filled: {} },
  ...over
})

const BUTTON = model({
  name: 'Button',
  kind: 'button',
  styles: styles('button', '0:3', state('0:3', {
    attrs: { class: 'button' },
    rules: [
      { conditions: [{ kind: 'state', state: 'hover' }], pseudo: 'hover', style: { background: '#eee' } }
    ]
  })),
  tree: element({
    part: 'root',
    tag: 'button',
    className: 'button',
    attrs: { class: 'button' },
    bindings: [{ type: 'disabled' }],
    children: [label('Click')]
  }),
  disabled: true
})

const SWITCH = model({
  name: 'Switch',
  kind: 'switch',
  model: 'checked',
  styles: styles('switch', '0:3', state('0:3', { attrs: { class: 'switch' } })),
  tree: element({
    part: 'root',
    tag: 'button',
    className: 'switch',
    bindings: [{ type: 'disabled' }],
    children: [element({ part: 'thumb', className: 'switch__thumb' })]
  }),
  props: [{ name: 'size', property: 'Size', options: ['S', 'M'], default: 'M' }],
  args: { booleans: [['checked', { name: 'Checked', on: 'On', off: 'Off' }]], states: {}, filled: {} }
})

const CHECKBOX = model({
  name: 'Checkbox',
  kind: 'checkbox',
  model: 'checked',
  styles: styles('checkbox', '0:3', state('0:3', { attrs: { class: 'checkbox' } })),
  tree: element({
    part: 'root',
    tag: 'button',
    className: 'checkbox',
    children: [element({ part: 'indicator', className: 'checkbox__indicator' })]
  })
})

const TOGGLE = model({
  name: 'Toggle',
  kind: 'toggle',
  model: 'pressed',
  styles: styles('toggle', '0:3', state('0:3', { attrs: { class: 'toggle' } })),
  tree: element({ part: 'root', tag: 'button', className: 'toggle', children: [icon('lucide:bold', 'toggle__icon')] })
})

const COLLAPSIBLE = model({
  name: 'Disclosure',
  kind: 'collapsible',
  model: 'open',
  styles: styles('disclosure', '0:3', state('0:3', { attrs: { class: 'disclosure' } })),
  tree: element({
    part: 'root',
    className: 'disclosure',
    children: [
      element({ part: 'trigger', className: 'disclosure__trigger' }),
      element({ part: 'content', className: 'disclosure__content', slot: 'default' })
    ]
  })
})

const TABS = model({
  name: 'Tabs',
  kind: 'tabs',
  model: 'value',
  choice: { options: ['one', 'two'], default: 'one' },
  styles: styles('tabs', '0:3', state('0:3', { attrs: { class: 'tabs' } })),
  tree: element({
    part: 'root',
    className: 'tabs',
    children: [
      element({ part: 'list', className: 'tabs__list' }),
      element({ part: 'trigger', className: 'tabs__trigger', value: 'one' }),
      element({ part: 'content', className: 'tabs__content' })
    ]
  })
})

const RADIO = model({
  name: 'Plan',
  kind: 'radioGroup',
  model: 'value',
  choice: { options: ['free', 'pro'], default: null },
  styles: styles('plan', '0:3', state('0:3', { attrs: { class: 'plan' } })),
  tree: element({
    part: 'root',
    className: 'plan',
    children: [
      reference('PlanItem', 'plan__item', { props: [{ name: 'value', value: 'free' }] }),
      reference('PlanItem', 'plan__item', { props: [{ name: 'value', value: 'pro' }], model: 'modelValue' })
    ]
  }),
  item: model({ name: 'PlanItem', kind: 'radioGroupItem', valueProp: true })
})

const ACCORDION = model({
  name: 'Faq',
  kind: 'accordion',
  model: 'value',
  choice: { options: ['a', 'b'], default: 'a' },
  styles: styles('faq', '0:3', state('0:3', { attrs: { class: 'faq' } })),
  tree: element({
    part: 'root',
    className: 'faq',
    children: [reference('FaqItem', 'faq__item', { props: [{ name: 'value', value: 'a' }] })]
  }),
  item: model({
    name: 'FaqItem',
    kind: 'accordionItem',
    valueProp: true,
    tree: element({
      part: 'root',
      className: 'faq__item',
      children: [
        element({ part: 'trigger', className: 'faq__trigger', children: [label('Question')] }),
        element({ part: 'content', className: 'faq__content' })
      ]
    })
  })
})

const SLIDER = model({
  name: 'Volume',
  kind: 'slider',
  model: 'volume',
  range: { min: 0, max: 100, step: 5, default: 20 },
  styles: styles('volume', '0:3', state('0:3', { attrs: { class: 'volume' } })),
  tree: element({
    part: 'root',
    className: 'volume',
    children: [
      element({ part: 'track', className: 'volume__track' }),
      element({ part: 'range', className: 'volume__range' }),
      element({ part: 'thumb', className: 'volume__thumb' })
    ]
  })
})

const PROGRESS = model({
  name: 'Progress',
  kind: 'progress',
  model: 'value',
  range: { min: 10, max: 50, step: 2, default: 30 },
  styles: styles('progress', '0:3', state('0:3', { attrs: { class: 'progress' } })),
  tree: element({
    part: 'root',
    className: 'progress',
    children: [element({ part: 'indicator', className: 'progress__indicator' })]
  })
})

const NUMBER = model({
  name: 'Count',
  kind: 'numberField',
  model: 'count',
  range: { min: 0, max: 9, step: 1, default: 2 },
  styles: styles('count', '0:3', state('0:3', { attrs: { class: 'count' } })),
  tree: element({
    part: 'root',
    className: 'count',
    children: [
      input('count__input'),
      element({ part: 'decrement', className: 'count__decrement' }),
      element({ part: 'increment', className: 'count__increment' })
    ]
  })
})

const FIELD = model({
  name: 'NameField',
  kind: 'textField',
  model: 'name',
  text: { default: '', placeholder: 'Your name' },
  styles: styles('field', '0:3', state('0:3', { attrs: { class: 'field' } })),
  tree: element({
    part: 'root',
    className: 'field',
    bindings: [{ type: 'disabled' }],
    children: [element({ part: 'label', className: 'field__label', children: [label('Name')] }), input('field__input')]
  }),
  disabled: true,
  texts: [{ name: 'label', id: 't1', property: 'Label', default: 'Name' }],
  booleans: [{ name: 'required', id: 'b1', property: 'Required', default: false }]
})

const TEXTAREA = model({
  name: 'Note',
  kind: 'textarea',
  model: 'note',
  text: { default: 'Hi' },
  styles: styles('note', '0:3', state('0:3', { attrs: { class: 'note' } })),
  tree: element({ part: 'root', className: 'note', children: [input('note__input')] }),
  slots: [{ name: 'footer', id: 's1', property: 'Footer' }]
})

const SHADER = model({
  name: 'Glow',
  kind: 'plain',
  styles: styles('glow', '0:3', state('0:3', { attrs: { class: 'glow' } })),
  tree: element({
    part: 'root',
    className: 'glow',
    children: [
      element({
        className: 'glow__shader',
        shader: { preset: { components: [{ type: 'Aurora', props: { speed: 2, color: '#fff' }, children: [{ type: 'Grain', props: { amount: '0.4' } }] }] }, className: 'glow__shader', positioned: true }
      })
    ]
  })
})

const PLAIN = model({
  name: 'Card',
  kind: 'plain',
  styles: styles('card', '0:3', state('0:3', { attrs: { class: 'card' } })),
  tree: element({ part: 'root', className: 'card', children: [reference('Glow', 'card__glow'), label('Card')] })
})

const BUTTON_SET = [
  { op: 'createNode', type: 'COMPONENT_SET', parent: '0:2', overrides: { name: 'Button', componentPropertyDefinitions: [{ id: 'state', name: 'State', type: 'VARIANT', defaultValue: 'Rest', variantOptions: ['Rest', 'Hover'] }] } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'Rest', width: 60, height: 30, componentPropertyValues: { State: 'Rest' } } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:3', overrides: { name: 'Hover', width: 60, height: 30, componentPropertyValues: { State: 'Hover' } } }
]
const DUPLICATES = [
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Card 1', width: 40, height: 20 } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Card #1', width: 40, height: 20 } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Card 1', width: 40, height: 20 } }
]

const rows: Spec[] = [
  { op: 'vueComponent', model: BUTTON },
  { op: 'vueComponent', model: SWITCH },
  { op: 'vueComponent', model: SWITCH, styling: 'tailwind' },
  { op: 'vueComponent', model: CHECKBOX },
  { op: 'vueComponent', model: TOGGLE },
  { op: 'vueComponent', model: TOGGLE, styling: 'tailwind' },
  { op: 'vueComponent', model: COLLAPSIBLE },
  { op: 'vueComponent', model: TABS },
  { op: 'vueComponent', model: RADIO },
  { op: 'vueComponent', model: ACCORDION },
  { op: 'vueComponent', model: SLIDER },
  { op: 'vueComponent', model: PROGRESS },
  { op: 'vueComponent', model: NUMBER },
  { op: 'vueComponent', model: FIELD },
  { op: 'vueComponent', model: TEXTAREA },
  { op: 'vueComponent', model: SHADER },
  { op: 'vueComponent', model: PLAIN },
  { op: 'vueComponent', model: BUTTON, icons: 'lucide' },
  { op: 'vueComponent', model: TOGGLE, icons: 'lucide' },
  { op: 'vueComponent', model: TOGGLE, icons: 'heroicons' },
  { op: 'layerComponents', script: BUTTON_SET, layerIds: ['0:3'], framework: 'vue' },
  { op: 'layerComponents', script: BUTTON_SET, layerIds: ['0:3'], framework: 'react' },
  { op: 'layerComponents', script: DUPLICATES, layerIds: ['0:3', '0:4', '0:5'], framework: 'vue' },
  { op: 'layerComponents', script: DUPLICATES, layerIds: ['0:3', '0:4'], framework: 'vue', styling: 'tailwind' },
  { op: 'layerMarkup', script: BUTTON_SET, layerIds: ['0:3'] },
  { op: 'layerMarkup', script: DUPLICATES, layerIds: ['0:3', '0:4'] },
  { op: 'layerMarkup', script: DUPLICATES, layerIds: ['0:3'], styling: 'tailwind' },
  { op: 'layerMarkup', script: DUPLICATES, layerIds: ['0:3', '0:4', '0:5'], assetBasePath: 'img' }
]

const lines = `${rows.map((op) => JSON.stringify({ fn: 'runVueScript', args: [JSON.stringify(op)] })).join('\n')}\n`
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), lines)
console.log(JSON.stringify({ lines: rows.length }))
