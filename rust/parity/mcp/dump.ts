import { createHash } from 'node:crypto'

import type { FigmaAPI } from '@pairdraw/core/figma-api'
import type { SceneGraph } from '@pairdraw/scene-graph'

function sha256(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex')
}

function normalizeValue(value: unknown, seen = new WeakSet<object>()): unknown {
  if (value === null || value === undefined) return value
  if (typeof value === 'bigint') return `${value}n`
  if (typeof value === 'number') {
    if (Object.is(value, -0)) return 0
    if (Number.isNaN(value)) return 'NaN'
    if (value === Infinity) return 'Infinity'
    if (value === -Infinity) return '-Infinity'
    return value
  }
  if (typeof value !== 'object') return value
  if (value instanceof Uint8Array) {
    return { __bytes: value.length, sha256: sha256(value) }
  }
  if (seen.has(value)) return '[Circular]'
  seen.add(value)
  try {
    if (value instanceof Map) {
      const entries = [...value.entries()].sort(([a], [b]) => String(a).localeCompare(String(b)))
      return Object.fromEntries(entries.map(([k, v]) => [String(k), normalizeValue(v, seen)]))
    }
    if (value instanceof Set) {
      return [...value.values()].map((v) => normalizeValue(v, seen)).sort()
    }
    if (Array.isArray(value)) {
      return value.map((item) => normalizeValue(item, seen))
    }
    // Own keys sorted by UTF-16 code units at every level: the canonical order the E-slice
    // drivers compare, so the Rust dump can write structs in the same order.
    const out: Record<string, unknown> = {}
    for (const key of Object.keys(value as Record<string, unknown>).sort()) {
      const v = (value as Record<string, unknown>)[key]
      if (v !== undefined && typeof v !== 'function') {
        out[key] = normalizeValue(v, seen)
      }
    }
    return out
  } finally {
    seen.delete(value)
  }
}

export interface GraphDump {
  rootId: string
  currentPageId: string
  selection: string[]
  viewport: { center: { x: number; y: number }; zoom: number }
  nodes: unknown[]
  variables: unknown[]
  variableCollections: unknown[]
  images: { key: string; bytes: number; sha256: string }[]
  designMemory: unknown
}

/**
 * Produces a stable, deterministic dump of a headless document's state after tool calls,
 * used as `finalDump` in MCP parity transcripts and for rollback verification.
 */
export function dumpGraphState(graph: SceneGraph, figma: FigmaAPI): GraphDump {
  const nodes = [...graph.nodes.values()]
    .sort((a, b) => a.id.localeCompare(b.id))
    .map((node) => normalizeValue(node))

  const variables = [...graph.variables.values()]
    .sort((a, b) => a.id.localeCompare(b.id))
    .map((variable) => normalizeValue(variable))

  const variableCollections = [...graph.variableCollections.values()]
    .sort((a, b) => a.id.localeCompare(b.id))
    .map((col) => normalizeValue(col))

  const images = [...graph.images.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, bytes]) => ({ key, bytes: bytes.length, sha256: sha256(bytes) }))

  const selection = [...figma.currentPage.selection].map((n) => n.id)
  const center = figma.viewport.center
  const zoom = figma.viewport.zoom

  return {
    rootId: graph.rootId,
    currentPageId: figma.currentPageId,
    selection,
    viewport: {
      center: {
        x: Object.is(center.x, -0) ? 0 : center.x,
        y: Object.is(center.y, -0) ? 0 : center.y
      },
      zoom: Object.is(zoom, -0) ? 0 : zoom
    },
    nodes,
    variables,
    variableCollections,
    images,
    designMemory: normalizeValue(graph.designMemory)
  }
}
