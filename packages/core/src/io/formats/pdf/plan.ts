import type { SceneGraph } from '@pairdraw/scene-graph'
import type { VisualBounds } from '@pairdraw/scene-graph/geometry'

import { computeContentBounds, sliceRegion } from '#core/io/formats/raster/render'

export const PDF_MODES = ['single', 'frames', 'pages'] as const
export type PDFMode = (typeof PDF_MODES)[number]

/** Most pages one PDF may hold. */
export const MAX_PDF_PAGES = 200

/** One PDF page: these nodes of this design page, sized to their bounds. */
export interface PDFPageSpec {
  pageId: string
  nodeIds: string[]
  /** Name of the frame or design page the PDF page comes from. */
  label?: string
  /** A slice's box: the page content under it, clipped, is the page. */
  clip?: VisualBounds
}

export interface PDFPlanInput {
  mode: PDFMode
  /** `single`: the nodes on the one PDF page. `frames`: one PDF page for each. */
  ids?: readonly string[]
  /** `pages`: the design pages to export, in order. */
  pageIds?: readonly string[]
  currentPageId: string
}

export class PDFPlanError extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'PDFPlanError'
  }
}

function pageIdOfNode(graph: SceneGraph, nodeId: string): string | null {
  return graph.closest(nodeId, (node) => node.type === 'CANVAS')?.id ?? null
}

function visibleChildren(graph: SceneGraph, pageId: string, includeSlices = true): string[] {
  const page = graph.getNode(pageId)
  if (!page) return []
  return page.childIds.filter((id) => {
    const node = graph.getNode(id)
    if (!node?.visible) return false
    return includeSlices || node.type !== 'SLICE'
  })
}

function slicePageSpec(
  graph: SceneGraph,
  pageId: string,
  sliceId: string,
  clip?: VisualBounds
): PDFPageSpec {
  const slice = graph.getNode(sliceId)
  const page = graph.getNode(pageId)
  return {
    pageId,
    nodeIds: page?.childIds ?? [],
    clip: clip ?? computeContentBounds(graph, [sliceId]) ?? undefined,
    label: slice?.name
  }
}

function planSinglePDFPage(graph: SceneGraph, input: PDFPlanInput): PDFPageSpec {
  const ids = input.ids?.length
    ? [...input.ids]
    : visibleChildren(graph, input.currentPageId, false)
  const sliceBox = ids.length === 1 ? sliceRegion(graph, ids) : null
  if (sliceBox && ids[0]) {
    const pageId = pageIdOfNode(graph, ids[0]) ?? input.currentPageId
    return slicePageSpec(graph, pageId, ids[0], sliceBox)
  }
  return { pageId: input.currentPageId, nodeIds: ids }
}

function planFramePDFPages(graph: SceneGraph, input: PDFPlanInput): PDFPageSpec[] {
  const ids = input.ids?.length ? [...input.ids] : visibleChildren(graph, input.currentPageId)
  return ids.map((id) => {
    const node = graph.getNode(id)
    if (!node) throw new PDFPlanError(`Node "${id}" not found`)
    const pageId = pageIdOfNode(graph, id) ?? input.currentPageId
    if (node.type === 'SLICE') return slicePageSpec(graph, pageId, id)
    return { pageId, nodeIds: [id], label: node.name }
  })
}

function planDocumentPDFPages(graph: SceneGraph, input: PDFPlanInput): PDFPageSpec[] {
  const designPages = graph.getPages()
  const selected = input.pageIds?.length
    ? input.pageIds.map((id) => {
        const page = designPages.find((candidate) => candidate.id === id)
        if (!page) throw new PDFPlanError(`Page "${id}" not found`)
        return page
      })
    : designPages
  const specs: PDFPageSpec[] = []
  for (const page of selected) {
    const ids = visibleChildren(graph, page.id, false)
    if (ids.length > 0) specs.push({ pageId: page.id, nodeIds: ids, label: page.name })
  }
  return specs
}

/**
 * Decides which PDF pages an export makes. Pure over the scene graph, so it needs neither jsPDF
 * nor a DOM. Throws PDFPlanError when the request names something missing or exports nothing.
 */
export function planPDFPages(graph: SceneGraph, input: PDFPlanInput): PDFPageSpec[] {
  let specs: PDFPageSpec[]
  if (input.mode === 'single') specs = [planSinglePDFPage(graph, input)]
  else if (input.mode === 'frames') specs = planFramePDFPages(graph, input)
  else specs = planDocumentPDFPages(graph, input)

  if (specs.every((spec) => spec.nodeIds.length === 0)) {
    throw new PDFPlanError('No visible nodes to export')
  }
  if (specs.length > MAX_PDF_PAGES) {
    throw new PDFPlanError(
      `${specs.length} PDF pages requested, the limit is ${MAX_PDF_PAGES}. Export fewer frames or pages.`
    )
  }
  return specs
}
