/**
 * Parity driver for the design-jsx graph-taking exports the renderer port unblocked:
 * `elementOverrides`, `bindProperties`, `inferComponentSetProperties`,
 * `applyVariableDefinitions`, `rekaExport`, `selectionToJSX`, `sceneNodeToJSX`,
 * `renderStickyNode`, `renderShapeNode`, `renderConnectorNode` and `renderTree`.
 *
 * The script is `{"nodes": [...], "op": {...}, "seed"?: number}`: `nodes` builds a fresh graph
 * in order (`key`, `type`, `parent` alias, `fields`), then one op runs. `seed` pins
 * `crypto.getRandomValues` so component property ids are reproducible (default 20261212).
 * Results are canonical JSON; errors are the thrown `.message`.
 */
import * as v from 'valibot'

import { SceneGraph } from '@pairdraw/scene-graph'
import { jsxNodeFields } from '../../../packages/design-jsx/src/fields.ts'
import { reconcileRenderedLayers } from '../../../packages/design-jsx/src/reconcile.ts'
import {
  designJSXElement,
  sceneNodeAttributes,
  selectionToJSXWithLayers
} from '../../../packages/design-jsx/src/export/index.ts'
import { encodeNode } from '../scene-graph/core.ts'
import { checkNodeFields } from '../scene-graph/types/check.ts'
import type { NodeType, SceneNode } from '@pairdraw/scene-graph'
import { bindProperties, inferComponentSetProperties, property } from '../../../packages/design-jsx/src/component-properties.ts'
import { rekaExport } from '../../../packages/design-jsx/src/export/behaviours.ts'
import { selectionToJSX, sceneNodeToJSX } from '../../../packages/design-jsx/src/export/index.ts'
import { renderConnectorNode } from '../../../packages/design-jsx/src/connectors.ts'
import { elementOverrides, renderRoots, renderTree } from '../../../packages/design-jsx/src/renderer.ts'
import {
  applyVariableDefinitions,
  bindVariableProp,
  resolveForLayer
} from '../../../packages/design-jsx/src/variables/graph.ts'
import { prepareScalarBindings } from '../../../packages/design-jsx/src/scalar-bindings.ts'
import { renderShapeNode } from '../../../packages/design-jsx/src/shapes-with-text.ts'
import { renderStickyNode } from '../../../packages/design-jsx/src/stickies.ts'
import { ref } from '../../../packages/design-jsx/src/refs.ts'
import { placeVectorPaths } from '../../../packages/design-jsx/src/overrides/vector.ts'
import { bindInput, bindPart, createScope, finishRoot } from '../../../packages/design-jsx/src/behaviours/index.ts'
import { createCooperativeRender } from '../../../packages/design-jsx/src/cooperative.ts'
import { emitPadding } from '../../../packages/design-jsx/src/export/helpers.ts'
import { designJSXHelpers } from '../../../packages/design-jsx/src/helpers.ts'
import { createDesignJSXRenderer } from '../../../packages/design-jsx/src/render.ts'
import { isVariableInput } from '../../../packages/design-jsx/src/variables/index.ts'
import { parseJSXAttributes } from '../../../packages/design-jsx/src/attributes.ts'
import type { TreeNode } from '../../../packages/design-jsx/src/tree.ts'

const NODE_TYPES = [
  'CANVAS',
  'FRAME',
  'RECTANGLE',
  'ROUNDED_RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'LINE',
  'STAR',
  'POLYGON',
  'VECTOR',
  'BOOLEAN_OPERATION',
  'GROUP',
  'SECTION',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'CONNECTOR',
  'SHAPE_WITH_TEXT',
  'STICKY',
  'SLICE',
  'SCRIPT'
] as const

const nodeSchema = v.object({
  key: v.string(),
  type: v.picklist(NODE_TYPES),
  parent: v.optional(v.nullable(v.string())),
  fields: v.optional(v.record(v.string(), v.unknown()))
})

const scriptSchema = v.object({
  nodes: v.optional(v.array(nodeSchema)),
  variables: v.optional(v.unknown()),
  op: v.record(v.string(), v.unknown()),
  seed: v.optional(v.number())
})

const services = {
  icon: async () => null,
  svg: () => null,
  createArtwork: () => {
    throw new Error('createArtwork needs the renderer host')
  },
  layout: () => {
    throw new Error('layout needs the renderer host')
  },
  vectorBounds: () => {
    throw new Error('vectorBounds needs the renderer host')
  }
}

