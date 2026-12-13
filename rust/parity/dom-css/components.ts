/**
 * Parity driver for `packages/dom-css/src/export/components/**` (the helpers, not the framework
 * emitters). A state element crosses as a plain spec: `{key,kind,name,base,rules,children}`, a
 * child is a string (text) or another spec; a rule is `{conditions,on?,pseudo?,style}` with `on`
 * given as the element key.
 */
import { placementOnly, isPlacement } from '../../../packages/dom-css/src/export/components/references.ts'
import {
  activeTriggers,
  slugValues,
  tabParts,
  textOf
} from '../../../packages/dom-css/src/export/components/repeats.ts'
import type {
  StateElement,
  StateNode,
  StateRule
} from '../../../packages/dom-css/src/behaviours/states/types.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith, text, type ExtraOps } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'
import { drawsAsMain } from '../../../packages/dom-css/src/export/components/drawn.ts'
import { componentClasses } from '../../../packages/dom-css/src/export/components/styling.ts'
import { shownText, referenceValues, referencedLayers } from '../../../packages/dom-css/src/export/components/references.ts'
import { groupItems } from '../../../packages/dom-css/src/export/components/groups.ts'
import { componentTree } from '../../../packages/dom-css/src/export/components/tree.ts'
import {
  componentModel,
  type ComponentModel
} from '../../../packages/dom-css/src/export/components/model.ts'
import { layerClassNames } from '../../../packages/dom-css/src/behaviours/states/names.ts'
import {
  drawingImports,
  iconDrawing,
  iconImportDeclarations,
  iconNamer,
  iconPackagesFor,
  isIconPackage,
  type IconDrawing,
  type IconImport
} from '../../../packages/dom-css/src/export/components/icons.ts'
import {
  shaderCSS,
  shaderElements,
  shaderLayer,
  shaderLayers
} from '../../../packages/dom-css/src/export/components/shaders.ts'
import {
  blockRoot,
  freePlacedParts,
  inputLayers,
  inputValue,
  numberInput,
  rangeModel,
  textModel,
  type InputLayers
} from '../../../packages/dom-css/src/export/components/fields.ts'
import {
  booleanProps,
  slotProps,
  textProps
} from '../../../packages/dom-css/src/export/components/properties.ts'

type Style = Record<string, string>

function styleOf(value: unknown): Style {
  const out: Style = {}
  if (!isRecord(value)) return out
  for (const [property, item] of Object.entries(value)) if (typeof item === 'string') out[property] = item
  return out
}

function ruleOf(value: unknown): StateRule {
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
    attrs: {},
    base: styleOf(spec.base),
    rules: (Array.isArray(spec.rules) ? spec.rules : []).map(ruleOf),
    children: children.map((child) => (typeof child === 'string' ? { type: 'text', text: child } : elementOf(child)))
  }
}

function nodeOf(value: unknown): StateNode {
  if (typeof value === 'string') return { type: 'text', text: value }
  return elementOf(value)
}

function serializeNode(node: StateNode): unknown {
  if (node.type === 'text') return node.text
  return serializeElement(node)
}

function serializeComponentNode(node: unknown): unknown {
  const item = node as Record<string, unknown>
  if (item.type === 'text') return { type: 'text', value: item.value }
  if (item.type === 'textProp') return { type: 'textProp', name: item.name }
  if (item.type === 'input') return { type: 'input', className: item.className, ...(item.layerId === undefined ? {} : { layerId: item.layerId }) }
  if (item.type === 'reference') return { type: 'reference', component: item.component, props: item.props, model: item.model, className: item.className, ...(item.layerId === undefined ? {} : { layerId: item.layerId }) }
  if (item.type === 'icon') return { type: 'icon', icon: item.icon, className: item.className, ...(item.layerId === undefined ? {} : { layerId: item.layerId }) }
  return {
    type: 'element',
    part: item.part,
    ...(item.value === undefined ? {} : { value: item.value }),
    tag: item.tag,
    className: item.className,
    ...(item.layerId === undefined ? {} : { layerId: item.layerId }),
    attrs: item.attrs,
    bindings: item.bindings,
    ...(item.shownBy === undefined ? {} : { shownBy: item.shownBy }),
    ...(item.slot === undefined ? {} : { slot: item.slot }),
    ...(item.shader === undefined ? {} : { shader: item.shader }),
    children: ((item.children ?? []) as unknown[]).map(serializeComponentNode)
  }
}

