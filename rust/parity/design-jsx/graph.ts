/**
 * Parity driver for the graph-taking exports of `packages/design-jsx` on the Rust SceneGraph
 * (MAP row 1.8; ADR-027): every S1, S3, S4 and S6 operation (`runGraphScriptWith` chained with
 * `instanceOps`, then `variableOps`, as `rust/parity/pen/graph.ts` chains them) plus one operation
 * per design JSX export, which runs the real export on the script's graph. The Rust counterpart is
 * `rust/design-jsx-graph-rs`, on `rust/shared/design-jsx`.
 *
 * - A node argument is a node id (`id`); a missing node fails the op with `InvalidOp`.
 * - Fixtures enter as state: a `loadSnapshot` op seeds the graph (`build-inputs.ts` builds the
 *   snapshots of stickies, shapes, connectors and icon frames with the TS scene graph itself).
 * - A prop list (`JSXProp[]`) comes back as a list of `[name, value]` pairs; a `HelperCall` is
 *   `{"$helper": name, "args": [...]}` and a `Reference` is `{"$ref": name, "member"?: member}`.
 * - Plain values the exports take (`color`, `effect`, `tracks`, `scope`) are the script's JSON with
 *   the codec markers (`decode`); a `Set` or `Map` result is written as the codec writes it.
 *
 * Recorded under Node with `--node-arg=--conditions=bun` (workspace imports reach `src`) and the
 * TypeScript loader; `rust/design-jsx-graph-rs/README.md` has the full `record` and `gate`
 * commands.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { SceneNode } from '../../../packages/scene-graph/src/types.ts'
import {
  connectorBindingTarget,
  connectorLabel,
  connectorProps,
  layersUnder,
  connectorExportScope
} from '../../../packages/design-jsx/src/connectors.ts'
import {
  collectCornerRadii,
  collectPadding,
  formatColor,
  formatShadow,
  formatTracks,
  getNodeContext
} from '../../../packages/design-jsx/src/export/helpers.ts'
import { collectBindingProps, collectModeProps } from '../../../packages/design-jsx/src/export/bindings.ts'
import { applySizeOverrides, shapeOverrides } from '../../../packages/design-jsx/src/props-overrides.ts'
import { assignComponentProperties, assignNamedProperties, componentPropNames, exposeInstance } from '../../../packages/design-jsx/src/component-properties.ts'
import { componentReferenceWarnings } from '../../../packages/design-jsx/src/renderer.ts'
import { collectionNamed, requireVariableId, resolveVariableId, variableModes } from '../../../packages/design-jsx/src/variables/graph.ts'
import { applyStateOverrides } from '../../../packages/design-jsx/src/overrides/state.ts'
import { applyStrokeOverrides } from '../../../packages/design-jsx/src/overrides/strokes.ts'
import { fillFromValue } from '../../../packages/design-jsx/src/overrides/fills.ts'
import { applyTextDetailOverrides } from '../../../packages/design-jsx/src/overrides/text.ts'
import { textChildren } from '../../../packages/design-jsx/src/export/text.ts'
import { collectDecorationProps } from '../../../packages/design-jsx/src/export/decoration.ts'
import { collectFontSettingProps } from '../../../packages/design-jsx/src/export/font.ts'
import { iconProps } from '../../../packages/design-jsx/src/export/icons.ts'
import {
  collectEffectProps,
  collectFillProps,
  collectStrokeProps,
  paintPropValue
} from '../../../packages/design-jsx/src/export/paint.ts'
import {
  collectProps,
  fontWeightValue,
  positionProps,
  presenceProps
} from '../../../packages/design-jsx/src/export/props.ts'
import { collectStateProps } from '../../../packages/design-jsx/src/export/state.ts'
import {
  variableExport,
  variableReferences,
  type VariableExport
} from '../../../packages/design-jsx/src/export/variables.ts'
import { HelperCall, type JSXProp, Reference } from '../../../packages/design-jsx/src/export/value.ts'
import { figJamTextProps } from '../../../packages/design-jsx/src/figjam-text.ts'
import { stickyBody, stickyProps } from '../../../packages/design-jsx/src/stickies.ts'
import { shapeWithTextLabelText, shapeWithTextProps } from '../../../packages/design-jsx/src/shapes-with-text.ts'
import { decode, encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  num,
  type Op,
  runGraphScriptWith,
  text,
  textList
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

/** A prop value with its `HelperCall` and `Reference` instances as the tagged objects above. */
function jsx(value: unknown): unknown {
  if (value instanceof HelperCall) return { $helper: value.helper, args: value.args.map(jsx) }
  if (value instanceof Reference)
    return value.member === undefined ? { $ref: value.name } : { $ref: value.name, member: value.member }
  if (Array.isArray(value)) return value.map(jsx)
  if (value instanceof Map || value instanceof Set || value instanceof Uint8Array) return value
  if (isRecord(value)) return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, jsx(v)]))
  return value
}