const VAR_SYMBOL = Symbol.for('pairdraw.variable')
const MODE_SYMBOL = Symbol.for('pairdraw.variable-mode')

/** The handles the script carries as markers: `$property`, `$ref`, `$var` and `$mode`. */
function revive(value: unknown, refs: Map<string, ReturnType<typeof ref>> = new Map()): unknown {
  if (Array.isArray(value)) return value.map((item) => revive(item, refs))
  if (!value || typeof value !== 'object') return value
  const record = value as Record<string, unknown>
  if (record.$property && typeof record.$property === 'object') {
    const handle = record.$property as { name?: unknown; defaultValue?: unknown }
    return property(handle.name as string, handle.defaultValue as never)
  }
  if (typeof record.$ref === 'string') {
    const found = refs.get(record.$ref)
    if (found) return found
    const created = ref()
    refs.set(record.$ref, created)
    return created
  }
  if (typeof record.$var === 'string') {
    return Object.freeze({ [VAR_SYMBOL]: true, name: record.$var, collection: revive(record.collection, refs) })
  }
  if (typeof record.$mode === 'string') {
    return Object.freeze({ [MODE_SYMBOL]: true, name: record.$mode, collection: revive(record.collection, refs) })
  }
  return Object.fromEntries(Object.entries(record).map(([key, item]) => [key, revive(item, refs)]))
}

function seededGetRandomValues(seed: number): (view: ArrayBufferView) => void {
  let state = seed >>> 0
  return (view) => {
    const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength)
    for (let i = 0; i < bytes.length; i++) {
      state = (state + 0x6d2b79f5) >>> 0
      let t = state
      t = Math.imul(t ^ (t >>> 15), t | 1)
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      bytes[i] = (t ^ (t >>> 14)) & 0xff
    }
  }
}

function canonicalJSON(value: unknown): string {
  const canonical = (item: unknown): unknown => {
    if (Array.isArray(item)) return item.map(canonical)
    if (item && typeof item === 'object') {
      const record = item as Record<string, unknown>
      return Object.fromEntries(
        Object.keys(record)
          .sort()
          .filter((key) => record[key] !== undefined)
          .map((key) => [key, canonical(record[key])])
      )
    }
    return item
  }
  return JSON.stringify(canonical(value))
}

/** Whether `value` is a tree node the renderer can read: type, props, children. */
function isTreeNode(value: unknown): boolean {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const record = value as Record<string, unknown>
  if (typeof record.type !== 'string') return false
  if (!record.props || typeof record.props !== 'object' || Array.isArray(record.props)) return false
  if (!Array.isArray(record.children)) return false
  return record.children.every(
    (child) => typeof child === 'string' || isTreeNode(child)
  )
}

/** A variable value is a color, a number, a boolean, or an alias marker. */
function validVariableValue(value: unknown): boolean {
  if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') return true
  if (!value || typeof value !== 'object') return false
  const record = value as Record<string, unknown>
  if ('$var' in record) return validVariableDefinitions(value)
  return ['r', 'g', 'b', 'a'].every(
    (key) => typeof record[key] === 'number' && Number.isFinite(record[key])
  )
}

/** A `$property` handle names its property; a rename is not a handle. */
function validPropertyHandles(value: unknown): boolean {
  if (Array.isArray(value)) return value.every(validPropertyHandles)
  if (!value || typeof value !== 'object') return true
  const record = value as Record<string, unknown>
  if ('$property' in record) {
    const handle = record.$property
    return !!handle && typeof handle === 'object' && typeof (handle as Record<string, unknown>).name === 'string'
  }
  return Object.values(record).every(validPropertyHandles)
}

/** Color objects in a tree carry four finite numbers; anything else is not a color. */
function validColors(value: unknown): boolean {
  if (Array.isArray(value)) return value.every(validColors)
  if (!value || typeof value !== 'object') return true
  const record = value as Record<string, unknown>
  if (['r', 'g', 'b', 'a'].some((key) => key in record)) {
    return ['r', 'g', 'b', 'a'].every(
      (key) => typeof record[key] === 'number' && Number.isFinite(record[key])
    )
  }
  return Object.values(record).every(validColors)
}

