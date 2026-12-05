import { isPlainObject, omit } from 'es-toolkit'
import { deflateSync } from 'fflate'
import { fromUint8Array, isValid, toUint8Array } from 'js-base64'
import * as v from 'valibot'

import { inflateFigKiwiChunk } from '@pairdraw/kiwi/fig/container'
import type {
  GeometryPath,
  NodeType,
  SceneGraph,
  SceneNode,
  WindingRule
} from '@pairdraw/scene-graph'
import {
  createInstanceOverrideState,
  deserializeInstanceOverrideState,
  serializeInstanceOverrideState,
  setInstanceOverride,
  type InstanceOverrideState
} from '@pairdraw/scene-graph/instances/overrides'
import { fillSchema } from '@pairdraw/scene-graph/paints'
import type { JSONObject } from '@pairdraw/scene-graph/primitives'

import type { ClipboardSnapshot } from '#core/editor/clipboard/copy'

const NODE_TYPES: Record<NodeType, true> = {
  CANVAS: true,
  FRAME: true,
  RECTANGLE: true,
  ROUNDED_RECTANGLE: true,
  ELLIPSE: true,
  TEXT: true,
  LINE: true,
  STAR: true,
  POLYGON: true,
  VECTOR: true,
  BOOLEAN_OPERATION: true,
  GROUP: true,
  SECTION: true,
  COMPONENT: true,
  COMPONENT_SET: true,
  INSTANCE: true,
  CONNECTOR: true,
  SHAPE_WITH_TEXT: true,
  STICKY: true,
  SLICE: true,
  SCRIPT: true
}

interface SerializedGeometryPath {
  windingRule: WindingRule
  commandsBlob: Record<string, number>
  [key: string]: unknown
}

/** The node fields paste dereferences; the remaining SceneNode fields pass through. */
interface SerializedClipboardNode {
  id: string
  type: NodeType
  x: number
  y: number
  overrides?: Record<string, unknown>
  instanceOverrides?: unknown
  textPicture?: string | null
  fillGeometry?: SerializedGeometryPath[]
  strokeGeometry?: SerializedGeometryPath[]
  children?: SerializedClipboardNode[]
  [key: string]: unknown
}

const finiteNumberSchema = v.pipe(v.number(), v.finite())
const byteSchema = v.pipe(v.number(), v.integer(), v.minValue(0), v.maxValue(255))

const serializedGeometrySchema = v.optional(
  v.array(
    v.looseObject({
      windingRule: v.picklist(['NONZERO', 'EVENODD']),
      commandsBlob: v.record(v.string(), byteSchema)
    })
  )
)

const serializedClipboardNodeSchema: v.GenericSchema<unknown, SerializedClipboardNode> =
  v.looseObject({
    id: v.string(),
    type: v.custom<NodeType>(
      (value) => typeof value === 'string' && Object.hasOwn(NODE_TYPES, value)
    ),
    // Older clipboard payloads may omit a position; paste offsets from the origin then.
    x: v.optional(finiteNumberSchema, 0),
    y: v.optional(finiteNumberSchema, 0),
    overrides: v.optional(v.record(v.string(), v.unknown())),
    instanceOverrides: v.optional(v.unknown()),
    textPicture: v.optional(v.nullable(v.string())),
    fillGeometry: serializedGeometrySchema,
    strokeGeometry: serializedGeometrySchema,
    children: v.optional(v.array(v.lazy(() => serializedClipboardNodeSchema)))
  })

const paintsSchema = v.array(fillSchema)
const effectsSchema = v.array(v.unknown())
const sourceMetadataSchema = v.looseObject({
  format: v.nullable(v.literal('fig')),
  id: v.nullable(v.string()),
  orderKey: v.nullable(v.string()),
  editedFields: v.array(v.string()),
  fig: v.looseObject({})
})

/**
 * Fields the graph reads without checking. `v.is` checks them without parsing, which would reorder
 * paint keys; a malformed field is dropped and the rest of the layer kept.
 */
const CHECKED_FIELDS: [string, v.GenericSchema][] = [
  ['fills', paintsSchema],
  ['strokes', paintsSchema],
  ['effects', effectsSchema],
  ['source', sourceMetadataSchema]
]

function malformedFields(fields: Record<string, unknown>, checked = CHECKED_FIELDS): string[] {
  return checked
    .filter(([key, schema]) => key in fields && !v.is(schema, fields[key]))
    .map(([key]) => key)
}

/** Payloads from v0.15.1 and earlier wrote strokes without a paint type; they are solid. */
function withStrokeTypes(fields: Record<string, unknown>): Record<string, unknown> {
  if (!Array.isArray(fields.strokes)) return fields
  const strokes = fields.strokes.map((stroke: unknown) =>
    isPlainObject(stroke) && !Object.hasOwn(stroke, 'type') ? { ...stroke, type: 'SOLID' } : stroke
  )
  return { ...fields, strokes }
}

/** Clipboard HTML is writable by any application, so the payload is validated before paste. */
const pairdrawClipboardSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({
    format: v.literal('pairdraw/v1'),
    nodes: v.array(serializedClipboardNodeSchema),
    images: v.optional(v.record(v.string(), v.unknown()))
  })
)

type ClipboardNode = SceneNode & { children?: ClipboardNode[] }

export type PairdrawClipboardData = Pick<ClipboardSnapshot, 'nodes' | 'images'>

