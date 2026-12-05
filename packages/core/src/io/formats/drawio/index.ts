import type { DrawIOCell, DrawIOFile, DrawIOPage, DrawIOStyle } from '@pairdraw/drawio'
import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { connectorRoute, placeConnectorLabel } from '@pairdraw/scene-graph/connectors'
import {
  getNodeLocalMatrix,
  getParentWorldMatrix,
  isTranslationOnly
} from '@pairdraw/scene-graph/coordinate'
import { createShapeWithText } from '@pairdraw/scene-graph/generated'
import { fitEnclosingGroups } from '@pairdraw/scene-graph/group-bounds'
import Matrix, { type Mat3 } from '@pairdraw/scene-graph/matrix'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'

import { bindEdge, createEdge, labelPositionOf, type PendingEdge } from './edges'
import { readLabel } from './label'
import { labelFields, labelFormat, shapePaint } from './paint'
import { shapeName, vertexKind } from './shapes'

/** A cell's label as text and runs, in the cell's own style. */
function labelOf(cell: DrawIOCell) {
  const format = labelFormat(cell.style)
  return { format, ...readLabel(cell.value, cell.style.values.html === '1', format) }
}

/**
 * A cell's turn and mirrors as a layer's. draw.io mirrors a cell about its centre and then turns
 * it, negating the turn when it mirrors one way only; a layer turns and then mirrors, so that
 * turn is the layer's own. `ownFlipH` is a mirror the shape itself stands for, as a left
 * parallelogram is draw.io's mirrored one.
 */
function placementOf(style: DrawIOStyle, ownFlipH = false) {
  const flipX = style.values.flipH === '1' && !ownFlipH
  const flipY = style.values.flipV === '1'
  const turn = Number(style.values.rotation ?? 0) || 0
  return { flipX, flipY, rotation: flipX === flipY ? turn : -turn }
}

/**
 * Local `x, y, rotation, flipX, flipY` inside `parentWorld` for a draw.io cell placed on the
 * page at `parentOrigin + box` with `own` turn and mirrors (draw.io does not turn or mirror
 * children with their container).
 */
function localPlacement(
  parentWorld: Mat3,
  parentOrigin: Vector,
  type: SceneNode['type'],
  box: Rect,
  own: { flipX: boolean; flipY: boolean; rotation: number }
) {
  if (isTranslationOnly(parentWorld)) return { x: box.x, y: box.y, ...own }
  const pageBox = {
    x: parentOrigin.x + box.x,
    y: parentOrigin.y + box.y,
    width: box.width,
    height: box.height
  }
  const world = getNodeLocalMatrix({ type, ...pageBox, ...own })
  const parentInverse = Matrix.invert(parentWorld)
  if (!parentInverse) return { x: box.x, y: box.y, ...own }
  const local = Matrix.multiply(parentInverse, world)
  const [a, b, , c, d] = local
  const det = a * d - b * c
  const parentDet = parentWorld[0] * parentWorld[4] - parentWorld[1] * parentWorld[3]
  let flipX = false
  let flipY = false
  if (det < 0) {
    if (own.flipY && !own.flipX && parentDet > 0) flipY = true
    else flipX = true
  } else if (own.flipX && own.flipY && parentDet > 0) {
    flipX = true
    flipY = true
  }
  const sx = flipX ? -1 : 1
  const sy = flipY ? -1 : 1
  let rotation = (Math.atan2(sy * c, sx * a) * 180) / Math.PI
  if (Math.abs(rotation) < 1e-9) rotation = 0
  const origin = getNodeLocalMatrix(
    { type, x: 0, y: 0, width: box.width, height: box.height, rotation, flipX, flipY },
    { x: 0, y: 0 }
  )
  return { x: local[2] - origin[2], y: local[5] - origin[5], rotation, flipX, flipY }
}

/** The first line of a label, as a layer's name. */
function nameOf(text: string, fallback: string): string {
  return text.split('\n')[0]?.trim() || fallback
}

/**
 * The name Pairdraw wrote into a cell's style. draw.io has no field of its own for a layer whose
 * cell draws no text, and a text cell's label is its content, so the name travels beside them.
 */
function writtenName(style: DrawIOStyle): string | undefined {
  const value = style.values.pairdrawName
  if (value === undefined) return undefined
  try {
    return decodeURIComponent(value)
  } catch {
    return undefined
  }
}

/** A layer's name: the one Pairdraw wrote, else the first line of its label. */
function layerName(style: DrawIOStyle, text: string, fallback: string): string {
  return writtenName(style) ?? nameOf(text, fallback)
}

