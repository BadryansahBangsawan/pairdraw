import * as v from 'valibot'

import type { SceneGraph } from '@pairdraw/scene-graph'
import { getAxisAlignedBoundsInParent } from '@pairdraw/scene-graph/coordinate'
import { applyGraphTransfer, prepareGraphTransfer } from '@pairdraw/scene-graph/transfer'

import { prepareSlotInsertion } from '#core/figma-api/slots'
import { readCodeDocument } from '#core/io/formats/code'
import { findPageId } from '#core/io/subgraph'
import { layoutAuthoredNodes } from '#core/layout'
import { spaceBesideContent } from '#core/tools/read/space'
import { defineTool, toolFailure, toolNumber } from '#core/tools/schema'

export const importCode = defineTool({
  name: 'import_code',
  description:
    'Import React or JSX source with Tailwind classes or inline styles, or HTML with CSS, as editable layers. Nothing in the pasted code runs: components it does not define become named frames and expressions it cannot know become placeholder text. css adds a stylesheet (a project globals.css); without x and y the layers go to the right of what the parent already holds. Returns the ids of the top-level layers and what the import could not keep.',
  execution: { kind: 'async', mutation: 'document' },
  content: 'imported',
  input: v.strictObject({
    code: v.pipe(
      v.string(),
      v.nonEmpty(),
      v.description('JSX, TSX, or HTML source: a component, a fragment, or a whole document')
    ),
    css: v.optional(
      v.pipe(v.string(), v.description('Extra CSS applied after the code’s own styles'))
    ),
    parent_id: v.optional(v.pipe(v.string(), v.description('Parent node ID (default: the page)'))),
    x: v.optional(toolNumber(v.pipe(v.number(), v.description('X of the imported content')))),
    y: v.optional(toolNumber(v.pipe(v.number(), v.description('Y of the imported content'))))
  }),
  execute: async (figma, args) => {
    const graph = figma.graph
    const parentId = args.parent_id ?? figma.currentPage.id
    prepareSlotInsertion(graph, parentId, 'import_code')
    const parent = graph.getNode(parentId)
    if (!parent || (parent.type !== 'CANVAS' && !findPageId(graph, parentId))) {
      return { error: `Parent "${parentId}" not found` }
    }
    let source: SceneGraph
    let report: Awaited<ReturnType<typeof readCodeDocument>>['report']
    try {
      const read = await readCodeDocument(args.code, { css: args.css })
      source = read.graph
      report = read.report
    } catch (error) {
      return toolFailure(error)
    }
    const page = source.getPages().at(0)
    const roots = page ? page.childIds.flatMap((id) => source.getNode(id) ?? []) : []
    if (!page || roots.length === 0) return { error: 'The code draws no layers' }
    const bounds = getAxisAlignedBoundsInParent(roots, page.id, source)
    let topLeft = { x: args.x ?? 0, y: args.y ?? 0 }
    if (args.x === undefined || args.y === undefined) {
      const beside = spaceBesideContent(graph, parentId, bounds)
      topLeft = { x: args.x ?? beside.x, y: args.y ?? beside.y }
    }
    const plan = prepareGraphTransfer({
      source,
      rootIds: roots.map((root) => root.id),
      dependencyPageIds: [],
      target: graph,
      parentId
    })
    const rootIds = new Set(plan.rootIds)
    for (const node of plan.nodes) {
      if (!rootIds.has(node.id)) continue
      node.props.x = (node.props.x ?? 0) - bounds.x + topLeft.x
      node.props.y = (node.props.y ?? 0) - bounds.y + topLeft.y
    }
    applyGraphTransfer(graph, plan)
    layoutAuthoredNodes(graph, plan.rootIds)
    const layers = plan.rootIds.flatMap((id) => {
      const node = graph.getNode(id)
      return node ? [{ id: node.id, name: node.name, type: node.type }] : []
    })
    return {
      ids: layers.map((layer) => layer.id),
      layers,
      x: topLeft.x,
      y: topLeft.y,
      width: bounds.width,
      height: bounds.height,
      report
    }
  }
})
