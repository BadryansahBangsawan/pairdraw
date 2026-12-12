/**
 * Parity driver for the SceneGraph-taking exports of `packages/dom-css/src` as named `fn` ops on
 * the Rust SceneGraph (lane D). Every S1, S3, S4 and S6 operation runs as in
 * `rust/parity/pen/ops.ts` (chained `instanceOps`, then `variableOps`), so a script builds any
 * graph state, then calls an export on it. The Rust counterpart is `rust/dom-css-graph-rs`.
 *
 * Node arguments are node ids (`id`, `parent`); a style argument is a `style` object of strings
 * the op copies, passes in and returns as it was left. An export that takes a callback uses a named
 * one (`css`: "literal" | "field" | "var").
 */
import type { SceneGraph, SceneNode } from '../../../packages/scene-graph/src/graph.ts'
import type { ComponentPropertyDefinition } from '../../../packages/scene-graph/src/types.ts'
import { behaviourArgs } from '../../../packages/dom-css/src/behaviours/args.ts'
import {
  behaviourControls,
  type ControlModel
} from '../../../packages/dom-css/src/behaviours/controls.ts'
import { BUTTON_RESET, INPUT_RESET } from '../../../packages/dom-css/src/behaviours/reset.ts'
import { restLayerOf, stateStyles } from '../../../packages/dom-css/src/behaviours/states/model.ts'
import { layerClassNames } from '../../../packages/dom-css/src/behaviours/states/names.ts'
import { stateStylesToTailwind, stateTailwindClasses } from '../../../packages/dom-css/src/behaviours/states/tailwind.ts'
import type { StateElement } from '../../../packages/dom-css/src/behaviours/states/types.ts'
import { inputValue } from '../../../packages/dom-css/src/export/components/fields.ts'
import { isGroup } from '../../../packages/dom-css/src/export/components/groups.ts'
import { slotProps } from '../../../packages/dom-css/src/export/components/properties.ts'
import { layerKind } from '../../../packages/dom-css/src/behaviours/states/layers.ts'
import { ownerVariants } from '../../../packages/dom-css/src/behaviours/states/model.ts'
import { applyParagraphs } from '../../../packages/dom-css/src/import/text.ts'
import { backgroundPaint } from '../../../packages/dom-css/src/import/background-pictures.ts'
import { applyStacking } from '../../../packages/dom-css/src/import/stacking.ts'
import { variantConditions } from '../../../packages/dom-css/src/behaviours/states/conditions.ts'
import { drawsAsMain } from '../../../packages/dom-css/src/export/components/drawn.ts'
import type { StateElement, StateNode } from '../../../packages/dom-css/src/behaviours/states/types.ts'
import type { ComponentModel } from '../../../packages/dom-css/src/export/components/model.ts'
import {
  placementOnly,
  referenceValues,
  referencedLayers,
  shownText
} from '../../../packages/dom-css/src/export/components/references.ts'
import { collectionVariables } from '../../../packages/dom-css/src/tokens/names.ts'
import {
  applyContainerLayout,
  applyFlowSizing,
  applyGridPlacement,
  applyWrappedAlignContent,
  type FlowKind,
  type ParentFlow
} from '../../../packages/dom-css/src/import/flow.ts'
import { borderWidths } from '../../../packages/dom-css/src/export/css.ts'
import { addGridContainer, addGridPlacement } from '../../../packages/dom-css/src/export/grid.ts'
import {
  addPositioning,
  constraintSizes,
  placement
} from '../../../packages/dom-css/src/export/position.ts'
import { ownLayerName } from '../../../packages/dom-css/src/export/projection.ts'
import { textCaseToCSS, uniformLetterSpacing } from '../../../packages/dom-css/src/export/text.ts'
import { decode, encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  nodeFields,
  optionalBool,
  optionalText,
  runGraphScriptWith,
  text
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

function requireNode(graph: SceneGraph, id: string): SceneNode {
  const node = graph.getNode(id)
  if (!node) throw new InvalidOpError(`unknown node "${id}"`)
  return node
}

/** The node `key` names, or `undefined` when the op has no such field or it is null. */
function optionalNode(graph: SceneGraph, op: Op, key: string): SceneNode | undefined {
  const value = op[key]
  if (value === undefined || value === null) return undefined
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return requireNode(graph, value)
}

function styleOf(op: Op): Record<string, string> {
  const value = op.style
  if (value === undefined) return {}
  if (!isRecord(value)) throw new InvalidOpError('"style" must be an object')
  const style: Record<string, string> = {}
  for (const [key, item] of Object.entries(value)) {
    if (typeof item !== 'string') throw new InvalidOpError('"style" values must be text')
    style[key] = item
  }
  return style
}

type Axis = 'width' | 'height'

function axisOf(op: Op): Axis {
  const axis = op.axis
  if (axis !== 'width' && axis !== 'height') throw new InvalidOpError('"axis" must be width or height')
  return axis
}

type Css = (field: string, literal: string) => string

function namedCss(name: unknown): Css {
  if (name === undefined || name === 'literal') return (_field, literal) => literal
  if (name === 'field') return (field, literal) => `${field}:${literal}`
  if (name === 'var') return (field, literal) => `var(--${field}, ${literal})`
  throw new InvalidOpError(`unknown callback "${String(name)}"`)
}

function nodeList(graph: SceneGraph, op: Op, key: string): SceneNode[] {
  const value = op[key]
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'string'))
    throw new InvalidOpError(`"${key}" must be a list of strings`)
  return value.map((id: string) => requireNode(graph, id))
}