function serializeElement(element: StateElement): unknown {
  return {
    key: element.key,
    ...(element.kind === undefined ? {} : { kind: element.kind }),
    name: element.name,
    base: element.base,
    rules: element.rules.map((rule) => ({
      conditions: rule.conditions,
      ...(rule.on === undefined ? {} : { on: rule.on.key }),
      ...(rule.pseudo === undefined ? {} : { pseudo: rule.pseudo }),
      style: rule.style
    })),
    children: element.children.map(serializeNode)
  }
}

function pairsOf(value: unknown): Array<[string, string]> {
  if (!Array.isArray(value)) return []
  return value.flatMap((item) =>
    Array.isArray(item) && typeof item[0] === 'string' && typeof item[1] === 'string'
      ? [[item[0], item[1]] as [string, string]]
      : []
  )
}

const elementsOf = (value: unknown): StateElement[] => {
  if (!Array.isArray(value)) return []
  return value.filter((key): key is string => typeof key === 'string').map((key) => elementOf({ key }))
}

const stringsOf = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : []

const shaderOf = (value: unknown): unknown => {
  if (!isRecord(value)) return undefined
  return {
    preset: value.preset,
    className: typeof value.className === 'string' ? value.className : '',
    positioned: value.positioned === true
  }
}

const componentNodeOf = (value: unknown): ComponentNode => {
  if (!isRecord(value)) return { type: 'text', value: '' }
  const children = Array.isArray(value.children) ? value.children.map(componentNodeOf) : []
  return {
    type: 'element',
    part: typeof value.part === 'string' ? value.part : null,
    tag: typeof value.tag === 'string' ? value.tag : 'div',
    className: typeof value.className === 'string' ? value.className : '',
    attrs: {},
    bindings: [],
    ...(typeof value.shownBy === 'string' ? { shownBy: value.shownBy } : {}),
    ...(typeof value.slot === 'string' ? { slot: value.slot } : {}),
    ...(typeof value.layerId === 'string' ? { layerId: value.layerId } : {}),
    ...(typeof value.value === 'string' ? { value: value.value } : {}),
    ...(value.shader === undefined ? {} : { shader: shaderOf(value.shader) as never }),
    children
  } as never
}

/** The args a model's references set, in the shape the Rust driver reads. */
const argsOf = (args: ComponentModel['args']): unknown => ({
  booleans: [...args.booleans].map(([property, arg]) => [
    property,
    { name: arg.name, on: arg.on, off: arg.off }
  ]),
  states: args.states
    ? {
        property: args.states.property,
        rest: args.states.rest,
        disabled: args.states.disabled === undefined ? null : args.states.disabled
      }
    : null,
  filled: args.filled
    ? { property: args.filled.property, on: args.filled.on, off: args.filled.off }
    : null
})

const modelJson = (model: ComponentModel): unknown => ({
  name: model.name,
  kind: model.kind,
  styles: {
    name: model.styles.name,
    restId: model.styles.restId,
    root: serializeElement(model.styles.root)
  },
  tree: serializeComponentNode(model.tree),
  model: model.model,
  choice: model.choice,
  range: model.range,
  text: model.text,
  valueProp: model.valueProp,
  item: model.item ? modelJson(model.item) : null,
  disabled: model.disabled,
  props: model.props,
  texts: model.texts,
  booleans: model.booleans,
  slots: model.slots,
  args: argsOf(model.args)
})

const referenceModel = (spec: unknown): ComponentModel => {
  const value = isRecord(spec) ? spec : {}
  return {
    name: typeof value.name === 'string' ? value.name : '',
    kind: 'plain',
    model: typeof value.model === 'string' ? value.model : null,
    valueProp: value.valueProp === true,
    args: {
      booleans: new Map(),
      ...(isRecord(value.states) ? { states: value.states } : {})
    },
    props: [],
    texts: Array.isArray(value.texts) ? value.texts : [],
    booleans: Array.isArray(value.booleans) ? value.booleans : []
  } as never
}

