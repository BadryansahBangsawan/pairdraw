/**
 * Parity driver for the stateful React component generator (`export/components/react/**`) and
 * the parts of it a JSON bridge cannot carry directly: a live `MarkupUses`, the WeakMap the
 * layer ids live in, and in-place mutation.
 *
 * A model crosses as the serialized shape the components driver compares (`componentModel`'s
 * output): styles, tree with its bindings, choice/range/text, props, and an item model. Each op
 * builds the same `MarkupUses` `reactComponent` builds, runs the named function, and returns
 * what the Rust port returns: markup nodes without the WeakMap's layer markers, and a prepended
 * declaration's final tree.
 */
import { es, jsx } from '@pairdraw/emit'

import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { componentClasses } from '../../../packages/dom-css/src/export/components/styling.ts'
import { iconNamer, type IconDrawing } from '../../../packages/dom-css/src/export/components/icons.ts'
import {
  drawing,
  elementLayers,
  moduleClass,
  type MarkupUses
} from '../../../packages/dom-css/src/export/components/react/shared.ts'
import {
  inputElement,
  kindParameters,
  partAttributes,
  prepend
} from '../../../packages/dom-css/src/export/components/react/fields.ts'
import {
  parameters,
  propsType,
  reactImport,
  valueArg
} from '../../../packages/dom-css/src/export/components/react/props.ts'
import { PRIMITIVE, RADIX } from '../../../packages/dom-css/src/export/components/react/radix.ts'
import { reactComponent } from '../../../packages/dom-css/src/export/components/react/index.ts'
import type {
  ComponentElement,
  ComponentModel,
  ComponentNode
} from '../../../packages/dom-css/src/export/components/model.ts'
import type { StateElement, StateNode, StateRule } from '../../../packages/dom-css/src/behaviours/states/types.ts'

type Style = Record<string, string>

const ICONIFY = 'IconifyIcon'

const styleOf = (value: unknown): Style => {
  const out: Style = {}
  if (!isRecord(value)) return out
  for (const [property, item] of Object.entries(value)) if (typeof item === 'string') out[property] = item
  return out
}

const ruleOf = (value: unknown): StateRule => {
  const rule = isRecord(value) ? value : {}
  return {
    conditions: (Array.isArray(rule.conditions) ? rule.conditions : []) as StateRule['conditions'],
    ...(typeof rule.on === 'string' ? { on: elementOf({ key: rule.on }) } : {}),
    ...(typeof rule.pseudo === 'string' ? { pseudo: rule.pseudo as StateRule['pseudo'] } : {}),
    style: styleOf(rule.style)
  }
}

function elementOf(value: unknown): StateElement {
  const spec = isRecord(value) ? value : {}
  const children = Array.isArray(spec.children) ? spec.children : []
  return {
    type: 'element',
    key: typeof spec.key === 'string' ? spec.key : '',
    kind: typeof spec.kind === 'string' ? spec.kind : undefined,
    name: typeof spec.name === 'string' ? spec.name : '',
    tagName: typeof spec.tagName === 'string' ? spec.tagName : 'div',
    attrs: styleOf(spec.attrs),
    base: styleOf(spec.base),
    rules: (Array.isArray(spec.rules) ? spec.rules : []).map(ruleOf),
    children: children.map((child) =>
      typeof child === 'string' ? { type: 'text', text: child } : elementOf(child)
    ) as StateNode[]
  }
}

function nodeOf(value: unknown): ComponentNode {
  const spec = isRecord(value) ? value : {}
  const children = Array.isArray(spec.children) ? spec.children : []
  const layerId = typeof spec.layerId === 'string' ? spec.layerId : undefined
  const className = typeof spec.className === 'string' ? spec.className : ''
  if (spec.type === 'text') return { type: 'text', value: typeof spec.value === 'string' ? spec.value : '' }
  if (spec.type === 'textProp') return { type: 'textProp', name: typeof spec.name === 'string' ? spec.name : '' }
  if (spec.type === 'input') return { type: 'input', className, ...(layerId === undefined ? {} : { layerId }) }
  if (spec.type === 'reference') {
    return {
      type: 'reference',
      component: typeof spec.component === 'string' ? spec.component : '',
      className,
      props: Array.isArray(spec.props) ? spec.props : [],
      model: typeof spec.model === 'string' ? spec.model : null,
      ...(layerId === undefined ? {} : { layerId })
    } as never
  }
  if (spec.type === 'icon') {
    return {
      type: 'icon',
      icon: typeof spec.icon === 'string' ? spec.icon : '',
      className,
      ...(layerId === undefined ? {} : { layerId })
    }
  }
  return {
    type: 'element',
    part: typeof spec.part === 'string' ? spec.part : null,
    tag: typeof spec.tag === 'string' ? spec.tag : 'div',
    className,
    attrs: styleOf(spec.attrs),
    bindings: Array.isArray(spec.bindings) ? spec.bindings : [],
    ...(typeof spec.shownBy === 'string' ? { shownBy: spec.shownBy } : {}),
    ...(typeof spec.slot === 'string' ? { slot: spec.slot } : {}),
    ...(layerId === undefined ? {} : { layerId }),
    ...(typeof spec.value === 'string' ? { value: spec.value } : {}),
    ...(spec.shader === undefined ? {} : { shader: spec.shader }),
    children: children.map(nodeOf)
  } as ComponentElement
}

