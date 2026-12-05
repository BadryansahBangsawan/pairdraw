import * as v from 'valibot'

import type { FigmaAPI, FigmaNodeProxy } from '#core/figma-api'
import {
  toolNumber,
  nodeIdInputSchema,
  defineTool,
  nodeSummary,
  nodeToResult
} from '#core/tools/schema'

interface TreeEntry {
  id: string
  type: string
  name: string
  w: number
  h: number
  text?: string
  children?: TreeEntry[]
}

function nodeToTreeEntry(
  node: FigmaNodeProxy,
  level: number,
  maxDepth?: number,
  typeFilter?: Set<string>
): TreeEntry | null {
  const children: TreeEntry[] = []
  if ((maxDepth === undefined || level < maxDepth) && node.children.length > 0) {
    for (const child of node.children) {
      const entry = nodeToTreeEntry(child, level + 1, maxDepth, typeFilter)
      if (entry) children.push(entry)
    }
  }

  const matches = !typeFilter || typeFilter.has(node.type)
  if (!matches && children.length === 0) return null

  const entry: TreeEntry = {
    id: node.id,
    type: node.type,
    name: node.name,
    w: node.width,
    h: node.height
  }
  if (node.type === 'TEXT') entry.text = node.characters
  if (children.length > 0) entry.children = children
  return entry
}

/** The current page's tree; the answer that never needs a page load. */
function currentPageTree(
  figma: FigmaAPI,
  depth: number | undefined,
  typeFilter: Set<string> | undefined
) {
  const page = figma.currentPage
  const children: TreeEntry[] = []
  for (const child of page.children) {
    const entry = nodeToTreeEntry(child, 1, depth, typeFilter)
    if (entry) children.push(entry)
  }
  return { page: page.name, children }
}

function typeFilterOf(nodeTypes: readonly string[] | undefined): Set<string> | undefined {
  return nodeTypes && nodeTypes.length > 0 ? new Set(nodeTypes) : undefined
}

export const getPageTree = defineTool({
  name: 'get_page_tree',
  description:
    'Get the node tree of the current page. Returns lightweight hierarchy: id, type, name, size, and text for TEXT nodes. Use depth, root_id, or node_types to keep large pages small. Use get_node for full properties of a specific node.',
  execution: { kind: 'async', mutation: 'none' },
  input: v.strictObject({
    depth: v.optional(
      toolNumber(
        v.pipe(
          v.number(),
          v.minValue(1),
          v.description(
            'Max nesting depth to return (1 = returned root nodes only). Default: unlimited'
          )
        )
      )
    ),
    root_id: v.optional(
      v.pipe(
        v.string(),
        v.description('Return only this node subtree instead of the whole current page')
      )
    ),
    node_types: v.optional(
      v.pipe(
        v.array(v.string()),
        v.minLength(1),
        v.description('Keep only these node types and their ancestors, for example FRAME or TEXT')
      )
    )
  }),
  executeSync: (figma, { depth, root_id, node_types }) => {
    const typeFilter = typeFilterOf(node_types)
    if (root_id !== undefined) {
      const root = figma.getNodeById(root_id)
      if (!root) return undefined
      // A page root exists before its layers load; only the async path can answer it.
      if (figma.graph.getNode(root.id)?.type === 'CANVAS') return undefined
      return { root: root.id, tree: nodeToTreeEntry(root, 1, depth, typeFilter) }
    }
    return currentPageTree(figma, depth, typeFilter)
  },
  execute: async (figma, { depth, root_id, node_types }) => {
    const typeFilter = typeFilterOf(node_types)
    if (root_id === undefined) return currentPageTree(figma, depth, typeFilter)
    const root = figma.getNodeById(root_id)
    // A layer on a page not yet visited loads that page, as in Figma's dynamic-page mode.
    const loaded = root ?? (await figma.getNodeByIdAsync(root_id))
    if (!loaded) return { error: `Node "${root_id}" not found` }
    // A page root exists before its layers load; read them first.
    if (figma.graph.getNode(loaded.id)?.type === 'CANVAS') await loaded.loadAsync()
    return { root: loaded.id, tree: nodeToTreeEntry(loaded, 1, depth, typeFilter) }
  }
})

function withTextRuns(
  figma: FigmaAPI,
  id: string,
  result: Record<string, unknown>
): Record<string, unknown> {
  const node = figma.graph.getNode(id)
  if (node?.type !== 'TEXT') return result
  return { ...result, styleRuns: node.styleRuns, textParagraphs: node.textParagraphs }
}

export const getNode = defineTool({
  name: 'get_node',
  description:
    'Get detailed properties of a node by ID. Use depth to limit child recursion (0 = node only, 1 = direct children, etc). Default: unlimited.',
  execution: { kind: 'async', mutation: 'none' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    depth: v.optional(
      toolNumber(
        v.pipe(
          v.number(),
          v.description('Max depth of children to include (0 = no children). Default: unlimited')
        )
      )
    ),
    include_text_runs: v.optional(
      v.pipe(
        v.boolean(),
        v.description(
          'Include character style runs and paragraph styles, so mixed text can be read'
        )
      )
    )
  }),
  executeSync: (figma, { id, depth, include_text_runs }) => {
    const node = figma.getNodeById(id)
    if (!node) return undefined
    const result = nodeToResult(node, depth)
    return include_text_runs ? withTextRuns(figma, id, result) : result
  },
  execute: async (figma, { id, depth, include_text_runs }) => {
    const node = figma.getNodeById(id)
    // A layer on a page not yet visited loads that page, as in Figma's dynamic-page mode.
    const loaded = node ?? (await figma.getNodeByIdAsync(id))
    if (!loaded) return { error: `Node "${id}" not found` }
    const result = nodeToResult(loaded, depth)
    return include_text_runs ? withTextRuns(figma, id, result) : result
  }
})

export const findNodes = defineTool({
  name: 'find_nodes',
  description: 'Find nodes by name pattern and/or type.',
  execution: { kind: 'sync', mutation: 'none' },
  input: v.strictObject({
    name: v.optional(
      v.pipe(v.string(), v.description('Name substring to match (case-insensitive)'))
    ),
    type: v.optional(
      v.pipe(
        v.picklist([
          'FRAME',
          'RECTANGLE',
          'ROUNDED_RECTANGLE',
          'ELLIPSE',
          'TEXT',
          'LINE',
          'STAR',
          'POLYGON',
          'SECTION',
          'GROUP',
          'COMPONENT',
          'INSTANCE',
          'VECTOR'
        ]),
        v.description('Node type filter; RECTANGLE also finds rectangles read from .fig files')
      )
    )
  }),
  execute: (figma, args) => {
    const page = figma.currentPage
    const matches = page.findAll((node) => {
      // .fig files keep Figma's ROUNDED_RECTANGLE type for rectangles.
      const rectangle = args.type === 'RECTANGLE' && node.type === 'ROUNDED_RECTANGLE'
      if (args.type && node.type !== args.type && !rectangle) return false
      if (args.name && !node.name.toLowerCase().includes(args.name.toLowerCase())) return false
      return true
    })
    return { count: matches.length, nodes: matches.map(nodeSummary) }
  }
})