const iconImportJson = (entry: IconImport): unknown => ({
  source: entry.source,
  imported: entry.imported,
  local: entry.local
})

const drawingJson = (drawing: IconDrawing): unknown =>
  drawing.type === 'fontawesome'
    ? {
        type: 'fontawesome',
        import: iconImportJson(drawing.import),
        component: iconImportJson(drawing.component)
      }
    : { type: 'component', import: iconImportJson(drawing.import) }

const iconImportOf = (value: unknown): IconImport => {
  const entry = isRecord(value) ? value : {}
  return {
    source: typeof entry.source === 'string' ? entry.source : '',
    imported: typeof entry.imported === 'string' ? entry.imported : '',
    local: typeof entry.local === 'string' ? entry.local : ''
  }
}

const drawingOf = (value: unknown): IconDrawing => {
  const entry = isRecord(value) ? value : {}
  if (entry.type === 'fontawesome') {
    return {
      type: 'fontawesome',
      import: iconImportOf(entry.import),
      component: iconImportOf(entry.component)
    }
  }
  return { type: 'component', import: iconImportOf(entry.import) }
}

/** A markup tree from a driver spec, references and icons included. */
const treeNodeOf = (value: unknown): unknown => {
  const entry = isRecord(value) ? value : {}
  if (entry.type === 'text') return { type: 'text', value: typeof entry.value === 'string' ? entry.value : '' }
  if (entry.type === 'textProp') return { type: 'textProp', name: typeof entry.name === 'string' ? entry.name : '' }
  if (entry.type === 'input') return { type: 'input', className: typeof entry.className === 'string' ? entry.className : '' }
  if (entry.type === 'reference') {
    return {
      type: 'reference',
      part: null,
      tag: 'div',
      className: typeof entry.className === 'string' ? entry.className : '',
      attrs: {},
      bindings: [],
      props: [],
      model: null,
      component: typeof entry.component === 'string' ? entry.component : '',
      children: []
    }
  }
  return {
    type: 'element',
    part: null,
    tag: 'div',
    className: typeof entry.className === 'string' ? entry.className : '',
    attrs: {},
    bindings: [],
    children: Array.isArray(entry.children) ? entry.children.map(treeNodeOf) : []
  }
}

