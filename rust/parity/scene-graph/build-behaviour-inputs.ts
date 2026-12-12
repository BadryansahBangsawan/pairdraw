/**
 * Builds the script corpus for `sg-behaviours-rs` (`behaviours-spec.ts`): the contract tables,
 * the guessing helpers, the number range, `behaviourFromSpec` over each value/part kind, and the
 * tabs check with its error paths.
 *
 * Output: `rust/parity/scene-graph/behaviours-inputs.jsonl`, one
 * `{"fn":"runBehaviourScript","args":[script]}` per line.
 *
 * Run from the worktree root:
 *   node --import=$(sh rust/parity/node-tools.sh) rust/parity/scene-graph/build-behaviour-inputs.ts
 */
import { writeFileSync } from 'node:fs'

const ROOT = new URL('../../../', import.meta.url).pathname.replaceAll('%20', ' ')

const KINDS = [
  'button',
  'textField',
  'textarea',
  'numberField',
  'toggle',
  'switch',
  'checkbox',
  'radio',
  'radioGroup',
  'toggleGroup',
  'slider',
  'progress',
  'tabs',
  'collapsible',
  'accordion'
]

const property = (id: string, name: string, type: string, extra: Record<string, unknown> = {}) => ({
  id,
  name,
  type,
  ...extra
})

const text = (name: string, value: string) => ({ type: 'TEXT', name, text: value })
const frame = (name: string, children: unknown[] = [], slotPropertyId?: string) => ({
  type: 'FRAME',
  name,
  children,
  ...(slotPropertyId ? { slotPropertyId } : {})
})

const tabsOwner = {
  type: 'COMPONENT_SET',
  properties: [
    property('tabs-value', 'Tabs', 'VARIANT', {
      defaultValue: 'One',
      variantOptions: ['One', 'Two']
    }),
    property('tabs-list', 'List', 'SLOT')
  ],
  variants: [
    {
      name: 'Tabs=One',
      children: [frame('List frame', [text('Trigger', 'One'), text('Trigger', 'Two')], 'tabs-list')]
    },
    {
      name: 'Tabs=Two',
      children: [frame('List frame', [text('Trigger', 'One'), text('Trigger', 'Two')], 'tabs-list')]
    }
  ]
}

const mismatchedTabsOwner = {
  ...tabsOwner,
  variants: [
    tabsOwner.variants[0],
    {
      name: 'Tabs=Two',
      children: [frame('List frame', [text('Trigger', 'One'), text('Trigger', 'Three')], 'tabs-list')]
    }
  ]
}

const missingListOwner = {
  ...tabsOwner,
  variants: [tabsOwner.variants[0], { name: 'Tabs=Two', children: [frame('List frame')] }]
}

