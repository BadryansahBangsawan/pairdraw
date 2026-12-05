import type { DrawIOCell, DrawIOStyle } from '@pairdraw/drawio'
import type {
  ConnectorEndpoint,
  ConnectorLabelPosition,
  ConnectorLineType,
  ConnectorMagnet,
  SceneGraph,
  SceneNode,
  StrokeCap
} from '@pairdraw/scene-graph'
import {
  boundEndpoint,
  connectorSublayers,
  createConnector,
  freeEndpoint,
  layoutConnector
} from '@pairdraw/scene-graph/connectors'
import {
  getAxisAlignedBoundsInParent,
  getParentWorldMatrix,
  isTranslationOnly
} from '@pairdraw/scene-graph/coordinate'
import Matrix from '@pairdraw/scene-graph/matrix'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import { bendConnectorThrough } from '#core/layout/arrange/routes'

import { readLabel } from './label'
import { dashOf, labelFields, labelFormat, lineColor } from './paint'

/** Edge styles that route at right angles, as FigJam's elbowed connectors do. */
const ELBOW_STYLES = new Set([
  'orthogonalEdgeStyle',
  'elbowEdgeStyle',
  'entityRelationEdgeStyle',
  'segmentEdgeStyle',
  'isometricEdgeStyle'
])

/**
 * The line type an edge draws: curved when `curved=1`, elbowed for a right-angled edge style or
 * an edge bent through points of its own, and straight otherwise.
 */
function lineTypeOf(edge: DrawIOCell): ConnectorLineType {
  const { values } = edge.style
  if (values.curved === '1') return 'CURVED'
  if (ELBOW_STYLES.has(values.edgeStyle ?? '') || edge.geometry.points.length > 0) return 'ELBOWED'
  return 'STRAIGHT'
}

/**
 * draw.io arrowheads and the FigJam ends that draw them: a filled triangle is FigJam's triangle
 * arrow (its "triangle" end points back, as a reversed one), an open one its line arrow.
 */
const CAPS = new Map<string, StrokeCap>([
  ['none', 'NONE'],
  ['classic', 'ARROW_EQUILATERAL'],
  ['classicThin', 'ARROW_EQUILATERAL'],
  ['block', 'ARROW_EQUILATERAL'],
  ['blockThin', 'ARROW_EQUILATERAL'],
  ['open', 'ARROW_LINES'],
  ['openThin', 'ARROW_LINES'],
  ['openAsync', 'ARROW_LINES'],
  ['async', 'ARROW_LINES'],
  ['oval', 'CIRCLE_FILLED'],
  ['diamond', 'DIAMOND_FILLED'],
  ['diamondThin', 'DIAMOND_FILLED']
])

/** An end's cap: `startArrow` is none and `endArrow` classic unless the style says otherwise. */
function capOf(style: DrawIOStyle, key: 'startArrow' | 'endArrow'): StrokeCap {
  const arrow = style.values[key] ?? (key === 'endArrow' ? 'classic' : 'none')
  const fill = style.values[key === 'endArrow' ? 'endFill' : 'startFill']
  const cap = CAPS.get(arrow) ?? 'ARROW_LINES'
  // An unfilled triangle draws as FigJam's open arrow.
  return fill === '0' && cap === 'ARROW_EQUILATERAL' ? 'ARROW_LINES' : cap
}

/**
 * Where a label sits along an edge: draw.io keeps it `x` of the way from -1 at the source to 1 at
 * the target, or in the middle.
 */
export function labelPositionOf(x: number): ConnectorLabelPosition | null {
  if (x === 0) return null
  return {
    section: x < 0 ? 'MIDDLE_TO_START' : 'MIDDLE_TO_END',
    offset: Math.min(1, Math.abs(x)),
    offAxis: 'NONE'
  }
}

/** A drawn edge, made before the layers its ends join, so it keeps its place in the order. */
export interface PendingEdge {
  connector: SceneNode
  edge: DrawIOCell
  /** Labels draw.io keeps as cells of the edge, which the connector's label takes in turn. */
  labels: DrawIOCell[]
  /** Top-left of the edge's draw.io parent on the page, in draw.io's axes. */
  origin: Vector
}

/**
 * Makes the connector an edge draws, in `parentId`, its ends free until `bindEdge` joins them.
 * Its line takes the edge's colour, width and dash.
 */
