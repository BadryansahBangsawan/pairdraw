import { getCanvasKit } from '@pairdraw/core/canvaskit'
import { exportFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph, type Fill, type NodeType, type SceneNode } from '@pairdraw/scene-graph'
import { parseSVGPath } from '@pairdraw/scene-graph/parse-path'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import { installCanvasKitBinary } from '@/app/editor/canvas/canvaskit'
import { installBundledFonts } from '@/app/editor/fonts/bundled'

import { ROLES, type Palette, type Role } from './palette'
import { HEART, ICONS, type DemoNode, type Paint } from './scene'

const isRole = (paint: Paint): paint is Role => ROLES.some((role) => role === paint)

function solid(paint: Paint, palette: Palette): Fill {
  const hex = isRole(paint) ? palette[paint] : paint
  const channel = (at: number): number => Number.parseInt(hex.slice(at, at + 2), 16) / 255
  return {
    type: 'SOLID',
    color: { r: channel(1), g: channel(3), b: channel(5), a: 1 },
    opacity: 1,
    visible: true
  }
}

const TYPES: Record<DemoNode['kind'], NodeType> = {
  frame: 'FRAME',
  ellipse: 'ELLIPSE',
  text: 'TEXT',
  heart: 'VECTOR',
  icon: 'FRAME'
}

function add(graph: SceneGraph, parent: string, node: DemoNode, palette: Palette): void {
  const { name, x, y, width, height } = node
  const fills = node.fill ? [solid(node.fill, palette)] : []
  const layer: Partial<SceneNode> = { name, x, y, width, height, fills }
  if (node.kind === 'heart') {
    graph.createNode('VECTOR', parent, { ...layer, vectorNetwork: scaled(HEART, width / 100) })
    return
  }
  if (node.kind === 'icon') {
    const icon = graph.createNode('FRAME', parent, { ...layer, fills: [] })
    for (const path of ICONS[node.icon ?? 'bag']) {
      graph.createNode('VECTOR', icon.id, {
        ...layer,
        x: 0,
        y: 0,
        fills: [],
        strokes: fills.map((fill) => ({
          ...fill,
          weight: (width / 24) * 2,
          align: 'CENTER',
          cap: 'ROUND',
          join: 'ROUND'
        })),
        vectorNetwork: scaled(path, width / 24)
      })
    }
    return
  }
  if (node.kind === 'text') {
    Object.assign(layer, {
      text: node.text,
      fontFamily: 'Inter',
      fontSize: node.size,
      fontWeight: node.weight,
      textAlignHorizontal: node.align === 'center' ? 'CENTER' : 'LEFT',
      textAutoResize: 'HEIGHT'
    } satisfies Partial<SceneNode>)
  } else if (node.kind === 'frame') {
    layer.cornerRadius = node.radius ?? 0
    layer.clipsContent = node.clip ?? false
  }
  const created = graph.createNode(TYPES[node.kind], parent, layer)
  for (const child of node.children ?? []) add(graph, created.id, child, palette)
}

type Network = ReturnType<typeof parseSVGPath>

/** A path as editable points, at another size. */
function scaled(path: string, by: number): Network {
  const network = parseSVGPath(path)
  const grown = (point: Vector) => ({ x: point.x * by, y: point.y * by })
  return {
    ...network,
    vertices: network.vertices.map((vertex) => ({ ...vertex, ...grown(vertex) })),
    segments: network.segments.map((segment) => ({
      ...segment,
      tangentStart: grown(segment.tangentStart),
      tangentEnd: grown(segment.tangentEnd)
    }))
  }
}

export interface Drawing {
  name: string
  width: number
  height: number
  radius: number
  nodes: readonly DemoNode[]
  palette: Palette
}

/** The drawing as a `.fig` file of real layers. Loaded only when a visitor asks for the file. */
export async function writeFig(drawing: Drawing): Promise<Uint8Array> {
  // The file carries a picture of itself, which the app's own engine draws.
  installBundledFonts()
  installCanvasKitBinary()
  await getCanvasKit()
  const graph = new SceneGraph()
  const [page] = graph.getPages()
  const root = graph.createNode('FRAME', page.id, {
    name: drawing.name,
    x: 0,
    y: 0,
    width: drawing.width,
    height: drawing.height,
    cornerRadius: drawing.radius,
    clipsContent: true,
    fills: [solid('paper', drawing.palette)]
  })
  for (const node of drawing.nodes) add(graph, root.id, node, drawing.palette)
  return exportFigFile(graph, { documentName: drawing.name })
}