const argsOf = (value: unknown): ComponentModel['args'] => {
  const spec = isRecord(value) ? value : {}
  const booleans = new Map<string, { name: string; on: string; off: string }>()
  for (const item of Array.isArray(spec.booleans) ? spec.booleans : []) {
    if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) continue
    booleans.set(item[0], {
      name: typeof item[1].name === 'string' ? item[1].name : '',
      on: typeof item[1].on === 'string' ? item[1].on : '',
      off: typeof item[1].off === 'string' ? item[1].off : ''
    })
  }
  return {
    booleans,
    ...(isRecord(spec.states) ? { states: spec.states } : {}),
    ...(isRecord(spec.filled) ? { filled: spec.filled } : {})
  } as never
}

function modelOf(value: unknown): ComponentModel {
  const spec = isRecord(value) ? value : {}
  const styles = isRecord(spec.styles) ? spec.styles : {}
  return {
    name: typeof spec.name === 'string' ? spec.name : '',
    kind: (typeof spec.kind === 'string' ? spec.kind : 'plain') as never,
    styles: {
      name: typeof styles.name === 'string' ? styles.name : '',
      restId: typeof styles.restId === 'string' ? styles.restId : '',
      root: elementOf(styles.root)
    },
    tree: nodeOf(spec.tree) as never,
    model: typeof spec.model === 'string' ? spec.model : null,
    choice: isRecord(spec.choice) ? (spec.choice as never) : null,
    range: isRecord(spec.range) ? (spec.range as never) : null,
    text: isRecord(spec.text) ? (spec.text as never) : null,
    valueProp: spec.valueProp === true,
    item: isRecord(spec.item) ? modelOf(spec.item) : null,
    disabled: spec.disabled === true,
    props: Array.isArray(spec.props) ? spec.props : [],
    texts: Array.isArray(spec.texts) ? spec.texts : [],
    booleans: Array.isArray(spec.booleans) ? spec.booleans : [],
    slots: Array.isArray(spec.slots) ? spec.slots : [],
    args: argsOf(spec.args)
  } as never
}

/** The `MarkupUses` `reactComponent` builds for a model. */
function usesOf(model: ComponentModel, styling = 'css', icons = 'iconify'): MarkupUses {
  const radix = RADIX[model.kind]
  const classOf = componentClasses(model, styling as never)
  return {
    component: model,
    classOf: (className: string) =>
      styling === 'css' ? moduleClass(className) : es.string(classOf(className)),
    kind: model.kind,
    choice: model.choice,
    components: new Set<string>(),
    layers: new WeakMap(),
    icons: false,
    iconPackage: icons as never,
    iconImports: [],
    nameIcon: iconNamer(model, [
      ICONIFY,
      'styles',
      `${model.name}Props`,
      ...(radix ? [radix.namespace, PRIMITIVE(radix.namespace)] : [])
    ]),
    shaders: new Set<string>()
  }
}

const nodeJson = (value: unknown): unknown => {
  const out = JSON.parse(JSON.stringify(value)) as unknown
  return out
}

/** `runReactScript`: one op per script. */
export async function runReactScript(script: string): Promise<string> {
  let op: Record<string, unknown>
  try {
    op = JSON.parse(script) as Record<string, unknown>
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const name = typeof op.op === 'string' ? op.op : ''
    const model = modelOf(op.model)
    if (name === 'kindParameters') return encode(kindParameters(model))
    if (name === 'propsType') return encode(propsType(model))
    if (name === 'parameters') return encode(parameters(model))
    if (name === 'valueArg') {
      return encode(valueArg(model.kind, model.model))
    }
    if (name === 'reactImport') {
      return encode(
        reactImport({
          state: op.state === true,
          props: op.props === true,
          slots: op.slots === true
        })
      )
    }
    const styling = typeof op.styling === 'string' ? op.styling : 'css'
    const icons = typeof op.icons === 'string' ? op.icons : 'iconify'
    if (name === 'partAttributes') {
      const uses = usesOf(model, styling, icons)
      return encode(partAttributes(nodeOf(op.node) as never, uses))
    }
    if (name === 'inputElement') {
      const uses = usesOf(model, styling, icons)
      const className = typeof op.className === 'string' ? op.className : ''
      const depth = typeof op.depth === 'number' ? op.depth : 1
      return encode(inputElement(className, uses, depth))
    }
    if (name === 'drawing' || name === 'elementLayers') {
      const uses = usesOf(model, styling, icons)
      const nodes = (Array.isArray(op.nodes) ? op.nodes : []).map((item) => item as never)
      const layerIds = (Array.isArray(op.layerIds) ? op.layerIds : []).map((item) =>
        typeof item === 'string' ? item : undefined
      )
      const drawn = nodes.map((node, index) => drawing(node, layerIds[index], uses))
      const program = es.array(drawn)
      return encode({
        nodes: nodeJson(drawn),
        layers: elementLayers(program, uses.layers)
      })
    }
    if (name === 'prepend') {
      const declaration = nodeJson(op.declaration) as never
      const statements = (Array.isArray(op.statements) ? op.statements : []) as never[]
      prepend(declaration, statements)
      return encode(declaration)
    }
    if (name === 'reactComponent') {
      const generated = await reactComponent(model, {
        styling: styling as never,
        icons: icons as never
      })
      return encode({
        files: generated.files.map((file) => ({
          path: file.path,
          content: file.content,
          ...(file.layerIds === undefined ? {} : { layerIds: file.layerIds })
        })),
        entry: generated.entry,
        valueArg: generated.valueArg,
        ...(generated.valueList === undefined ? {} : { valueList: generated.valueList })
      })
    }
    return JSON.stringify({ error: 'invalid script' })
  } catch (error) {
    const message =
      typeof error === 'object' && error !== null && 'message' in error
        ? String((error as { message: unknown }).message)
        : String(error)
    return JSON.stringify({ error: message })
  }
}