const VARIABLE_HANDLE = Symbol.for('pairdraw.variable')
const MODE_HANDLE = Symbol.for('pairdraw.variable-mode')

/** The `$var` and `$mode` objects in `value` as the frozen handles `designVar()` and `designMode()` make. */
function handles(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(handles)
  if (!isRecord(value)) return value
  const tag = '$var' in value ? '$var' : '$mode' in value ? '$mode' : undefined
  if (tag === undefined) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, handles(item)]))
  const collection = value.collection
  const named = typeof collection === 'string' || (isRecord(collection) && typeof collection.name === 'string')
  if (typeof value[tag] !== 'string' || !(named || (tag === '$var' && collection === undefined)))
    throw new InvalidOpError('a handle needs a string name and a collection name or object')
  return Object.freeze({
    [tag === '$var' ? VARIABLE_HANDLE : MODE_HANDLE]: true,
    name: value[tag],
    ...(collection === undefined ? {} : { collection })
  })
}

function variableOf(op: Op, key: string): never {
  const value = handles(given(op, key))
  if (!isRecord(value) || !(VARIABLE_HANDLE in value)) throw new InvalidOpError(`"${key}" must be a variable handle`)
  return value as never
}

/** The `ComponentLookup` the driver gives: a component or set by id, else the first component, then set, by name. */
function lookupComponent(g: SceneGraph, nameOrId: string): string | undefined {
  const byId = g.getNode(nameOrId)
  if (byId?.type === 'COMPONENT' || byId?.type === 'COMPONENT_SET') return byId.id
  const all = [...g.getAllNodes()].filter((node) => node.name === nameOrId)
  return [...all.filter((node) => node.type === 'COMPONENT'), ...all.filter((node) => node.type === 'COMPONENT_SET')][0]?.id
}

function nodeOf(op: Op, run: { graph: { getNode(id: string): SceneNode | undefined } }): SceneNode {
  const id = text(op, 'id')
  const found = run.graph.getNode(id)
  if (!found) throw new InvalidOpError(`no node "${id}"`)
  return found
}

/** A given value, with the codec markers read. */
function given(op: Op, key: string): unknown {
  return decode(op[key])
}

function profile(op: Op): 'srgb' | 'display-p3' | undefined {
  if (op.profile === undefined) return undefined
  const value = text(op, 'profile')
  if (value !== 'srgb' && value !== 'display-p3') throw new InvalidOpError('"profile" must be srgb or display-p3')
  return value
}

/**
 * How the export writes variables: `variableExport(graph, rootIds, declare)` when the op gives
 * `declare`, else `undefined`, which is the exports' default, `variableReferences(graph)`.
 */
function variablesOf(op: Op, g: SceneGraph): VariableExport | undefined {
  if (op.declare === undefined) return undefined
  if (typeof op.declare !== 'boolean') throw new InvalidOpError('"declare" must be a boolean')
  return variableExport(g, textList(op, 'rootIds'), op.declare)
}

/** The props an op starts from, as `[name, value]` pairs (a value may be a tagged helper). */
function propsOf(op: Op): JSXProp[] {
  if (op.props === undefined) return []
  const props = given(op, 'props')
  if (!Array.isArray(props)) throw new InvalidOpError('"props" must be a list')
  return props.map((item) => {
    if (!Array.isArray(item) || item.length !== 2 || typeof item[0] !== 'string')
      throw new InvalidOpError('a prop is [name, value]')
    return [item[0], item[1]] as JSXProp
  })
}

const designJSXOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    // export/helpers.ts
    case 'getNodeContext':
      return encode(getNodeContext(nodeOf(op, run), g))
    case 'collectPadding':
      return encode(collectPadding(nodeOf(op, run)))
    case 'collectCornerRadii':
      return encode(collectCornerRadii(nodeOf(op, run)))
    case 'formatColor': {
      const color = given(op, 'color')
      if (!isRecord(color)) throw new InvalidOpError('"color" must be an object')
      const opacity = op.opacity === undefined ? undefined : num(op, 'opacity')
      return encode(formatColor(color as never, opacity, profile(op)))
    }
    case 'formatShadow': {
      const effect = given(op, 'effect')
      if (!isRecord(effect)) throw new InvalidOpError('"effect" must be an object')
      return encode(formatShadow(effect as never, profile(op)))
    }
    case 'formatTracks': {
      const tracks = given(op, 'tracks')
      if (!Array.isArray(tracks)) throw new InvalidOpError('"tracks" must be a list')
      return encode(formatTracks(tracks as never))
    }
    // export/paint.ts
    case 'collectFillProps':
    case 'collectStrokeProps':
    case 'collectEffectProps': {
      const props: JSXProp[] = []
      const collect =
        name === 'collectFillProps'
          ? collectFillProps
          : name === 'collectStrokeProps'
            ? collectStrokeProps
            : collectEffectProps
      collect(nodeOf(op, run), props, profile(op))
      return encode(jsx(props))
    }
    case 'paintPropValue': {
      const target = nodeOf(op, run)
      const index = num(op, 'index')
      const fill = target.fills[index]
      if (fill === undefined) throw new InvalidOpError(`no fill ${index}`)
      return encode(jsx(paintPropValue(fill, target, profile(op))))
    }
    // export/props.ts
    case 'fontWeightValue':
      return encode(fontWeightValue(num(op, 'weight')))
    case 'presenceProps':
      return encode(jsx(presenceProps(nodeOf(op, run))))
    case 'positionProps':
      return encode(jsx(positionProps(nodeOf(op, run), g)))
    case 'collectProps':
      return encode(jsx(collectProps(nodeOf(op, run), g, variablesOf(op, g))))
    // export/state.ts, export/bindings.ts
    case 'collectStateProps':
    case 'collectBindingProps':
    case 'collectModeProps': {
      const node = nodeOf(op, run)
      const props = propsOf(op)
      const variables = variablesOf(op, g) ?? variableReferences(g)
      if (name === 'collectStateProps') collectStateProps(node, getNodeContext(node, g), props, variables)
      else if (name === 'collectBindingProps') collectBindingProps(node, props, variables)
      else collectModeProps(node, props, variables)
      return encode(jsx(props))
    }
    // export/variables.ts: what `variable` and `mode` write for each call
    case 'variableExportCalls': {
      const variables = variablesOf(op, g) ?? variableReferences(g)
      if (!Array.isArray(op.calls)) throw new InvalidOpError('"calls" must be a list')
      return encode(
        jsx(
          op.calls.map((call: unknown) => {
            if (isRecord(call) && typeof call.variable === 'string') return variables.variable(call.variable)
            const [collectionId, modeId] = isRecord(call) && Array.isArray(call.mode) ? call.mode : []
            if (typeof collectionId === 'string' && typeof modeId === 'string')
              return variables.mode(collectionId, modeId)
            throw new InvalidOpError('a call is {variable} or {mode: [collectionId, modeId]}')
          })
        )
      )
    }
    // export/font.ts, export/decoration.ts
    case 'collectFontSettingProps':
    case 'collectDecorationProps': {
      const style = given(op, 'style')
      if (!isRecord(style)) throw new InvalidOpError('"style" must be an object')
      const props: JSXProp[] = []
      if (name === 'collectFontSettingProps') collectFontSettingProps(style as never, props)
      else collectDecorationProps(style as never, nodeOf(op, run), props, profile(op))
      return encode(jsx(props))
    }
    // export/icons.ts
    case 'iconProps':
      return encode(jsx(iconProps(nodeOf(op, run), g)))
    // figjam-text.ts
    case 'figJamTextProps':
      return encode(figJamTextProps(nodeOf(op, run)))
    // stickies.ts
    case 'stickyProps':
      return encode(jsx(stickyProps(g, nodeOf(op, run))))
    case 'stickyBody':
      return encode(stickyBody(g, nodeOf(op, run)))
    // shapes-with-text.ts
    case 'shapeWithTextProps':
      return encode(jsx(shapeWithTextProps(g, nodeOf(op, run))))
    case 'shapeWithTextLabelText':
      return encode(shapeWithTextLabelText(g, nodeOf(op, run)))
    // connectors.ts
    case 'connectorLabel':
      return encode(connectorLabel(g, nodeOf(op, run)))
    case 'connectorBindingTarget':
      return encode(connectorBindingTarget(g, nodeOf(op, run), text(op, 'field')))
    case 'layersUnder':
      return encode(layersUnder(g, textList(op, 'rootIds')).map((layer) => layer.id))
    // props-overrides.ts, component-properties.ts, renderer.ts
    case 'applySizeOverrides': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      const o: Partial<SceneNode> = {}
      const { w, h } = applySizeOverrides(props, o, given(op, 'parentLayout') as never)
      return encode({ o, w, h })
    }
    case 'applyStateOverrides':
    case 'applyStrokeOverrides': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      const o: Partial<SceneNode> = {}
      if (name === 'applyStateOverrides') applyStateOverrides(props, o)
      else applyStrokeOverrides(props as never, o, profile(op))
      return encode(o)
    }
    case 'fillFromValue':
      return encode(fillFromValue(given(op, 'value') as never, profile(op)))
    case 'applyTextDetailOverrides': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      const o: Partial<SceneNode> = {}
      applyTextDetailOverrides(props, o, profile(op) ?? 'srgb')
      return encode(o)
    }
    case 'exposeInstance':
      exposeInstance(g, nodeOf(op, run))
      return encode(undefined)
    case 'assignNamedProperties': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      assignNamedProperties(g, nodeOf(op, run), props, (name) => lookupComponent(g, name))
      return encode(undefined)
    }
    case 'assignComponentProperties':
      assignComponentProperties(g, nodeOf(op, run), given(op, 'input'), (name) => lookupComponent(g, name))
      return encode(undefined)
    case 'shapeOverrides': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      return encode(shapeOverrides(text(op, 'nodeType') as never, props))
    }
    case 'componentPropNames':
      return encode(componentPropNames(g, nodeOf(op, run)))
    case 'componentReferenceWarnings': {
      const props = given(op, 'props')
      if (!isRecord(props)) throw new InvalidOpError('"props" must be an object')
      return encode(componentReferenceWarnings(g, props))
    }
    // variables/graph.ts
    case 'collectionNamed':
      return encode(collectionNamed(g, text(op, 'name'))?.id)
    case 'resolveVariableId':
      return encode(resolveVariableId(g, variableOf(op, 'variable')))
    case 'requireVariableId':
      return encode(requireVariableId(g, variableOf(op, 'variable')))
    case 'variableModes':
      return encode(variableModes(g, handles(given(op, 'value'))))
    case 'connectorExportScope': {
      if (typeof op.declare !== 'boolean') throw new InvalidOpError('"declare" must be a boolean')
      return encode(connectorExportScope(g, textList(op, 'rootIds'), op.declare))
    }
    case 'textChildren': {
      const out = textChildren(nodeOf(op, run), num(op, 'depth'), profile(op))
      return encode(jsx({ children: out.children, inline: out.inline }))
    }
    case 'connectorProps': {
      const scope = op.scope === undefined ? undefined : given(op, 'scope')
      return encode(jsx(connectorProps(g, nodeOf(op, run), scope as never)))
    }
    default:
      return undefined
  }
}

const ops: ExtraOps = (name, op, run) =>
  designJSXOps(name, op, run) ?? instanceOps(name, op, run) ?? variableOps(name, op, run)

/** Runs `script` with the S1, S3, S4 and S6 operations and the design JSX ones; see the file comment. */
export function runDesignJSXScript(script: string): string {
  return runGraphScriptWith(script, ops)
}