const scripts: unknown[] = [
  // Contracts, empty behaviours and the guessing helpers.
  ...KINDS.map((kind) => ({ op: 'contract', kind })),
  { op: 'contract', kind: 'nope' },
  { op: 'contract' },
  ...KINDS.map((kind) => ({ op: 'empty', kind })),
  { op: 'empty', kind: 'nope' },
  { op: 'guessOnOff' },
  { op: 'guessOnOff', options: ['On', 'Off'] },
  { op: 'guessOnOff', options: ['Off', 'On'] },
  { op: 'guessOnOff', options: ['Checked', 'Unchecked', 'Default'] },
  { op: 'guessOnOff', options: ['A', 'B'], explicit: { on: 'B' } },
  { op: 'guessOnOff', options: ['A', 'B'], explicit: { off: 'A' } },
  { op: 'guessOnOff', options: ['ON', 'off'] },
  { op: 'guessStates', propertyId: 'p', values: ['Default', 'Hover', 'Pressed', 'Focused', 'Disabled'] },
  { op: 'guessStates', propertyId: 'p', values: ['normal', 'HOVERING', 'focus-visible', 'inactive'] },
  { op: 'guessStates', propertyId: 'p', values: [] },
  { op: 'isNumberRange', settings: { min: 0, max: 10, step: 1 } },
  { op: 'isNumberRange', settings: { min: 5, max: 5, step: 1 } },
  { op: 'isNumberRange', settings: { min: 0, max: 10, step: 0 } },
  { op: 'isNumberRange', settings: {} },

  // Boolean values, from a BOOLEAN property and from a VARIANT's on/off values.
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Disabled', 'BOOLEAN')] },
    spec: { kind: 'button', values: { disabled: 'Disabled' } }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Disabled', 'BOOLEAN')] },
    spec: { kind: 'button', values: { disabled: 'Missing' } }
  },
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT_SET',
      properties: [
        property('p', 'State', 'VARIANT', { variantOptions: ['On', 'Off'], defaultValue: 'On' })
      ]
    },
    spec: { kind: 'switch', values: { value: { property: 'State', on: 'On', off: 'Off' } } }
  },
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT_SET',
      properties: [
        property('p', 'State', 'VARIANT', { variantOptions: ['Off', 'On'], defaultValue: 'Off' })
      ]
    },
    spec: { kind: 'toggle', values: { value: 'State' } }
  },
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT_SET',
      properties: [property('p', 'State', 'VARIANT', { variantOptions: ['A', 'B'] })]
    },
    spec: { kind: 'switch', values: { value: { property: 'State', on: 'C' } } }
  },
  // Text values and required bindings.
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [
        property('p', 'Value', 'TEXT'),
        property('q', 'Filled', 'BOOLEAN'),
        property('r', 'Disabled', 'BOOLEAN')
      ]
    },
    spec: { kind: 'textField', values: { value: 'Value', filled: 'Filled', disabled: 'Disabled' } }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: { kind: 'textField', values: { value: 'Missing' } }
  },
  // Numbers: defaults, a partial range, an invalid range, an unknown value id.
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [property('p', 'Value', 'TEXT')]
    },
    spec: { kind: 'numberField', values: { text: 'Value' } }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: { kind: 'numberField', values: { text: 'Value' }, numbers: { value: { min: 10 } } }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: { kind: 'numberField', values: { text: 'Value' }, numbers: { value: { max: 0 } } }
  },
  // A key the settings carry that the defaults do not survives the original's object spread.
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: {
      kind: 'numberField',
      values: { text: 'Value' },
      numbers: { value: { min: 0, 'maé': 0 } }
    }
  },
  // Two strings compare by code unit in `max > min`, so "5" is above "10".
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: {
      kind: 'numberField',
      values: { text: 'Value' },
      numbers: { value: { min: '10', max: '5', step: '1' } }
    }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'Value', 'TEXT')] },
    spec: { kind: 'numberField', values: { text: 'Value' }, numbers: { other: { min: 1 } } }
  },
  // Parts: slots by name, duplicates and unknown ids.
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [
        property('s', 'Thumb', 'SLOT'),
        property('t', 'Track', 'SLOT')
      ]
    },
    spec: { kind: 'slider', parts: { thumb: 'Thumb', track: 'Track' } }
  },
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [property('s', 'One', 'SLOT'), property('t', 'Two', 'SLOT')]
    },
    spec: { kind: 'slider', parts: { thumb: 'One', track: 'Two' } }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('s', 'Thumb', 'SLOT')] },
    spec: { kind: 'switch', parts: { nope: 'Thumb' } }
  },
  // States by name and by object.
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [
        property('p', 'State', 'VARIANT', {
          variantOptions: ['Default', 'Hover', 'Pressed', 'Focused', 'Disabled']
        })
      ]
    },
    spec: { kind: 'toggle', values: { value: 'State' }, states: 'State' }
  },
  {
    op: 'fromSpec',
    owner: {
      type: 'COMPONENT',
      properties: [
        property('p', 'State', 'VARIANT', {
          variantOptions: ['Rest', 'Over']
        })
      ]
    },
    spec: {
      kind: 'toggle',
      values: { value: 'State' },
      states: { property: 'State', hover: 'Over' }
    }
  },
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [property('p', 'State', 'VARIANT')] },
    spec: { kind: 'toggle', values: { value: 'State' }, states: 'Missing' }
  },
  // A value id the contract does not have.
  {
    op: 'fromSpec',
    owner: { type: 'COMPONENT', properties: [] },
    spec: { kind: 'button', values: { nope: 'x' } }
  },
  // Tabs: matching triggers, differing triggers, and a variant without a list frame.
  {
    op: 'fromSpec',
    owner: tabsOwner,
    spec: { kind: 'tabs', values: { value: 'Tabs' }, parts: { list: 'List' } }
  },
  {
    op: 'fromSpec',
    owner: mismatchedTabsOwner,
    spec: { kind: 'tabs', values: { value: 'Tabs' }, parts: { list: 'List' } }
  },
  {
    op: 'fromSpec',
    owner: missingListOwner,
    spec: { kind: 'tabs', values: { value: 'Tabs' }, parts: { list: 'List' } }
  },
  {
    op: 'fromSpec',
    owner: tabsOwner,
    spec: { kind: 'tabs', values: { value: 'Missing' }, parts: { list: 'List' } }
  },
  // `validateChoiceValues` on a stored behaviour.
  {
    op: 'validate',
    owner: tabsOwner,
    behaviour: {
      kind: 'tabs',
      booleans: { value: { propertyId: 'tabs-value' } },
      texts: {},
      numbers: {},
      parts: { list: 'tabs-list' }
    }
  },
  {
    op: 'validate',
    owner: mismatchedTabsOwner,
    behaviour: {
      kind: 'tabs',
      booleans: { value: { propertyId: 'tabs-value' } },
      texts: {},
      numbers: {},
      parts: { list: 'tabs-list' }
    }
  },
  {
    op: 'validate',
    owner: tabsOwner,
    behaviour: { kind: 'button', booleans: {}, texts: {}, numbers: {}, parts: {} }
  },
  // Missing pieces and invalid scripts.
  { op: 'fromSpec', spec: { kind: 'button' } },
  { op: 'fromSpec', owner: { type: 'COMPONENT' } },
  { op: 'fromSpec', owner: { type: 'COMPONENT' }, spec: { kind: 'nope' } },
  { op: 'fromSpec', owner: { type: 'COMPONENT' }, spec: {} },
  { op: 'validate', owner: tabsOwner },
  '',
  '{}',
  '{"op":"nope"}',
  '{"op":"empty"}',
  '{"op":"fromSpec","owner":{"type":"NOPE"}}',
  '{"op":"fromSpec","owner":{"type":"COMPONENT","properties":[{"id":"p","name":"x","type":"NOPE"}]}}',
  '{"op":"fromSpec","owner":{"type":"COMPONENT","variants":[{"name":"v","children":[{"type":"NOPE"}]}]}}'
]

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runBehaviourScript', args: [JSON.stringify(script)] })
)
const out = `${ROOT}/rust/parity/scene-graph/behaviours-inputs.jsonl`
writeFileSync(out, lines.join('\n') + '\n')
console.log(`${out}: ${lines.length}`)