const componentOps: ExtraOps = (name, op, run) => {
  if (name === 'componentModel') {
    const set = run.graph.getNode(text(op, 'set'))
    if (!set) throw new Error('InvalidOp: "set" must be a layer')
    const references = new Map<string, ComponentModel>()
    if (Array.isArray(op.references)) {
      for (const item of op.references) {
        if (Array.isArray(item) && typeof item[0] === 'string') {
          references.set(item[0], referenceModel(item[1]))
        }
      }
    }
    return encode(
      modelJson(
        componentModel(run.graph, set, {
          ...(typeof op.name === 'string' ? { name: op.name } : {}),
          ...(typeof op.itemName === 'string' ? { itemName: op.itemName } : {}),
          ...(typeof op.itemOf === 'string' ? { itemOf: op.itemOf as never } : {}),
          ...(Array.isArray(op.references) ? { references } : {})
        }) as never
      )
    )
  }
  if (name === 'booleanProps') {
    const set = run.graph.getNode(text(op, 'set'))
    if (!set) throw new Error('InvalidOp: "set" must be a layer')
    const taken = new Set(stringsOf(op.taken))
    const result = booleanProps(run.graph, set, elementsOf(op.elements), taken)
    return encode({
      booleans: result.booleans,
      shownBy: [...result.shownBy].map(([element, prop]) => [element.key, prop])
    })
  }
  if (name === 'slotProps') {
    const set = run.graph.getNode(text(op, 'set'))
    if (!set) throw new Error('InvalidOp: "set" must be a layer')
    const parts = new Map<string, string>()
    for (const item of Array.isArray(op.parts) ? op.parts : []) {
      if (Array.isArray(item) && typeof item[0] === 'string' && typeof item[1] === 'string') parts.set(item[0], item[1])
    }
    const taken = new Set(stringsOf(op.taken))
    const elements = elementsOf(op.elements)
    const byElement = new Map(elements.map((element) => [element.key, element]))
    const partMap = new Map<StateElement, string>()
    for (const [key, part] of parts) {
      const element = byElement.get(key)
      if (element) partMap.set(element, part)
    }
    const result = slotProps(run.graph, set, elements, taken, partMap)
    return encode({
      slots: result.slots,
      slotOf: [...result.slotOf].map(([element, prop]) => [element.key, prop])
    })
  }
  if (name === 'textProps') {
    const set = run.graph.getNode(text(op, 'set'))
    if (!set) throw new Error('InvalidOp: "set" must be a layer')
    const taken = new Set(stringsOf(op.taken))
    const input = typeof op.input === 'string' ? op.input : undefined
    const result = textProps(run.graph, set, elementsOf(op.elements), taken, input)
    return encode({
      texts: result.texts,
      bound: [...result.bound].map(([element, prop]) => [element.key, prop]),
      input: result.input.map((element) => element.key)
    })
  }
  if (name === 'shaderLayers') {
    const rest = text(op, 'rest')
    const elements = elementsOf(op.elements).map((element) => {
      return { ...element, key: element.key } as never
    })
    const found = shaderLayers(run.graph, rest, elements)
    return encode([...found].map(([element, preset]) => [element.key, preset]))
  }
  if (name === 'groupItems') {
    const variants = Array.isArray(op.variants) ? op.variants.filter((id): id is string => typeof id === 'string') : []
    const items = isRecord(op.items) ? elementOf(op.items) : undefined
    const spec = isRecord(op.model) ? op.model : {}
    const model = {
      name: typeof spec.name === 'string' ? spec.name : '',
      kind: 'plain',
      model: typeof spec.model === 'string' ? spec.model : null,
      valueProp: spec.valueProp === true,
      args: { booleans: new Map(), ...(isRecord(spec.states) ? { states: spec.states } : {}) },
      props: [],
      texts: Array.isArray(spec.texts) ? spec.texts : [],
      booleans: []
    } as never
    const result = groupItems(run.graph, variants, items, () => model)
    if (!result) return encode(null)
    return encode({
      item: (result.item as { name: string }).name,
      used: [...result.used].map(([element, layer]) => [element.key, layer]),
      choice: result.choice
    })
  }
  if (name === 'referencedLayers') {
    const root = elementOf(op.element)
    const variants = Array.isArray(op.variants) ? op.variants.filter((id): id is string => typeof id === 'string') : []
    const references = new Map<string, never>()
    for (const item of Array.isArray(op.references) ? op.references : []) {
      if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) continue
      references.set(item[0], { name: typeof item[1].name === 'string' ? item[1].name : '', kind: 'plain' } as never)
    }
    const taken = new Set(stringsOf(op.taken))
    const byKey = new Map<string, StateElement>()
    const collect = (item: StateElement) => {
      byKey.set(item.key, item)
      for (const child of item.children) if (child.type === 'element') collect(child)
    }
    collect(root)
    const takenElements = new Map<StateElement, unknown>()
    for (const key of taken) {
      const element = byKey.get(key)
      if (element) takenElements.set(element, true)
    }
    const used = referencedLayers(run.graph, root, variants, references, takenElements)
    return encode([...used].map(([element, layer]) => [element.key, layer]))
  }
  if (name === 'referenceValues') {
    const instance = run.graph.getNode(text(op, 'instance'))
    if (!instance) throw new Error("Cannot read properties of undefined (reading 'componentPropertyValues')")
    const spec = isRecord(op.model) ? op.model : {}
    const booleans = new Map<string, { name: string; on: string; off: string }>()
    for (const item of Array.isArray(spec.booleansArgs) ? spec.booleansArgs : []) {
      if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) continue
      const name = typeof item[1].name === 'string' ? item[1].name : ''
      const on = typeof item[1].on === 'string' ? item[1].on : ''
      booleans.set(item[0], { name, on, off: '' })
    }
    const component = {
      name: typeof spec.name === 'string' ? spec.name : '',
      kind: 'plain',
      model: typeof spec.model === 'string' ? spec.model : null,
      valueProp: spec.valueProp === true,
      args: {
        booleans,
        ...(isRecord(spec.states) ? { states: spec.states } : {})
      },
      props: Array.isArray(spec.props) ? spec.props : [],
      texts: Array.isArray(spec.texts) ? spec.texts : [],
      booleans: Array.isArray(spec.booleans) ? spec.booleans : []
    } as never
    const result = referenceValues(run.graph, instance, component)
    return encode({ props: result.props, model: result.model })
  }
  if (name === 'shownText') {
    const instance = run.graph.getNode(text(op, 'instance'))
    if (!instance) throw new Error("Cannot read properties of undefined (reading 'componentPropertyAssignments')")
    return encode(shownText(run.graph, instance, text(op, 'property')) ?? null)
  }
  if (name === 'drawsAsMain') {
    const instance = run.graph.getNode(text(op, 'instance'))
    const main = run.graph.getNode(text(op, 'main'))
    return encode(Boolean(instance && main && drawsAsMain(run.graph, instance, main)))
  }
  return variableOps(name, op, run)
}

