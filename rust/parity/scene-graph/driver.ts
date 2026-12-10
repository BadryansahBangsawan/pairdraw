/**
 * Parity driver for the Rust SceneGraph: builds a fresh `SceneGraph` with a counter id generator
 * ("0:1", "0:2", ...), applies a JSON list of operations, and returns one JSON text with each
 * operation's result or error, every event the graph delivered in order, and a final snapshot of
 * every node. The same function in Rust is bridged and gated against this one.
 *
 * Values are written with explicit markers so nothing JSON drops is lost: `undefined` as
 * `{"$undefined":true}`, NaN, the infinities and -0 as `{"$num":"NaN"}`, a `Map` as
 * `{"$map":[[key,value],...]}` and a `Set` as `{"$set":[...]}`. Object keys keep JavaScript's
 * own order (integer-like keys first).
 */
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'

/** Node types the spike's `createNode` takes. */
const NODE_TYPES = new Set(['FRAME', 'RECTANGLE', 'GROUP', 'ELLIPSE', 'LINE'])

function encodeNumber(value: number): string {
  if (Number.isNaN(value)) return '{"$num":"NaN"}'
  if (value === Infinity) return '{"$num":"Infinity"}'
  if (value === -Infinity) return '{"$num":"-Infinity"}'
  if (Object.is(value, -0)) return '{"$num":"-0"}'
  return String(value)
}

function encode(value: unknown): string {
  if (value === undefined) return '{"$undefined":true}'
  if (value === null) return 'null'
  if (typeof value === 'boolean') return value ? 'true' : 'false'
  if (typeof value === 'number') return encodeNumber(value)
  if (typeof value === 'string') return JSON.stringify(value)
  if (Array.isArray(value)) return `[${value.map(encode).join(',')}]`
  if (value instanceof Map) {
    const entries = [...value.entries()].map(([k, v]) => `[${encode(k)},${encode(v)}]`)
    return `{"$map":[${entries.join(',')}]}`
  }
  if (value instanceof Set) return `{"$set":[${[...value].map(encode).join(',')}]}`
  if (typeof value === 'object') {
    const fields = Object.keys(value).map(
      (key) => `${JSON.stringify(key)}:${encode(Reflect.get(value, key))}`
    )
    return `{${fields.join(',')}}`
  }
  throw new TypeError(`Cannot encode a ${typeof value}`)
}

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

class InvalidOpError extends Error {
  override name = 'InvalidOp'
}

function text(op: Record<string, unknown>, key: string): string {
  const value = op[key]
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return value
}

function fields(op: Record<string, unknown>, key: string): Record<string, unknown> {
  const value = op[key] ?? {}
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be an object`)
  return value
}

function apply(graph: SceneGraph, op: unknown): string {
  if (!isRecord(op)) throw new InvalidOpError('an operation must be an object')
  switch (op.op) {
    case 'addPage':
      return encode(graph.addPage(text(op, 'name')).id)
    case 'createNode': {
      const type = text(op, 'type')
      if (!NODE_TYPES.has(type)) throw new InvalidOpError(`unsupported node type`)
      const overrides = fields(op, 'overrides')
      return encode(graph.createNode(type as 'FRAME', text(op, 'parent'), overrides).id)
    }
    case 'updateNode':
      graph.updateNode(text(op, 'id'), fields(op, 'changes'))
      return encode(undefined)
    case 'reparentNode':
      graph.reparentNode(text(op, 'id'), text(op, 'parent'))
      return encode(undefined)
    case 'insertChildAt': {
      const index = op.index
      if (typeof index !== 'number') throw new InvalidOpError('"index" must be a number')
      graph.insertChildAt(text(op, 'id'), text(op, 'parent'), index)
      return encode(undefined)
    }
    case 'deleteNode':
      graph.deleteNode(text(op, 'id'))
      return encode(undefined)
    case 'getChildren':
      return encode(graph.getChildren(text(op, 'id')).map((node) => node.id))
    case 'getAbsolutePosition':
      return encode(graph.getAbsolutePosition(text(op, 'id')))
    case 'getAbsoluteBounds':
      return encode(graph.getAbsoluteBounds(text(op, 'id')))
    case 'isDescendant':
      return encode(graph.isDescendant(text(op, 'id'), text(op, 'ancestor')))
    default:
      throw new InvalidOpError('unknown operation')
  }
}

/** Runs `script`, a JSON array of operations, on a fresh graph; see the file comment. */
export function runGraphScript(script: string): string {
  let ops: unknown
  try {
    ops = JSON.parse(script)
  } catch {
    return '{"error":"script is not JSON"}'
  }
  if (!Array.isArray(ops)) return '{"error":"script is not a list"}'

  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  const events: string[] = []
  graph.onNodeEvents({
    created: (node) => events.push(`["created",${encode(node)}]`),
    updated: (id, changes) => events.push(`["updated",${encode(id)},${encode(changes)}]`),
    previewUpdated: (id, changes) =>
      events.push(`["previewUpdated",${encode(id)},${encode(changes)}]`),
    deleted: (id, parentId) => events.push(`["deleted",${encode(id)},${encode(parentId)}]`),
    reparented: (id, oldParent, newParent) =>
      events.push(`["reparented",${encode(id)},${encode(oldParent)},${encode(newParent)}]`),
    reordered: (id, parentId, index, previousParent) =>
      events.push(
        `["reordered",${encode(id)},${encode(parentId)},${encode(index)},${encode(previousParent)}]`
      )
  })
  graph.observeNodeChanges({
    created: (node) => events.push(`["observeCreated",${encode(node.id)}]`),
    before: (node) => events.push(`["before",${encode(node)}]`),
    beforeVariables: () => events.push('["beforeVariables"]')
  })

  const results = ops.map((op) => {
    try {
      return `{"ok":${apply(graph, op)}}`
    } catch (error) {
      return `{"error":${JSON.stringify(errorText(error))}}`
    }
  })
  const nodes = [...graph.nodes.values()].map(encode)
  return `{"results":[${results.join(',')}],"events":[${events.join(',')}],"rootId":${encode(graph.rootId)},"nodes":[${nodes.join(',')}]}`
}
