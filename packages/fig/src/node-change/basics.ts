import type { SceneNode } from '@pairdraw/scene-graph'
import { getNodeLocalMatrix } from '@pairdraw/scene-graph/coordinate'
import type { Matrix } from '@pairdraw/scene-graph/primitives'

const FIGMA_NODE_TYPES: Partial<Record<SceneNode['type'], string>> = {
  FRAME: 'FRAME',
  RECTANGLE: 'RECTANGLE',
  ROUNDED_RECTANGLE: 'ROUNDED_RECTANGLE',
  ELLIPSE: 'ELLIPSE',
  TEXT: 'TEXT',
  LINE: 'LINE',
  STAR: 'STAR',
  POLYGON: 'REGULAR_POLYGON',
  VECTOR: 'VECTOR',
  BOOLEAN_OPERATION: 'BOOLEAN_OPERATION',
  GROUP: 'FRAME',
  SECTION: 'SECTION',
  COMPONENT: 'SYMBOL',
  COMPONENT_SET: 'FRAME',
  INSTANCE: 'INSTANCE',
  CONNECTOR: 'CONNECTOR',
  SHAPE_WITH_TEXT: 'SHAPE_WITH_TEXT',
  SLICE: 'SLICE',
  STICKY: 'STICKY',
  SCRIPT: 'FRAME'
}

export function mapToFigmaType(type: SceneNode['type']): string {
  return FIGMA_NODE_TYPES[type] ?? 'RECTANGLE'
}

/** Figma's matrix for a layer is the Scene Graph's own placement, pivot and reflections included. */
export function computeExportTransform(node: SceneNode): Matrix {
  const [m00, m01, m02, m10, m11, m12] = getNodeLocalMatrix(node)
  return { m00, m01, m02, m10, m11, m12 }
}