/** `runComponentsScript`: one op per script. */
export function runComponentsScript(script: string): string {
  let op: Record<string, unknown>
  try {
    op = JSON.parse(script) as Record<string, unknown>
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const name = typeof op.op === 'string' ? op.op : ''
    if (name === 'graph') {
      if (!Array.isArray(op.script)) return JSON.stringify({ error: 'invalid script' })
      return runGraphScriptWith(JSON.stringify(op.script), componentOps)
    }
    if (name === 'inputValue') return encode(inputValue(String(op.kind ?? '')) ?? null)
    if (name === 'rangeModel') {
      const result = rangeModel(String(op.kind ?? '') as never, op.behaviour as never)
      return encode(result ?? null)
    }
    if (name === 'textModel') {
      const definition = isRecord(op.definition) ? (op.definition as { defaultValue?: unknown }) : undefined
      const defaultValue = typeof definition?.defaultValue === 'string' ? definition.defaultValue : undefined
      const filled = isRecord(op.args) && op.args.filled === true
      return encode(textModel(String(op.kind ?? '') as never, definition as never, { filled } as never) ?? null)
    }
    if (name === 'inputLayers') {
      const root = elementOf(op.element)
      const bound = Array.isArray(op.bound) ? op.bound.filter((key): key is string => typeof key === 'string') : []
      const keyIndex = new Map<string, StateElement>()
      const collect = (element: StateElement) => {
        keyIndex.set(element.key, element)
        for (const child of element.children) if (child.type === 'element') collect(child)
      }
      collect(root)
      const layers = bound.flatMap((key) => keyIndex.get(key) ?? [])
      const result = inputLayers(layers)
      return encode(result === null ? null : { element: result.element.key, replaced: result.replaced.map((item) => item.key) })
    }
    if (name === 'numberInput' || name === 'blockRoot' || name === 'freePlacedParts') {
      const root = elementOf(op.element)
      if (name === 'blockRoot') {
        blockRoot(String(op.kind ?? '') as never, root)
        return encode(serializeElement(root))
      }
      if (name === 'freePlacedParts') {
        const pairs = pairsOf(op.parts)
        const keyIndex = new Map<string, StateElement>()
        const collect = (item: StateElement) => {
          keyIndex.set(item.key, item)
          for (const child of item.children) if (child.type === 'element') collect(child)
        }
        collect(root)
        const parts = new Map<StateElement, string>()
        for (const [key, part] of pairs) {
          const element = keyIndex.get(key)
          if (element) parts.set(element, part)
        }
        freePlacedParts(String(op.kind ?? '') as never, parts)
        return encode(serializeElement(root))
      }
      const inputKey = isRecord(op.input) && typeof op.input.element === 'string' ? op.input.element : null
      const byKey = new Map<string, StateElement>()
      const collectInput = (item: StateElement) => {
        byKey.set(item.key, item)
        for (const child of item.children) if (child.type === 'element') collectInput(child)
      }
      collectInput(root)
      const input = inputKey === null ? null : byKey.has(inputKey) ? { element: byKey.get(inputKey) as StateElement, replaced: [] as StateElement[] } : null
      numberInput(input, isRecord(op.range) ? (op.range as never) : null)
      return encode(serializeElement(root))
    }
    if (name === 'shaderLayer') {
      const element = elementOf(op.element)
      const preset = isRecord(op.preset) ? (op.preset as never) : undefined
      return encode(shaderLayer(element as never, String(op.className ?? ''), preset) ?? null)
    }
    if (name === 'shaderElements') {
      const tree = componentNodeOf(op.tree) as never
      return encode(shaderElements(tree).map((element) => element.className))
    }
    if (name === 'shaderCSS') return encode(shaderCSS(componentNodeOf(op.tree) as never))
    if (name === 'componentTree') {
      const node = elementOf(op.element)
      const pairs = (value: unknown): Map<StateElement, string> => {
        const map = new Map<StateElement, string>()
        const byKey = new Map<string, StateElement>()
        const collect = (item: StateElement) => {
          byKey.set(item.key, item)
          for (const child of item.children) if (child.type === 'element') collect(child)
        }
        collect(node)
        for (const [key, text] of pairsOf(value)) {
          const element = byKey.get(key)
          if (element) map.set(element, text)
        }
        return map
      }
      const used = new Map<StateElement, never>()
      const usedByKey = new Map<string, StateElement>()
      const collectUsed = (item: StateElement) => {
        usedByKey.set(item.key, item)
        for (const child of item.children) if (child.type === 'element') collectUsed(child)
      }
      collectUsed(node)
      for (const item of Array.isArray(op.used) ? op.used : []) {
        if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) continue
        const element = usedByKey.get(item[0])
        if (element) used.set(element, item[1] as never)
      }
      const repeated = new Map<StateElement, { part: string; value: string }>()
      for (const item of Array.isArray(op.repeated) ? op.repeated : []) {
        if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) continue
        const element = usedByKey.get(item[0])
        const part = item[1].part
        const value = item[1].value
        if (element && typeof part === 'string' && typeof value === 'string') repeated.set(element, { part, value })
      }
      const layerIds = new Map<string, string>()
      for (const [key, id] of pairsOf(op.layerIds)) layerIds.set(key, id)
      const inputSpec = isRecord(op.input) ? op.input : null
      const labels = {
        parts: pairs(op.parts),
        classes: pairs(op.classes),
        texts: pairs(op.texts),
        used,
        repeated,
        input: inputSpec
          ? {
              element: (usedByKey.get(String(inputSpec.element)) ?? elementOf({ key: String(inputSpec.element) })) as StateElement,
              replaced: (Array.isArray(inputSpec.replaced) ? inputSpec.replaced : [])
                .filter((key): key is string => typeof key === 'string')
                .flatMap((key) => usedByKey.get(key) ?? [])
            }
          : null,
        shownBy: pairs(op.shownBy),
        slotOf: pairs(op.slotOf),
        shaders: new Map(),
        layerOf: (element: StateElement) => layerIds.get(element.key)
      }
      const tree = componentTree(node, labels, [] as never)
      return encode(serializeComponentNode(tree))
    }
    if (name === 'componentClasses') {
      const stylesSpec = isRecord(op.styles) ? op.styles : {}
      const styles = {
        name: typeof stylesSpec.name === 'string' ? stylesSpec.name : '',
        restId: typeof stylesSpec.restId === 'string' ? stylesSpec.restId : '',
        root: elementOf(stylesSpec.root)
      }
      const component = { name: '', kind: 'plain', styles, tree: componentNodeOf(op.tree) } as never
      const resolve = componentClasses(component, String(op.styling ?? 'css') as never)
      const names = [...layerClassNames(styles)].map(([, className]) => className)
      const collect = (node: unknown) => {
        if (!isRecord(node)) return
        if (isRecord(node.shader) && typeof node.shader.className === 'string') names.push(node.shader.className)
        for (const child of Array.isArray(node.children) ? node.children : []) collect(child)
      }
      collect(componentNodeOf(op.tree))
      return encode(Object.fromEntries([...new Set(names)].map((name) => [name, resolve(name)])))
    }
    if (name === 'isIconPackage') return encode(isIconPackage(String(op.value ?? '')))
    if (name === 'iconPackagesFor') return encode(iconPackagesFor(String(op.framework ?? '') as never))
    if (name === 'iconDrawing') {
      const drawing = iconDrawing(
        String(op.icon ?? ''),
        String(op.iconPackage ?? '') as never,
        String(op.framework ?? '') as never
      )
      return encode(drawing ? drawingJson(drawing) : null)
    }
    if (name === 'iconNamer') {
      const spec = isRecord(op.model) ? op.model : {}
      const tree = treeNodeOf(spec.tree)
      const model = {
        name: typeof spec.name === 'string' ? spec.name : '',
        item: typeof spec.itemName === 'string' ? { name: spec.itemName } : null,
        tree
      } as never
      const reserved = Array.isArray(op.reserved)
        ? op.reserved.filter((item): item is string => typeof item === 'string')
        : []
      const name_ = iconNamer(model, reserved)
      const drawings = Array.isArray(op.drawings) ? op.drawings.map(drawingOf) : []
      return encode(drawings.map((drawing) => drawingJson(name_(drawing))))
    }
    if (name === 'iconImportDeclarations') {
      const imports = Array.isArray(op.imports) ? op.imports.map(iconImportOf) : []
      return encode(iconImportDeclarations(imports))
    }
    if (name === 'drawingImports') {
      return encode(drawingImports(drawingOf(op.drawing)).map(iconImportJson))
    }
    if (name === 'isPlacement') return encode(isPlacement(String(op.property ?? '')))
    if (name === 'placementOnly') {
      const element = elementOf(op.element)
      placementOnly(element)
      return encode(serializeElement(element))
    }
    if (name === 'textOf') return encode(textOf(nodeOf(op.node)))
    if (name === 'slugValues') {
      const labels = Array.isArray(op.labels) ? op.labels.filter((label): label is string => typeof label === 'string') : []
      return encode(slugValues(labels))
    }
    if (name === 'tabParts') {
      const root = elementOf(op.element)
      const byKey = new Map<string, StateElement>()
      const collect = (element: StateElement) => {
        byKey.set(element.key, element)
        for (const child of element.children) if (child.type === 'element') collect(child)
      }
      collect(root)
      const parts = new Map<StateElement, string>()
      for (const [key, part] of pairsOf(op.parts)) {
        const element = byKey.get(key)
        if (element) parts.set(element, part)
      }
      const variantOptions = Array.isArray(op.variantOptions)
        ? op.variantOptions.filter((option): option is string => typeof option === 'string')
        : []
      const result = tabParts(parts, variantOptions)
      return encode({
        repeated: [...result.repeated].map(([element, part]) => [element.key, part]),
        choice: result.choice
      })
    }
    if (name === 'activeTriggers') {
      const root = elementOf(op.element)
      const repeated = new Map<string, { part: string; value: string }>(
        (Array.isArray(op.repeated) ? op.repeated : []).flatMap((item) => {
          if (!Array.isArray(item) || typeof item[0] !== 'string' || !isRecord(item[1])) return []
          const part = item[1].part
          const value = item[1].value
          return typeof part === 'string' && typeof value === 'string' ? [[item[0], { part, value }] as [string, { part: string; value: string }]] : []
        })
      )
      const byKey = new Map<string, StateElement>()
      const collect = (element: StateElement) => {
        byKey.set(element.key, element)
        for (const child of element.children) if (child.type === 'element') collect(child)
      }
      collect(root)
      const mapped = new Map<StateElement, { part: string; value: string }>()
      for (const [key, part] of repeated) {
        const element = byKey.get(key)
        if (element) mapped.set(element, part)
      }
      activeTriggers(mapped)
      return encode(serializeElement(root))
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
