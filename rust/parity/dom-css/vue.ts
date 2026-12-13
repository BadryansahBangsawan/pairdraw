import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith, type ExtraOps } from '../scene-graph/core.ts'
import { layerComponents, layerMarkup } from '../../../packages/dom-css/src/export/components/layers.ts'
import { vueComponent } from '../../../packages/dom-css/src/export/components/vue.ts'
import type {
  ComponentElement,
  ComponentModel,
  ComponentNode
} from '../../../packages/dom-css/src/export/components/model.ts'
import type { StateElement, StateNode, StateRule } from '../../../packages/dom-css/src/behaviours/states/types.ts'
import type { SceneGraph } from '@pairdraw/scene-graph'

type Style = Record<string, string>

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

function filesJson(files: { path: string; content: string; layerIds?: (string | null)[] }[]) {
  return files.map((file) => ({
    path: file.path,
    content: file.content,
    ...(file.layerIds === undefined ? {} : { layerIds: file.layerIds })
  }))
}

/** `runVueScript`: one op per script. */
export async function runVueScript(script: string): Promise<string> {
  let op: Record<string, unknown>
  try {
    op = JSON.parse(script) as Record<string, unknown>
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const name = typeof op.op === 'string' ? op.op : ''
    const styling = typeof op.styling === 'string' ? op.styling : 'css'
    const icons = typeof op.icons === 'string' ? op.icons : 'iconify'
    if (name === 'vueComponent') {
      const generated = await vueComponent(modelOf(op.model), {
        styling: styling as never,
        icons: icons as never
      })
      return encode({
        files: filesJson(generated.files),
        entry: generated.entry,
        ...(generated.valueArg === undefined ? {} : { valueArg: generated.valueArg })
      })
    }
    if (name === 'layerComponents' || name === 'layerMarkup') {
      let captured: SceneGraph | undefined
      const capture: ExtraOps = (opName, _op, run) => {
        if (opName === 'captureGraph') captured = run.graph
        return undefined
      }
      const graphScript = [
        ...(Array.isArray(op.script) ? op.script : []),
        { op: 'captureGraph' }
      ]
      runGraphScriptWith(JSON.stringify(graphScript), capture)
      const graph = captured
      if (!graph) return JSON.stringify({ error: 'no graph' })
      const layerIds = (Array.isArray(op.layerIds) ? op.layerIds : []).filter(
        (id): id is string => typeof id === 'string'
      )
      if (name === 'layerComponents') {
        const framework = op.framework === 'react' ? 'react' : 'vue'
        const components = await layerComponents(graph, layerIds, framework, {
          styling: styling as never,
          icons: icons as never
        })
        return encode({
          components: components.map((component) => ({
            name: component.name,
            layerId: component.layerId,
            files: filesJson(component.files)
          }))
        })
      }
      const markup = await layerMarkup(graph, layerIds, {
        styling: styling as never,
        icons: icons as never,
        assetBasePath: typeof op.assetBasePath === 'string' ? op.assetBasePath : undefined
      })
      return encode({
        html: markup.html,
        layerIds: markup.layerIds,
        css: markup.css,
        images: markup.images.map((file) => ({ path: file.path, content: Array.from(file.content) }))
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