export function createEdge(
  graph: SceneGraph,
  parentId: string,
  edge: DrawIOCell,
  labels: DrawIOCell[],
  origin: Vector
): PendingEdge {
  const { style } = edge
  const connector = createConnector(
    graph,
    parentId,
    {
      start: freeEndpoint(0, 0),
      end: freeEndpoint(0, 0),
      lineType: lineTypeOf(edge),
      startCap: capOf(style, 'startArrow'),
      endCap: capOf(style, 'endArrow')
    },
    { visible: edge.visible }
  )
  const line = connectorSublayers(graph, connector)?.line
  const color = lineColor(style)
  const stroke = line?.strokes.at(0)
  if (line && stroke) {
    const weight = Number.parseFloat(style.values.strokeWidth ?? '1') || 1
    const dashPattern = dashOf(style, weight)
    graph.updateNode(line.id, {
      strokes: color ? [{ ...stroke, color: { ...color }, weight, dashPattern }] : [],
      strokeWeight: weight,
      dashPattern
    })
  }
  return { connector, edge, labels, origin }
}

/**
 * An end of an edge: bound to the layer `cellId` drew, where `exitX`/`exitY` (or `entryX`/
 * `entryY`) put it as shares of the layer's box, or by the side it picks; free at the point the
 * edge stores when it joins nothing.
 */
/**
 * The side of `box` that faces `toward`, as an edge bent through a point leaves or enters by; null
 * for a point over the box. An elbow runs square to the side the point lies beyond; a curve
 * leaves by the side a line from the box's centre to the point crosses, where draw.io ends one
 * that names no point on the layer.
 */
function sideFacing(
  box: Pick<SceneNode, 'x' | 'y' | 'width' | 'height'>,
  toward: Vector,
  curved: boolean
): ConnectorMagnet | null {
  const over =
    toward.x >= box.x &&
    toward.x <= box.x + box.width &&
    toward.y >= box.y &&
    toward.y <= box.y + box.height
  if (curved && !over) {
    const dx = toward.x - (box.x + box.width / 2)
    const dy = toward.y - (box.y + box.height / 2)
    if (Math.abs(dx) * box.height >= Math.abs(dy) * box.width) return dx > 0 ? 'RIGHT' : 'LEFT'
    return dy > 0 ? 'BOTTOM' : 'TOP'
  }
  if (toward.x > box.x + box.width) return 'RIGHT'
  if (toward.x < box.x) return 'LEFT'
  if (toward.y < box.y) return 'TOP'
  if (toward.y > box.y + box.height) return 'BOTTOM'
  return null
}

function edgeToParentLocal(
  graph: SceneGraph,
  connector: SceneNode,
  origin: Vector
): (point: Vector) => Vector {
  const parent = connector.parentId ? graph.getNode(connector.parentId) : undefined
  const parentWorld = getParentWorldMatrix(parent, graph)
  if (isTranslationOnly(parentWorld)) return (point) => point
  const parentInverse = Matrix.invert(parentWorld)
  if (!parentInverse) return (point) => point
  const toLocal = Matrix.multiply(parentInverse, Matrix.translated(origin.x, origin.y))
  return (point) => Matrix.mapPoint(toLocal, point)
}

function endpointOf(
  graph: SceneGraph,
  layerOf: (cellId: string) => string | undefined,
  edge: DrawIOCell,
  end: 'source' | 'target',
  lineType: ConnectorLineType,
  points: readonly Vector[],
  toLocal: (point: Vector) => Vector
): ConnectorEndpoint {
  const cellId = edge[end]
  const nodeId = cellId ? layerOf(cellId) : undefined
  const node = nodeId ? graph.getNode(nodeId) : undefined
  if (node) {
    const prefix = end === 'source' ? 'exit' : 'entry'
    const x = Number.parseFloat(edge.style.values[`${prefix}X`] ?? '')
    const y = Number.parseFloat(edge.style.values[`${prefix}Y`] ?? '')
    if (Number.isFinite(x) && Number.isFinite(y)) {
      return {
        nodeId: node.id,
        magnet: 'NONE',
        position: { x: x * node.width, y: y * node.height }
      }
    }
    const toward = end === 'source' ? points.at(0) : points.at(-1)
    // The point is in the edge's parent's axes, so the layer's box is taken there too, for a
    // layer nested deeper than the edge or rotated inside it as much as for a sibling.
    const edgeParentId = layerOf(edge.parent)
    const box =
      edgeParentId &&
      (node.parentId !== edgeParentId || node.rotation !== 0 || node.flipX || node.flipY)
        ? getAxisAlignedBoundsInParent([node], edgeParentId, graph)
        : node
    const facing = toward ? sideFacing(box, toward, lineType === 'CURVED') : null
    return boundEndpoint(node.id, lineType === 'STRAIGHT' ? 'CENTER' : (facing ?? 'AUTO'))
  }
  const point = end === 'source' ? edge.geometry.sourcePoint : edge.geometry.targetPoint
  return point ? freeEndpoint(toLocal(point).x, toLocal(point).y) : freeEndpoint(0, 0)
}