/** Every `$var` marker names a collection whose modes each hold a `values` object. */
function validVariableDefinitions(value: unknown): boolean {
  if (Array.isArray(value)) return value.every(validVariableDefinitions)
  if (!value || typeof value !== 'object') return true
  const record = value as Record<string, unknown>
  if ('$var' in record && 'collection' in record) {
    if (typeof record.$var !== 'string') return false
    const collection = record.collection as Record<string, unknown> | null
    if (!collection || typeof collection.name !== 'string' || !Array.isArray(collection.modes))
      return false
    return collection.modes.every(
      (mode) =>
        !!mode &&
        typeof mode === 'object' &&
        typeof (mode as Record<string, unknown>).name === 'string' &&
        !!(mode as Record<string, unknown>).values &&
        typeof (mode as Record<string, unknown>).values === 'object' &&
        !Array.isArray((mode as Record<string, unknown>).values) &&
        Object.values((mode as Record<string, unknown>).values as Record<string, unknown>).every(
          validVariableValue
        )
    )
  }
  return Object.values(record).every(validVariableDefinitions)
}

function lookupComponent(graph: SceneGraph, nameOrId: string): string | undefined {
  const byId = graph.getNode(nameOrId)
  if (byId?.type === 'COMPONENT' || byId?.type === 'COMPONENT_SET') return byId.id
  const all = [...graph.getAllNodes()].filter((node) => node.name === nameOrId)
  return [...all.filter((node) => node.type === 'COMPONENT'), ...all.filter((node) => node.type === 'COMPONENT_SET')][0]
    ?.id
}

function nodeOf(graph: SceneGraph, ids: Map<string, string>, key: unknown): SceneNode {
  if (typeof key !== 'string') throw new Error('invalid script')
  const id = ids.get(key) ?? key
  const node = graph.getNode(id)
  if (!node) throw new Error(`no node "${key}"`)
  return node
}