/** Builds one draw.io page's cells into `pageId`, in draw.io's drawing order. */
class PageBuilder {
  /** The layer each draw.io cell or layer became. */
  private readonly layers = new Map<string, string>()
  private readonly origins = new Map<string, Vector>()
  private readonly edges: PendingEdge[] = []
  private readonly groups: string[] = []

  constructor(
    private readonly graph: SceneGraph,
    private readonly page: DrawIOPage,
    private readonly pageId: string
  ) {}

  build() {
    const { graph, page, pageId } = this
    this.origins.set(page.rootId, { x: 0, y: 0 })
    // One layer draws straight onto the page; several each become a group named after it, as
    // does a single layer that is hidden or locked, so it stays so.
    for (const [index, layer] of page.layers.entries()) {
      this.origins.set(layer.id, { x: 0, y: 0 })
      if (page.layers.length === 1 && layer.visible && !layer.locked) {
        this.layers.set(layer.id, pageId)
        continue
      }
      const group = graph.createNode('GROUP', pageId, {
        name: layer.name || `Layer ${index + 1}`,
        visible: layer.visible,
        locked: layer.locked
      })
      this.layers.set(layer.id, group.id)
      this.groups.push(group.id)
    }
    const parents = new Set(page.cells.map((cell) => cell.parent))
    const labelsOf = new Map<string, DrawIOCell[]>()
    const edgeIds = new Set(
      page.cells.filter((cell) => cell.kind === 'edge').map((cell) => cell.id)
    )
    for (const cell of page.cells) {
      // A vertex inside an edge is one of its labels.
      if (edgeIds.has(cell.parent)) {
        const labels = labelsOf.get(cell.parent) ?? []
        labels.push(cell)
        labelsOf.set(cell.parent, labels)
      }
    }
    const cells = new Map(page.cells.map((cell) => [cell.id, cell]))
    const placing = new Set<string>()
    const place = (cell: DrawIOCell) => {
      if (edgeIds.has(cell.parent) || this.layers.has(cell.id) || placing.has(cell.id)) return
      placing.add(cell.id)
      // A cell listed before its parent, as draw.io's format allows, waits for the parent.
      const parent = cells.get(cell.parent)
      if (parent) place(parent)
      const parentId = this.layers.get(cell.parent) ?? pageId
      const parentOrigin = this.origins.get(cell.parent) ?? { x: 0, y: 0 }
      if (cell.kind === 'edge') {
        const pending = createEdge(graph, parentId, cell, labelsOf.get(cell.id) ?? [], parentOrigin)
        this.layers.set(cell.id, pending.connector.id)
        this.edges.push(pending)
        return
      }
      this.origins.set(cell.id, {
        x: parentOrigin.x + cell.geometry.x,
        y: parentOrigin.y + cell.geometry.y
      })
      const node = this.vertex(cell, parentId, parents.has(cell.id), parentOrigin)
      this.layers.set(cell.id, node.id)
    }
    for (const cell of page.cells) place(cell)
    const layerOf = (cellId: string) => this.layers.get(cellId)
    for (const pending of this.edges) {
      for (const extra of bindEdge(graph, pending, layerOf)) this.edgeText(pending, extra)
    }
    // Groups fit around what they hold, the innermost first.
    // One pass fits every group and its ancestors once; fitting per group walks the chain above
    // that group again for each of them, which on a deep draw.io drawing is most of the import.
    fitEnclosingGroups(graph, this.groups)
  }

