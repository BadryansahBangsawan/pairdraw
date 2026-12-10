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
import type { SceneNode } from '../../../packages/scene-graph/src/types.ts'
import {
  connectorBindingTarget,
  connectorLabel,
  connectorProps,
  layersUnder
} from '../../../packages/design-jsx/src/connectors.ts'
import {
  collectCornerRadii,
  collectPadding,
  formatColor,
  formatShadow,
  formatTracks,
  getNodeContext
} from '../../../packages/design-jsx/src/export/helpers.ts'
import { iconProps } from '../../../packages/design-jsx/src/export/icons.ts'
import {
  collectEffectProps,
  collectFillProps,
  collectStrokeProps,
  paintPropValue
} from '../../../packages/design-jsx/src/export/paint.ts'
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