/**
 * Joins a connector's ends to the layers its edge connects, routes it through the edge's bend
 * points, and gives it the edge's label where draw.io placed it. Labels beyond the first come
 * back for the caller to draw as text.
 */
export function bindEdge(
  graph: SceneGraph,
  { connector, edge, labels, origin }: PendingEdge,
  layerOf: (cellId: string) => string | undefined
): DrawIOCell[] {
  const lineType = connector.connectorLineType
  const toLocal = edgeToParentLocal(graph, connector, origin)
  const points = edge.geometry.points.map(toLocal)
  graph.updateNode(connector.id, {
    connectorStart: endpointOf(graph, layerOf, edge, 'source', lineType, points, toLocal),
    connectorEnd: endpointOf(graph, layerOf, edge, 'target', lineType, points, toLocal)
  })
  const own = edge.value ? [edge] : []
  const all = [...own, ...labels]
  const label = all.at(0)
  const extra = all.slice(1)
  const parts = connectorSublayers(graph, connector)
  // The label takes the edge's font even while empty, ready to be typed into.
  if (parts) graph.updateNode(parts.label.id, labelFields(edge.style))
  if (label && parts) {
    const format = labelFormat(label.style)
    const read = readLabel(label.value, label.style.values.html === '1', format)
    graph.updateNode(parts.label.id, {
      ...labelFields(label.style, format),
      text: read.text,
      styleRuns: read.runs
    })
    const at = label === edge ? edge.geometry.x : label.geometry.x
    graph.updateNode(connector.id, { connectorLabelPosition: labelPositionOf(at) })
  }
  layoutConnector(graph, connector)
  bendConnectorThrough(graph, connector, points)
  rememberEdge(graph, connector, edge)
  return extra
}

/**
 * Keeps the edge cell a connector was read from on its source metadata, so a write can return
 * the route and style the author set while nothing about the connector was edited.
 */
function rememberEdge(graph: SceneGraph, connector: SceneNode, edge: DrawIOCell): void {
  const live = graph.getNode(connector.id)
  if (!live) return
  live.source.drawio = {
    styleNames: [...edge.style.names],
    styleValues: { ...edge.style.values },
    labelX: edge.geometry.x,
    points: edge.geometry.points.map((point) => ({ ...point })),
    sourcePoint: edge.geometry.sourcePoint ? { ...edge.geometry.sourcePoint } : null,
    targetPoint: edge.geometry.targetPoint ? { ...edge.geometry.targetPoint } : null
  }
}

/**
 * The edge cell a connector was read from, while nothing shaping it has been edited since: its
 * own route, its line and label, its enclosing layers, or an end's layer and the layers that
 * place it. Null once any of those changed, so the writer routes the connector from its live state.
 */
export function keptEdge(
  graph: SceneGraph,
  connector: SceneNode
): NonNullable<SceneNode['source']['drawio']> | null {
  const kept = connector.source.drawio
  if (!kept) return null
  const parts = connectorSublayers(graph, connector)
  if (!parts) return null
  // Layout and its derived fields move or size a connector and its parts without the author
  // touching the edge itself; only a change to what the edge draws or says counts as an edit.
  const appearsEdited = (node: SceneNode) =>
    node.source.editedFields.some((field) => !isDerivedField(field) && !isPlacementField(field))
  if (appearsEdited(connector) || appearsEdited(parts.line) || appearsEdited(parts.label))
    return null
  for (const startId of [
    connector.parentId,
    connector.connectorStart?.nodeId,
    connector.connectorEnd?.nodeId
  ]) {
    if (!startId) continue
    const edited = graph.closest(
      startId,
      (layer) =>
        layer.type === 'CANVAS' || layer.source.editedFields.some((field) => !isDerivedField(field))
    )
    if (edited && edited.type !== 'CANVAS') return null
  }
  return kept
}

/** Fields the layout pass computes; writing them is not an edit of the document. */
function isDerivedField(field: string): boolean {
  return field.startsWith('derived') || field === 'textPicture'
}

/** A part's box, placed by its connector rather than set by hand. */
const PLACEMENT_FIELDS: Record<string, true> = {
  x: true,
  y: true,
  width: true,
  height: true,
  rotation: true
}

function isPlacementField(field: string): boolean {
  return Object.hasOwn(PLACEMENT_FIELDS, field)
}