export async function runExtraOpsScript(script: string): Promise<string> {
  let parsed: v.InferOutput<typeof scriptSchema>
  try {
    const result = v.safeParse(v.pipe(v.string(), v.parseJson(), scriptSchema), script)
    if (!result.success) return JSON.stringify({ error: 'invalid script' })
    parsed = result.output
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  const ids = new Map<string, string>()
  const fill = seededGetRandomValues(parsed.seed ?? 20261212)
  const original = globalThis.crypto.getRandomValues
  globalThis.crypto.getRandomValues = ((view: ArrayBufferView) => {
    if (view) fill(view)
    return view
  }) as Crypto['getRandomValues']
  try {
    const page = graph.getPages()[0]
    for (const node of parsed.nodes ?? []) {
      if (node.fields && checkNodeFields(node.fields) !== null)
        return JSON.stringify({ error: 'invalid script' })
      if (node.parent && !ids.has(node.parent))
        return JSON.stringify({ error: 'invalid script' })
      const parent = node.parent ? (ids.get(node.parent) as string) : page.id
      const created = graph.createNode(node.type as NodeType, parent, node.fields as never)
      ids.set(node.key, created.id)
    }
    if (parsed.variables) {
      if (!isTreeNode(parsed.variables)) return JSON.stringify({ error: 'invalid script' })
      applyVariableDefinitions(graph, revive(parsed.variables) as TreeNode)
    }
    const findVariable = (name: string): string | undefined =>
      [...graph.variables.values()].find((variable) => variable.name === name)?.id
    const result = (value: unknown) =>
      JSON.stringify({ ok: { value, nodes: [...graph.getAllNodes()].map((node) => encodeNode(node)) } })
    const op = parsed.op
    const name = op.name
    if (
      op.tree !== undefined &&
      (!isTreeNode(op.tree) || !validVariableDefinitions(op.tree) || !validColors(op.tree))
    )
      return JSON.stringify({ error: 'invalid script' })
    if (
      op.tree === undefined &&
      [
        'applyVariableDefinitions',
        'elementOverrides',
        'renderStickyNode',
        'renderShapeNode',
        'renderConnectorNode',
        'renderTree',
        'renderRoots'
      ].includes(name)
    )
      return JSON.stringify({ error: 'invalid script' })
    switch (name) {
      case 'rekaExport': {
        const out = rekaExport(graph, nodeOf(graph, ids, op.id))
        if (!out) return result(null)
        return result(
          canonicalJSON({
            tags: [...out.tags],
            props: [...out.props].map(([key, props]) => [key, props]),
            flatten: [...out.flatten]
          })
        )
      }
      case 'selectionToJSX':
        return result(selectionToJSX((op.ids as string[]) ?? [], graph))
      case 'placeVectorPaths': {
        const node = nodeOf(graph, ids, op.id)
        placeVectorPaths(graph, node, revive(op.props) as Record<string, unknown>, () =>
          op.bounds as never
        )
        return result(null)
      }
      case 'bindPart': {
        const owner = nodeOf(graph, ids, op.owner)
        const frame = nodeOf(graph, ids, op.frame)
        const scope = createScope(op.kind as never, owner.id)
        bindPart(graph, scope, frame, op.part as string)
        return result(null)
      }
      case 'bindInput': {
        const owner = nodeOf(graph, ids, op.owner)
        const text = nodeOf(graph, ids, op.text)
        const scope = createScope(op.kind as never, owner.id)
        bindInput(graph, scope, text, op.value as string, op.propertyName as string)
        return result(null)
      }
      case 'finishRoot': {
        const owner = nodeOf(graph, ids, op.owner)
        const scope = createScope(op.kind as never, owner.id)
        finishRoot(graph, scope, revive(op.props) as Record<string, unknown>)
        return result(null)
      }
      case 'resolveForLayer': {
        const variableId = findVariable(op.variable as string)
        if (!variableId) return JSON.stringify({ error: `no variable ${String(op.variable)}` })
        const parentId = nodeOf(graph, ids, op.parent).id
        const out = resolveForLayer(graph, variableId, parentId, op.modes as never)
        return result(out === undefined ? null : canonicalJSON(out))
      }
      case 'bindVariableProp': {
        const parentId = nodeOf(graph, ids, op.parent).id
        const target = revive(op.target) as Record<string, unknown>
        const bindings = (op.bindings ?? {}) as Record<string, string>
        bindVariableProp(
          graph,
          target,
          bindings,
          op.key as string,
          op.field as string,
          { parentId, modes: op.modes as never }
        )
        return result(canonicalJSON({ target, bindings }))
      }
      case 'prepareScalarBindings': {
        const parentId = nodeOf(graph, ids, op.parent).id
        const props = revive(op.props) as Record<string, unknown>
        const bindings = (op.bindings ?? {}) as Record<string, string>
        prepareScalarBindings(graph, props, bindings, Boolean(op.isText), (variableId) =>
          resolveForLayer(graph, variableId, parentId, op.modes as never)
        )
        return result(canonicalJSON({ props, bindings }))
      }
      case 'reconcileRenderedLayers': {
        const existing = (op.existing as string[]).map((key) => nodeOf(graph, ids, key).id)
        const rendered = (op.rendered as string[]).map((key) => nodeOf(graph, ids, key).id)
        const out = reconcileRenderedLayers(graph, existing, rendered)
        return result(canonicalJSON({ rootIds: out.rootIds, ids: Object.fromEntries(out.ids) }))
      }
      case 'selectionToJSXWithLayers': {
        const out = selectionToJSXWithLayers((op.ids as string[]) ?? [], graph, {
          declarations: op.declarations === undefined ? true : Boolean(op.declarations)
        })
        return result(canonicalJSON(out))
      }
      case 'sceneNodeAttributes': {
        const out = sceneNodeAttributes(nodeOf(graph, ids, op.id).id, graph)
        return result(out === null ? null : canonicalJSON(out))
      }
      case 'designJSXElement': {
        const out = designJSXElement(nodeOf(graph, ids, op.id).id, graph)
        return result(out === null ? null : canonicalJSON(out))
      }
      case 'sceneNodeToJSX':
        return result(sceneNodeToJSX(nodeOf(graph, ids, op.id).id, graph))
      case 'applyVariableDefinitions':
        applyVariableDefinitions(graph, revive(op.tree) as TreeNode)
        return result(null)
      case 'bindProperties': {
        if (!op.props || typeof op.props !== 'object' || Array.isArray(op.props))
          return JSON.stringify({ error: 'invalid script' })
        if (!validPropertyHandles(op.props)) return JSON.stringify({ error: 'invalid script' })
        const parent = nodeOf(graph, ids, op.parent)
        const bound = bindProperties(
          graph,
          revive(op.props) as never,
          op.nodeType as never,
          parent.id,
          (name) => lookupComponent(graph, name)
        )
        return result(canonicalJSON(bound))
      }
      case 'inferComponentSetProperties':
        inferComponentSetProperties(graph, nodeOf(graph, ids, op.id).id)
        return result(null)
      case 'elementOverrides': {
        const parent = nodeOf(graph, ids, op.parent)
        const out = elementOverrides(graph, op.nodeType as never, revive(op.tree) as TreeNode, parent.id)
        return result(canonicalJSON(out))
      }
      case 'renderStickyNode':
      case 'renderShapeNode':
      case 'renderConnectorNode': {
        const parent = nodeOf(graph, ids, op.parent)
        const tree = revive(op.tree) as TreeNode
        const layer = (revive(op.layer) as never) ?? {}
        const created =
          name === 'renderStickyNode'
            ? renderStickyNode(graph, tree, parent.id, layer)
            : name === 'renderShapeNode'
              ? renderShapeNode(graph, tree, parent.id, layer)
              : renderConnectorNode(graph, tree, parent.id, layer)
        return result(created.id)
      }
      case 'jsxNodeFields': {
        if (!(NODE_TYPES as readonly string[]).includes(op.nodeType as string))
          return JSON.stringify({ error: 'invalid script' })
        const parentId = op.parent ? nodeOf(graph, ids, op.parent).id : graph.getPages()[0].id
        const attributes = (op.attributes as Array<{ name: string; source: string }>) ?? []
        return result(canonicalJSON(jsxNodeFields(graph, op.nodeType as NodeType, attributes, parentId)))
      }
      case 'renderRoots': {
        const rendered = await renderRoots(services, graph, revive(op.tree) as TreeNode, {})
        return result(rendered)
      }
      case 'renderTree': {
        const rendered = await renderTree(services, graph, revive(op.tree) as TreeNode, {
          deferLayout: true,
          ...(op.options as object)
        })
        return result(rendered)
      }
      case 'emitPadding': {
        const [pt, pr, pb, pl] = (op.padding as number[]) ?? [0, 0, 0, 0]
        return result(
          emitPadding(
            { pt, pr, pb, pl },
            (value) => `u${value}`,
            (y, x) => [`y${y}`, `x${x}`],
            (edges) => [`pt${edges.pt}`, `pr${edges.pr}`, `pb${edges.pb}`, `pl${edges.pl}`]
          )
        )
      }
      case 'cooperativeRender': {
        const steps = (op.steps as Array<[number, boolean]>) ?? []
        let clock = 0
        let hidden = false
        let yielded = 0
        const render = createCooperativeRender(
          {
            now: () => clock,
            yield: async () => {
              yielded += 1
            },
            isHidden: () => hidden
          },
          (turn) => turn()
        )
        const due: boolean[] = []
        for (const [now, isHidden] of steps) {
          clock = now
          hidden = isHidden
          const before = yielded
          await render.yieldIfDue()
          due.push(yielded > before)
        }
        return result(due)
      }
      case 'helperWarnings': {
        const name = op.helper as string
        const keys = (op.keys as string[]) ?? []
        const options = Object.fromEntries(keys.map((key) => [key, 1]))
        const warnings: string[] = []
        const helpers = designJSXHelpers(warnings) as unknown as Record<
          string,
          (...args: unknown[]) => unknown
        >
        const call = helpers[name]
        if (!call) return JSON.stringify({ error: 'invalid script' })
        const args: Record<string, unknown[]> = {
          solid: ['#fff', options],
          gradient: ['linear', [], options],
          linearGradient: [[], options],
          radialGradient: [[], options],
          angularGradient: [[], options],
          diamondGradient: [[], options],
          shader: ['#fff', options],
          shaderSource: ['', options],
          dropShadow: [options],
          innerShadow: [options],
          layerBlur: [options],
          backgroundBlur: [options],
          foregroundBlur: [options],
          noise: [options],
          texture: [options],
          defineVars: ['collection', {}, {}],
          defineMode: [{}, 'mode', {}],
          designVar: ['name'],
          designMode: ['collection', 'mode'],
          property: ['name'],
          ref: []
        }
        try {
          call(...(args[name] ?? []))
        } catch {
          // The option check runs before the helper, so its warnings are already recorded.
        }
        return result(warnings)
      }
      case 'parseJSXAttributes':
        return result(parseJSXAttributes(op.source as string))
      case 'isVariableInput':
        return result(isVariableInput(revive(op.value)))
      case 'designRenderer': {
        const renderer = createDesignJSXRenderer(services)
        const rendered = await renderer.renderTree(graph, revive(op.tree) as TreeNode, {
          deferLayout: true,
          ...(op.options as object)
        })
        return result(rendered)
      }
      default:
        return JSON.stringify({ error: 'invalid script' })
    }
  } catch (error) {
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  } finally {
    globalThis.crypto.getRandomValues = original
  }
}