function numbers(op: Op, key: string): number[] {
  const value = decode(op[key])
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'number'))
    throw new InvalidOpError(`"${key}" must be a list of numbers`)
  return value
}

function flowOf(op: Op): FlowKind {
  const flow = op.flow
  if (flow !== 'block' && flow !== 'flex' && flow !== 'grid' && flow !== 'inline')
    throw new InvalidOpError('"flow" must be block, flex, grid or inline')
  return flow
}

function parentFlowOf(op: Op): ParentFlow {
  const flow = op.parentFlow
  if (flow === 'none') return flow
  if (flow !== 'block' && flow !== 'flex' && flow !== 'grid' && flow !== 'inline')
    throw new InvalidOpError('"parentFlow" must be none, block, flex, grid or inline')
  return flow
}

function plainStyle(value: unknown): Record<string, string> {
  if (!isRecord(value)) throw new InvalidOpError('"style" must be an object')
  const style: Record<string, string> = {}
  for (const [key, item] of Object.entries(value)) {
    if (typeof item !== 'string') throw new InvalidOpError('"style" values must be text')
    style[key] = item
  }
  return style
}

function member(value: unknown, what: string): Record<string, unknown> {
  if (!isRecord(value)) throw new InvalidOpError(`${what} must be an object`)
  return value
}

function members(value: unknown, what: string): unknown[] {
  if (!Array.isArray(value)) throw new InvalidOpError(`${what} must be a list`)
  return value
}