  private vertex(
    cell: DrawIOCell,
    parentId: string,
    hasChildren: boolean,
    parentOrigin: Vector
  ): SceneNode {
    const { graph } = this
    const { x, y, width, height } = cell.geometry
    const kind = vertexKind(cell.style, hasChildren)
    const label = labelOf(cell)
    const box = { x, y, width, height }
    const parentWorld = getParentWorldMatrix(graph.getNode(parentId), graph)
    const placeAs = (
      type: SceneNode['type'],
      area: Rect,
      own: { flipX: boolean; flipY: boolean; rotation: number }
    ) => ({
      width: area.width,
      height: area.height,
      visible: cell.visible,
      ...localPlacement(parentWorld, parentOrigin, type, area, own)
    })
    if (kind.type === 'TEXT') {
      return graph.createNode('TEXT', parentId, {
        ...placeAs('TEXT', box, placementOf(cell.style)),
        name: layerName(cell.style, label.text, 'Text'),
        ...labelFields(cell.style, label.format),
        text: label.text,
        styleRuns: label.runs,
        textAutoResize: 'NONE'
      })
    }
    if (kind.type === 'FRAME') {
      return graph.createNode('FRAME', parentId, {
        ...placeAs('FRAME', box, placementOf(cell.style)),
        ...shapePaint(cell.style),
        name: layerName(cell.style, label.text, 'Frame')
      })
    }
    if (kind.type === 'RECTANGLE') {
      const radius = Number.parseFloat(cell.style.values.pairdrawCornerRadius ?? '')
      return graph.createNode('RECTANGLE', parentId, {
        ...placeAs('RECTANGLE', box, placementOf(cell.style)),
        ...shapePaint(cell.style),
        ...(radius > 0 ? { cornerRadius: radius } : {}),
        name: layerName(cell.style, label.text, 'Rectangle')
      })
    }
    if (kind.type === 'ELLIPSE') {
      return graph.createNode('ELLIPSE', parentId, {
        ...placeAs('ELLIPSE', box, placementOf(cell.style)),
        ...shapePaint(cell.style),
        name: layerName(cell.style, label.text, 'Ellipse')
      })
    }
    if (kind.type === 'SECTION') {
      return graph.createNode('SECTION', parentId, {
        ...placeAs('SECTION', box, placementOf(cell.style)),
        ...shapePaint(cell.style),
        name: nameOf(label.text, 'Section')
      })
    }
    if (kind.type === 'GROUP') {
      const group = graph.createNode('GROUP', parentId, {
        ...placeAs('GROUP', box, { flipX: false, flipY: false, rotation: 0 }),
        name: layerName(cell.style, label.text, 'Group')
      })
      this.groups.push(group.id)
      return group
    }
    // A shape turned a quarter swaps its sides, about the centre of the box it fills.
    const quarter = Math.abs(kind.rotation) === 90
    const placed = quarter
      ? { x: x + (width - height) / 2, y: y + (height - width) / 2, width: height, height: width }
      : { x, y, width, height }
    const known = shapeName(cell.style)
    const own = placementOf(cell.style, kind.shape === 'PARALLELOGRAM_LEFT')
    return createShapeWithText(
      graph,
      parentId,
      {
        ...placeAs('SHAPE_WITH_TEXT', placed, {
          flipX: own.flipX,
          flipY: own.flipY,
          rotation: own.rotation + kind.rotation
        }),
        shapeWithTextType: kind.shape,
        // draw.io sized it, so it keeps its size, as a FigJam shape whose height was set does.
        shapeTruncates: true,
        ...shapePaint(cell.style),
        // A stencil FigJam has no shape for keeps its name, so it can be found and replaced.
        name: kind.stencil ? known : layerName(cell.style, label.text, 'Shape with text')
      },
      { ...labelFields(cell.style, label.format), text: label.text, styleRuns: label.runs }
    )
  }

  /** A label beyond an edge's first, as text where draw.io placed it along the edge. */
  private edgeText({ connector }: PendingEdge, cell: DrawIOCell) {
    const { graph } = this
    const node = graph.getNode(connector.id)
    const route = node ? connectorRoute(graph, node) : null
    if (!node?.parentId || !route) return
    const label = labelOf(cell)
    const size = { width: cell.geometry.width, height: cell.geometry.height }
    const plate = placeConnectorLabel(route.pieces, size, labelPositionOf(cell.geometry.x))?.plate
    const offset = cell.geometry.offset ?? { x: 0, y: 0 }
    graph.createNode('TEXT', node.parentId, {
      x: (plate?.x ?? 0) + offset.x,
      y: (plate?.y ?? 0) + offset.y,
      visible: cell.visible,
      name: nameOf(label.text, 'Text'),
      ...labelFields(cell.style, label.format),
      text: label.text,
      styleRuns: label.runs,
      textAutoResize: 'WIDTH_AND_HEIGHT'
    })
  }
}

/**
 * A draw.io file as layers: each page a page, its shapes FigJam shapes with text, its edges
 * connectors joined to them, its layers groups when there are several, in draw.io's drawing order.
 * Text sizes are left for layout, which measures them once fonts load.
 */
export function drawioToSceneGraph(file: DrawIOFile): SceneGraph {
  const graph = new SceneGraph()
  const first = graph.getPages().at(0)
  for (const [index, page] of file.pages.entries()) {
    const pageNode = index === 0 && first ? first : graph.addPage(page.name)
    if (index === 0) graph.updateNode(pageNode.id, { name: page.name })
    new PageBuilder(graph, page, pageNode.id).build()
  }
  // The file wrote every layer as it stands, so nothing built here is an edit of the document.
  for (const node of graph.getAllNodes()) node.source.editedFields = []
  return graph
}

export { sceneGraphToDrawIO } from './export'