export function parsePairdrawClipboard(html: string): PairdrawClipboardData | null {
  const match = html.match(/<!--\(pairdraw\)(.*?)\(\/pairdraw\)-->/s)
  if (!match) return null

  try {
    const raw = clipboardBytes(match[1])
    let bytes: Uint8Array
    try {
      // The same output limit as a `.fig` data chunk: clipboard HTML can come from anywhere.
      bytes = inflateFigKiwiChunk(raw)
    } catch (error) {
      // A payload too large to unpack is refused; one that is not deflate is read as it is.
      if (error instanceof RangeError) throw error
      bytes = raw
    }
    const decoded = v.safeParse(pairdrawClipboardSchema, new TextDecoder().decode(bytes))
    if (!decoded.success) {
      console.warn('Ignoring malformed Pairdraw clipboard data:', v.summarize(decoded.issues))
      return null
    }
    const nodes = restoreNodeData(decoded.output.nodes)
    const images = new Map<string, Uint8Array>()
    for (const [hash, b64] of Object.entries(decoded.output.images ?? {})) {
      if (typeof b64 === 'string') images.set(hash, clipboardBytes(b64))
    }
    return { nodes, images }
  } catch (e) {
    console.warn('Failed to parse Pairdraw clipboard data:', e)
  }
  return null
}

function legacyInstanceOverrides(
  nodeId: string,
  overrides: Record<string, unknown> | undefined
): InstanceOverrideState {
  const state = createInstanceOverrideState()
  for (const [key, value] of Object.entries(overrides ?? {})) {
    const separator = key.lastIndexOf(':')
    if (separator === -1) {
      setInstanceOverride(state, nodeId, nodeId, key, value)
    } else {
      setInstanceOverride(state, nodeId, key.slice(0, separator), key.slice(separator + 1), value)
    }
  }
  return state
}

function restoreGeometry(paths: SerializedGeometryPath[] | undefined): GeometryPath[] {
  return (paths ?? []).map((path) => {
    const { fills, ...rest } = path
    return {
      ...rest,
      ...(v.is(paintsSchema, fills) ? { fills } : {}),
      commandsBlob: Uint8Array.from(Object.values(path.commandsBlob))
    }
  })
}

/** Clipboard HTML comes from other applications, so its Base64 is checked before decoding. */
function clipboardBytes(value: string): Uint8Array {
  if (!isValid(value)) throw new TypeError('Invalid Base64 string')
  return toUint8Array(value)
}

function restoreNodeData(nodes: SerializedClipboardNode[]): ClipboardNode[] {
  return nodes.map((node) => {
    const { children, instanceOverrides, overrides, textPicture, ...fields } = node
    const typed = withStrokeTypes(fields)
    const rest = { ...omit(typed, malformedFields(typed)), id: node.id, type: node.type }
    const overrideState = instanceOverrides
      ? deserializeInstanceOverrideState(instanceOverrides)
      : legacyInstanceOverrides(rest.id, overrides)
    return {
      ...rest,
      fillGeometry: restoreGeometry(node.fillGeometry),
      strokeGeometry: restoreGeometry(node.strokeGeometry),
      instanceOverrides: overrideState,
      textPicture: typeof textPicture === 'string' ? clipboardBytes(textPicture) : textPicture,
      ...(children ? { children: restoreNodeData(children) } : {})
    } as ClipboardNode
  })
}

export type TextPictureBuilder = (node: SceneNode) => Uint8Array | null

function collectImageHashes(nodes: SceneNode[], graph: SceneGraph): Set<string> {
  const hashes = new Set<string>()
  function walk(nodeList: SceneNode[]) {
    for (const node of nodeList) {
      for (const fill of node.fills) {
        if (fill.imageHash) hashes.add(fill.imageHash)
      }
      walk(graph.getChildren(node.id))
    }
  }
  walk(nodes)
  return hashes
}

export function buildPairdrawClipboardHTML(
  nodes: SceneNode[],
  graph: SceneGraph,
  textPictureBuilder?: TextPictureBuilder
): string {
  const nodeTree = collectNodeTree(nodes, graph, textPictureBuilder)
  const hashes = collectImageHashes(nodes, graph)
  const images: Record<string, string> = {}
  for (const hash of hashes) {
    const bytes = graph.images.get(hash)
    if (bytes) images[hash] = fromUint8Array(bytes)
  }
  const data = {
    format: 'pairdraw/v1',
    nodes: nodeTree,
    images
  }
  const compressed = deflateSync(new TextEncoder().encode(JSON.stringify(data)))
  return `<!--(pairdraw)${fromUint8Array(compressed)}(/pairdraw)-->`
}

function collectNodeTree(
  nodes: SceneNode[],
  graph: SceneGraph,
  textPictureBuilder?: TextPictureBuilder
): JSONObject[] {
  return nodes.map((node) => {
    const children = graph.getChildren(node.id)
    const serialized: Record<string, unknown> = {
      ...node,
      instanceOverrides: serializeInstanceOverrideState(node.instanceOverrides)
    }

    if (node.type === 'TEXT' && node.text && textPictureBuilder) {
      const pic = node.textPicture ?? textPictureBuilder(node)
      if (pic) serialized.textPicture = fromUint8Array(pic)
    } else {
      delete serialized.textPicture
    }

    if (children.length > 0) {
      serialized.children = collectNodeTree(children, graph, textPictureBuilder)
    }
    return serialized
  })
}