function textMember(value: Record<string, unknown>, key: string): string {
  const item = value[key]
  if (typeof item !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return item
}

function boolMember(value: Record<string, unknown>, key: string): boolean {
  const item = value[key]
  if (typeof item !== 'boolean') throw new InvalidOpError(`"${key}" must be a boolean`)
  return item
}

/** A state element as the driver takes it: the fields the references read, the rest fixed. */
function stateElementOf(value: unknown): StateElement {
  const item = member(value, 'an element')
  if (item.type !== 'element') throw new InvalidOpError('an element must have type "element"')
  const kind = item.kind
  if (kind !== undefined && typeof kind !== 'string') throw new InvalidOpError('"kind" must be text')
  return {
    type: 'element',
    key: textMember(item, 'key'),
    kind,
    name: '',
    tagName: 'div',
    attrs: {},
    base: plainStyle(item.base ?? {}),
    rules: members(item.rules ?? [], '"rules"').map((rule) => {
      const entry = member(rule, 'a rule')
      const label = entry.label ?? ''
      if (typeof label !== 'string') throw new InvalidOpError('"label" must be a string')
      return { label, conditions: [], style: plainStyle(entry.style ?? {}) }
    }),
    children: members(item.children ?? [], '"children"').map(stateNodeOf)
  }
}

function stateNodeOf(value: unknown): StateNode {
  const item = member(value, 'a child')
  if (item.type === 'element') return stateElementOf(item)
  if (item.type === 'text') return { type: 'text', text: textMember(item, 'text') }
  throw new InvalidOpError('"type" must be "element" or "text"')
}

/** A generated component as the driver takes it: the fields `referenceValues` reads. */
function componentModelOf(value: unknown): ComponentModel {
  const item = member(value, 'a component')
  const name = textMember(item, 'name')
  const model = item.model
  if (model !== null && typeof model !== 'string') throw new InvalidOpError('"model" must be text or null')
  const valueProp = boolMember(item, 'valueProp')
  const args = member(item.args, '"args"')
  const booleans = new Map(
    members(args.booleans, '"booleans"').map((pair) => {
      const entry = members(pair, 'a boolean arg')
      if (entry.length !== 2 || typeof entry[0] !== 'string')
        throw new InvalidOpError('a boolean arg must be [property, arg]')
      const arg = member(entry[1], 'a boolean arg')
      return [entry[0], { name: textMember(arg, 'name'), on: textMember(arg, 'on'), off: textMember(arg, 'off') }]
    })
  )
  const statesValue = args.states
  let states: { property: string; rest: string; disabled?: string } | undefined
  if (statesValue !== undefined) {
    const entry = member(statesValue, '"states"')
    const disabled = entry.disabled
    if (disabled !== undefined && typeof disabled !== 'string')
      throw new InvalidOpError('"disabled" must be text')
    states = { property: textMember(entry, 'property'), rest: '', ...(disabled === undefined ? {} : { disabled }) }
  }
  const props = members(item.props, '"props"').map((prop) => {
    const entry = member(prop, 'a prop')
    return { name: textMember(entry, 'name'), property: textMember(entry, 'property'), options: [], default: textMember(entry, 'default') }
  })
  const texts = members(item.texts, '"texts"').map((text) => {
    const entry = member(text, 'a text prop')
    return { name: textMember(entry, 'name'), id: textMember(entry, 'id'), property: '', default: textMember(entry, 'default') }
  })
  const flags = members(item.booleans, '"booleans"').map((flag) => {
    const entry = member(flag, 'a boolean prop')
    return { name: textMember(entry, 'name'), id: textMember(entry, 'id'), property: '', default: boolMember(entry, 'default') }
  })
  return { name, model, valueProp, args: { booleans, ...(states ? { states } : {}) }, props, texts, booleans: flags } as unknown as ComponentModel
}

/** A property definition as the driver reports it: the fields the control models read. */
function definitionView(definition: ComponentPropertyDefinition) {
  return {
    id: definition.id,
    name: definition.name,
    type: definition.type,
    defaultValue: definition.defaultValue,
    variantOptions: definition.variantOptions
  }
}

/** A control model with its property definitions projected to `definitionView`. */
function controlView(control: ControlModel): unknown {
  return {
    ...control,
    booleans: Object.fromEntries(
      Object.entries(control.booleans).map(([key, model]) => [
        key,
        { ...model, definition: definitionView(model.definition) }
      ])
    ),
    choice: control.choice && { ...control.choice, definition: definitionView(control.choice.definition) },
    items: control.items.map(controlView)
  }
}


/** A merged state element reduced to the fields the Rust port carries. */
function reducedStateElement(element: StateElement): unknown {
  return {
    key: element.key,
    kind: element.kind ?? null,
    name: element.name,
    tagName: element.tagName,
    attrs: element.attrs,
    base: element.base,
    rules: element.rules.map((rule) => ({ conditions: rule.conditions, style: rule.style })),
    children: element.children.map((child) =>
      child.type === 'text' ? { text: child.text } : reducedStateElement(child)
    )
  }
}

export const domCssOps: ExtraOps = (name, op, run) => {
  const graph = run.graph
  switch (name) {
    case 'stateTailwindClasses': {
      const styles = stateStyles(graph, requireNode(graph, text(op, 'id')))
      if (!styles) return encode(null)
      const variables = op.themeVariables
      if (variables !== undefined && (!Array.isArray(variables) || variables.some((v) => typeof v !== 'string')))
        throw new Error('"themeVariables" must be a list of strings')
      const classes = stateTailwindClasses(styles, { themeVariables: variables as string[] | undefined })
      return encode([...classes].map(([element, name]) => [element.key, name]))
    }
    case 'stateStylesToTailwind': {
      const styles = stateStyles(graph, requireNode(graph, text(op, 'id')))
      if (!styles) return encode(null)
      const variables = op.themeVariables
      if (variables !== undefined && (!Array.isArray(variables) || variables.some((v) => typeof v !== 'string')))
        throw new Error('"themeVariables" must be a list of strings')
      return encode(stateStylesToTailwind(styles, { themeVariables: variables as string[] | undefined }))
    }
    case 'restLayerOf': {
      const styles = stateStyles(graph, requireNode(graph, text(op, 'id')))
      if (!styles) return encode(null)
      const path = op.path
      if (!Array.isArray(path) || path.some((step) => !Number.isInteger(step)))
        throw new Error('"path" must be a list of indexes')
      let element = styles.root
      for (const step of path as number[]) {
        const child = element.children[step]
        if (!child || child.type !== 'element') throw new Error('path leaves the tree')
        element = child
      }
      return encode(restLayerOf(graph, styles, element) ?? null)
    }
    case 'layerClassNames': {
      const styles = stateStyles(graph, requireNode(graph, text(op, 'id')))
      if (!styles) return encode(null)
      return encode([...layerClassNames(styles)].map(([element, name]) => [element.key, name]))
    }
    case 'stateStyles': {
      const styles = stateStyles(graph, requireNode(graph, text(op, 'id')))
      return encode(
        styles && { name: styles.name, restId: styles.restId, root: reducedStateElement(styles.root) }
      )
    }
    case 'borderWidths':
      return encode(borderWidths(requireNode(graph, text(op, 'id'))))
    case 'textCaseToCSS':
      return encode(textCaseToCSS(op.value as SceneNode['textCase']))
    case 'ownLayerName':
      return encode(ownLayerName(requireNode(graph, text(op, 'id'))))
    case 'addGridContainer': {
      const style = styleOf(op)
      addGridContainer(style, requireNode(graph, text(op, 'id')), namedCss(op.css))
      return encode(style)
    }
    case 'addGridPlacement': {
      const style = styleOf(op)
      addGridPlacement(style, requireNode(graph, text(op, 'id')))
      return encode(style)
    }
    case 'constraintSizes':
      return encode(
        constraintSizes(
          requireNode(graph, text(op, 'id')),
          optionalNode(graph, op, 'parent'),
          axisOf(op)
        )
      )
    case 'placement': {
      const placed = placement(requireNode(graph, text(op, 'id')), optionalNode(graph, op, 'parent'))
      return encode(placed && { parent: placed.parent?.id })
    }
    case 'addPositioning': {
      const style = styleOf(op)
      addPositioning(style, requireNode(graph, text(op, 'id')), optionalNode(graph, op, 'parent'))
      return encode(style)
    }
    case 'applyGridPlacement': {
      const node = requireNode(graph, text(op, 'id'))
      applyGridPlacement(node, styleOf(op))
      return encode(undefined)
    }
    case 'applyContainerLayout': {
      const node = requireNode(graph, text(op, 'id'))
      const tagName = optionalText(op, 'tag') ?? 'div'
      const style = styleOf(op)
      applyContainerLayout(
        node,
        { type: 'element', tagName, attrs: {}, children: [] },
        style,
        flowOf(op)
      )
      return encode(undefined)
    }
    case 'applyWrappedAlignContent': {
      const node = requireNode(graph, text(op, 'id'))
      applyWrappedAlignContent(graph, node, styleOf(op))
      return encode(undefined)
    }
    case 'applyFlowSizing': {
      const node = requireNode(graph, text(op, 'id'))
      const style = styleOf(op)
      applyFlowSizing(graph, node, style, text(op, 'display'), parentFlowOf(op))
      return encode(undefined)
    }
    case 'applyParagraphs': {
      const node = requireNode(graph, text(op, 'id'))
      const textParagraphs = nodeFields(op, 'fields').textParagraphs ?? []
      const spaceAfter = numbers(op, 'spaceAfter')
      const indents = numbers(op, 'indents')
      if (spaceAfter.length !== textParagraphs.length || indents.length !== textParagraphs.length)
        throw new InvalidOpError('"spaceAfter" and "indents" must have one entry per paragraph')
      const hangingList = optionalBool(op, 'hangingList') ?? false
      applyParagraphs(node, {
        text: '',
        styleRuns: [],
        textParagraphs,
        spaceAfter,
        indents,
        hangingList
      })
      return encode(undefined)
    }
    case 'uniformLetterSpacing': {
      const length = uniformLetterSpacing(requireNode(graph, text(op, 'id')))
      return encode(length && { unit: length.unit, value: length.value })
    }
    case 'variantConditions': {
      const set = requireNode(graph, text(op, 'id'))
      const read = variantConditions(graph, set)
      return encode(nodeList(graph, op, 'variants').map((variant) => read(variant)))
    }
    case 'drawsAsMain': {
      const instance = requireNode(graph, text(op, 'instance'))
      const main = requireNode(graph, text(op, 'main'))
      return encode(drawsAsMain(graph, instance, main))
    }
    case 'shownText': {
      const instance = requireNode(graph, text(op, 'instance'))
      return encode(shownText(graph, instance, text(op, 'propertyId')))
    }
    case 'behaviourArgs':
      return encode(behaviourArgs(graph, requireNode(graph, text(op, 'id'))))
    case 'layerKind':
      return encode(layerKind(graph, optionalNode(graph, op, 'id')))
    case 'ownerVariants':
      return encode(ownerVariants(graph, requireNode(graph, text(op, 'id'))).map((node) => node.id))
    case 'collectionVariables':
      return encode(collectionVariables(graph).map((variable) => variable.id))
    case 'referenceValues': {
      const instance = requireNode(graph, text(op, 'instance'))
      return encode(referenceValues(graph, instance, componentModelOf(op.component)))
    }
    case 'placementOnly': {
      const element = stateElementOf(op.element)
      placementOnly(element)
      return encode(element)
    }
    case 'referencedLayers': {
      const root = stateElementOf(op.root)
      const variantIds = members(op.variants, '"variants"').map((id) => {
        if (typeof id !== 'string') throw new InvalidOpError('"variants" must be a list of strings')
        return id
      })
      const references = new Map(
        Object.entries(member(op.references, '"references"')).map(([id, model]) => [
          id,
          componentModelOf(model)
        ])
      )
      const takenKeys = new Set(
        members(op.taken ?? [], '"taken"').map((key) => {
          if (typeof key !== 'string') throw new InvalidOpError('"taken" must be a list of strings')
          return key
        })
      )
      const taken = new Map<StateElement, unknown>()
      const mark = (element: StateElement) => {
        if (takenKeys.has(element.key)) taken.set(element, true)
        for (const child of element.children) if (child.type === 'element') mark(child)
      }
      mark(root)
      const used = referencedLayers(graph, root, variantIds, references, taken)
      return encode({ used: [...used].map(([element, layer]) => [element.key, layer]), root })
    }
    case 'behaviourControls':
      return encode(
        new Map(
          [...behaviourControls(graph, text(op, 'root'))].map(([path, control]) => [
            path,
            controlView(control)
          ])
        )
      )
    case 'backgroundPaint': {
      const style = styleOf(op)
      if (typeof op.width !== 'number' || !Number.isFinite(op.width))
        throw new InvalidOpError('"width" must be a number')
      if (typeof op.height !== 'number' || !Number.isFinite(op.height))
        throw new InvalidOpError('"height" must be a number')
      return encode(backgroundPaint(graph, style, { width: op.width, height: op.height }))
    }
    case 'applyStacking': {
      const parent = requireNode(graph, text(op, 'id'))
      const style = styleOf(op)
      if (!Array.isArray(op.parts)) throw new InvalidOpError('"parts" must be a list')
      const parts = op.parts.map((item: unknown) => {
        if (!isRecord(item)) throw new InvalidOpError('"parts" must be a list of objects')
        return { layer: requireNode(graph, text(item, 'id')), style: styleOf(item) }
      })
      applyStacking(graph, parent, style, parts)
      return encode(undefined)
    }
    case 'buttonReset':
      return encode(BUTTON_RESET)
    case 'inputReset':
      return encode(INPUT_RESET)
    case 'inputValue':
      return encode(inputValue(text(op, 'kind') as never))
    case 'isGroup':
      return encode(isGroup(text(op, 'kind')))
    case 'slotProps': {
      const set = requireNode(graph, text(op, 'id'))
      const strList = (raw: unknown, key: string, defaultEmpty: boolean): string[] => {
        if (raw === undefined && defaultEmpty) return []
        if (!Array.isArray(raw) || raw.some((item) => typeof item !== 'string'))
          throw new InvalidOpError(`"${key}" must be a list of strings`)
        return raw as string[]
      }
      const elementKeys = strList(op.elements, 'elements', false)
      const taken = new Set(strList(op.taken, 'taken', true))
      const partKeys = new Set(strList(op.parts, 'parts', true))
      const elements: StateElement[] = elementKeys.map((key) => ({
        type: 'element',
        key,
        name: '',
        tagName: 'div',
        attrs: {},
        base: {},
        rules: [],
        children: []
      }))
      const parts = new Map<StateElement, string>()
      for (const el of elements) if (partKeys.has(el.key)) parts.set(el, 'part')
      const out = slotProps(graph, set, elements, taken, parts)
      return encode({
        slots: out.slots,
        slotOf: [...out.slotOf].map(([el, prop]) => [el.key, prop])
      })
    }
    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with the dom-css export ops plus the S1, S3, S4 and S6 ops on a fresh graph. */
export function runDomCssScript(script: string): string {
  return runGraphScriptWith(script, domCssOps)
}
