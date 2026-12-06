import { afterAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { DOMParser, type Element as XMLElement } from '@xmldom/xmldom'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { createEditor } from '@pairdraw/core/editor'
import {
  comparePNGs,
  createCanvasKitRasterCodec,
  initCanvasKit,
  renderNodesToImage
} from '@pairdraw/core/io/formats/raster'
import { createSVGNodes, renderNodesToSVG, renderRegionSVG } from '@pairdraw/core/io/formats/svg'
import { encodePathCommandsBlob } from '@pairdraw/fig/node-change'
import { SceneGraph, type Fill, type MaskType } from '@pairdraw/scene-graph'

import { booleanPathResolver } from '#core/io/formats/boolean-path'
import { renderNodesToLaidOutSVG } from '#core/io/formats/svg/text/layout'

const ck = await initCanvasKit()
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1)))
const rasterCodec = createCanvasKitRasterCodec(ck)
afterAll(() => renderer.destroy())

const ALLOWED_CLIP_PATH_CHILDREN = new Set(
  'path rect circle ellipse line polygon polyline text use title desc metadata animate animateMotion animateTransform mpath set'.split(
    ' '
  )
)

function clipPathElements(svg: string) {
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  return Array.from(doc.getElementsByTagName('clipPath'))
}

function directElementChildren(parent: XMLElement): XMLElement[] {
  return Array.from(parent.childNodes).filter((child): child is XMLElement => child.nodeType === 1)
}

function assertValidClipPaths(svg: string): XMLElement[] {
  const clipPaths = clipPathElements(svg)
  expect(clipPaths.length).toBeGreaterThan(0)
  for (const clipPath of clipPaths) {
    expect(clipPath.getElementsByTagName('g').length).toBe(0)
    const children = directElementChildren(clipPath)
    for (const child of children) {
      expect(ALLOWED_CLIP_PATH_CHILDREN.has(child.tagName)).toBe(true)
    }
  }
  return clipPaths
}

function vectorMaskScene(buildMask: (graph: SceneGraph, frameId: string, pageId: string) => void): {
  graph: SceneGraph
  page: string
  frameId: string
} {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
  buildMask(graph, frame.id, page)
  graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })
  return { graph, page, frameId: frame.id }
}

function boxBlob(x1: number, y1: number, x2: number, y2: number): Uint8Array {
  return encodePathCommandsBlob([
    { type: 'M', x: x1, y: y1 },
    { type: 'L', x: x2, y: y1 },
    { type: 'L', x: x2, y: y2 },
    { type: 'L', x: x1, y: y2 },
    { type: 'Z' }
  ])
}

/** Two nested boxes as one even-odd path, the band between their edges. */
function ringBlob(
  outer: [number, number, number, number],
  inner: [number, number, number, number]
): Uint8Array {
  const contour = ([x1, y1, x2, y2]: [number, number, number, number]) => [
    { type: 'M' as const, x: x1, y: y1 },
    { type: 'L' as const, x: x2, y: y1 },
    { type: 'L' as const, x: x2, y: y2 },
    { type: 'L' as const, x: x1, y: y2 },
    { type: 'Z' as const }
  ]
  return encodePathCommandsBlob([...contour(outer), ...contour(inner)])
}

function assertSVGClipsLikeCanvas(
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  svg: string
) {
  const canvasPNG = renderCanvasPNG(graph, pageId, nodeIds)
  const svgPNG = renderSVGAsCanvasPNG(svg)
  const comparison = expectDefined(comparePNGs(rasterCodec, canvasPNG, svgPNG))
  expect(comparison.changedPixels).toBe(0)
}

function renderCanvasPNG(graph: SceneGraph, pageId: string, nodeIds: string[]) {
  return expectDefined(
    renderNodesToImage(ck, renderer, graph, pageId, nodeIds, {
      scale: 1,
      format: 'PNG',
      trimTransparent: false
    }),
    'canvas PNG'
  )
}

function renderSVGAsCanvasPNG(svg: string) {
  const importedGraph = new SceneGraph()
  const importedPage = importedGraph.getPages()[0].id
  const root = expectDefined(createSVGNodes(importedGraph, importedPage, svg), 'imported SVG root')
  root.fills = []
  return renderCanvasPNG(importedGraph, importedPage, [root.id])
}

const solid = (r: number, g: number, b: number) => ({
  type: 'SOLID' as const,
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true
})
const white = solid(1, 1, 1)
const red = solid(1, 0, 0)
const blue = solid(0, 0, 1)

/** A frame with a layer before the mask, the mask, and one masked layer after it. */
function masked(maskType: MaskType) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: 200, height: 200 })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Before',
    x: 0,
    y: 120,
    width: 40,
    height: 40,
    fills: [blue]
  })
  const mask = graph.createNode('RECTANGLE', frame.id, {
    name: 'Mask',
    x: 10,
    y: 10,
    width: 50,
    height: 50,
    isMask: true,
    maskType,
    fills: [white]
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Masked',
    x: 0,
    y: 0,
    width: 150,
    height: 150,
    fills: [red]
  })
  return { graph, page, frame, mask }
}

function renderFrameSVG(graph: SceneGraph, page: string, id: string): string {
  return expectDefined(renderNodesToSVG(graph, page, [id], { xmlDeclaration: false }))
}

function exported(maskType: MaskType): string {
  const { graph, page, frame } = masked(maskType)
  return renderFrameSVG(graph, page, frame.id)
}

describe('shape masks exported to SVG', () => {
  test('an alpha mask draws its layer into a mask and applies it to the layers after it', () => {
    const svg = exported('ALPHA')
    const definition = expectDefined(/<mask [^>]*mask-type="alpha"[^>]*>[\s\S]*?<\/mask>/.exec(svg))
    expect(definition[0]).toContain('width="50"')
    const applied = expectDefined(/<g mask="url\(#[^)]+\)">/.exec(svg))
    expect(applied.index).toBeGreaterThan(definition.index)
    // Only the layer after the mask is masked, and it is inside the masked group.
    const before = expectDefined(/<rect width="40" height="40" fill="#0000FF"/.exec(svg))
    expect(before.index).toBeLessThan(applied.index)
    const maskedLayer = expectDefined(/<rect width="150" height="150" fill="#FF0000"/.exec(svg))
    expect(maskedLayer.index).toBeGreaterThan(applied.index)
  })

  test('a luminance mask keeps the drawn luminance of its layer', () => {
    const svg = exported('LUMINANCE')
    expect(svg).toContain('<mask ')
    expect(svg).not.toContain('mask-type="alpha"')
    const definition = expectDefined(/<mask [^>]*>[\s\S]*?<\/mask>/.exec(svg))
    expect(definition[0]).toContain('fill="#FFFFFF"')
  })

  test('a vector mask clips the layers after it to the mask outline', () => {
    const svg = exported('VECTOR')
    assertValidClipPaths(svg)
    const definition = expectDefined(/<clipPath [^>]*>[\s\S]*?<\/clipPath>/.exec(svg))
    expect(definition[0]).toContain('width="50"')
    const applied = expectDefined(/<g clip-path="url\(#[^)]+\)">/.exec(svg))
    expect(applied.index).toBeGreaterThan(definition.index)
    expect(svg).not.toMatch(/<mask/)
  })

  test('consecutive masks all apply to the layers after them', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', page, { width: 200, height: 200 })
    graph.createNode('RECTANGLE', frame.id, {
      x: 10,
      y: 10,
      width: 50,
      height: 50,
      isMask: true,
      maskType: 'ALPHA',
      fills: [white]
    })
    graph.createNode('ELLIPSE', frame.id, {
      x: 60,
      y: 10,
      width: 50,
      height: 50,
      isMask: true,
      maskType: 'ALPHA',
      fills: [white]
    })
    graph.createNode('RECTANGLE', frame.id, { x: 0, y: 0, width: 150, height: 150, fills: [red] })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frame.id], { xmlDeclaration: false }))
    expect(svg.match(/<mask /g)?.length).toBe(2)
    expect(svg.match(/<g mask="url\(#[^)]+\)">/g)?.length).toBe(2)
  })

  test('a mask with nothing after it draws nothing', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', page, { width: 200, height: 200 })
    graph.createNode('RECTANGLE', frame.id, {
      name: 'Lonely mask',
      width: 50,
      height: 50,
      isMask: true,
      maskType: 'ALPHA',
      fills: [white]
    })
    expect(renderNodesToSVG(graph, page, [frame.id], { xmlDeclaration: false })).toBeNull()
  })

  test('a hidden mask neither draws nor masks', () => {
    const { graph, page, frame } = masked('ALPHA')
    const mask = expectDefined(graph.getChildren(frame.id).find((child) => child.isMask))
    mask.visible = false
    const svg = expectDefined(renderNodesToSVG(graph, page, [frame.id], { xmlDeclaration: false }))
    expect(svg).not.toContain('<mask')
    expect(svg).toContain('fill="#FF0000"')
  })

  test('a positioned, rotated, and flipped vector mask puts transforms directly on valid clipPath shapes', () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      g.createNode('RECTANGLE', f, {
        x: 50,
        y: 50,
        width: 100,
        height: 40,
        rotation: 45,
        flipX: true,
        isMask: true,
        maskType: 'VECTOR',
        fills: [white]
      })
    })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
    const [clipPath] = assertValidClipPaths(svg)
    const [shape] = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(shape?.tagName).toBe('rect')
    expect(shape?.getAttribute('transform')).toContain('translate(50, 50)')
    expect(shape?.getAttribute('transform')).toContain('scale(-1, 1)')
    expect(shape?.getAttribute('transform')).toContain('rotate(45)')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('rotated ellipse, rounded polygon, and star vector masks put transforms on valid clipPath shapes', () => {
    const cases = [
      {
        type: 'ELLIPSE' as const,
        tag: 'ellipse',
        props: { x: 40, y: 30, width: 100, height: 60, rotation: 30, flipY: true }
      },
      {
        type: 'POLYGON' as const,
        tag: 'path',
        props: {
          x: 40,
          y: 30,
          width: 90,
          height: 90,
          pointCount: 5,
          cornerRadius: 8,
          rotation: 25,
          flipX: true
        }
      },
      {
        type: 'STAR' as const,
        tag: 'polygon',
        props: {
          x: 40,
          y: 30,
          width: 100,
          height: 100,
          pointCount: 5,
          starInnerRadius: 0.4,
          rotation: -20
        }
      }
    ]
    for (const shapeSpec of cases) {
      const { graph, page, frameId } = vectorMaskScene((g, f) => {
        g.createNode(shapeSpec.type, f, {
          ...shapeSpec.props,
          isMask: true,
          maskType: 'VECTOR',
          fills: [white]
        })
      })
      const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
      const [clipPath] = assertValidClipPaths(svg)
      const [shape] = directElementChildren(expectDefined(clipPath, 'clipPath'))
      expect(shape?.tagName).toBe(shapeSpec.tag)
      expect(shape?.getAttribute('transform')).toContain('translate(40, 30)')
      assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
    }
  })

  test('vector mask with evenodd vector network sets clip-rule="evenodd" directly on the path', () => {
    const loop = (pts: [number, number][], offset: number) =>
      pts.map((_, i) => ({
        start: offset + i,
        end: offset + ((i + 1) % pts.length),
        tangentStart: { x: 0, y: 0 },
        tangentEnd: { x: 0, y: 0 }
      }))
    const outerPts: [number, number][] = [
      [0, 0],
      [100, 0],
      [100, 100],
      [0, 100]
    ]
    const innerPts: [number, number][] = [
      [30, 30],
      [70, 30],
      [70, 70],
      [30, 70]
    ]
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      g.createNode('VECTOR', f, {
        x: 20,
        y: 20,
        width: 100,
        height: 100,
        rotation: 15,
        flipX: true,
        isMask: true,
        maskType: 'VECTOR',
        fills: [white],
        vectorNetwork: {
          vertices: [...outerPts, ...innerPts].map(([x, y]) => ({ x, y })),
          segments: [...loop(outerPts, 0), ...loop(innerPts, 4)],
          regions: [
            {
              windingRule: 'EVENODD',
              loops: [
                [0, 1, 2, 3],
                [4, 5, 6, 7]
              ]
            }
          ]
        }
      })
    })
    const svg = renderFrameSVG(graph, page, frameId)
    const [clipPath] = assertValidClipPaths(svg)
    const [path] = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(path?.tagName).toBe('path')
    expect(path?.getAttribute('clip-rule')).toBe('evenodd')
    expect(path?.getAttribute('transform')).toContain('translate(20, 20)')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('vector mask with fillGeometry sets clip-rule="evenodd" and skips invisible path fills', () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      g.createNode('VECTOR', f, {
        x: 20,
        y: 20,
        width: 100,
        height: 100,
        rotation: 10,
        isMask: true,
        maskType: 'VECTOR',
        fills: [white],
        fillGeometry: [
          {
            windingRule: 'EVENODD',
            commandsBlob: new Uint8Array([...boxBlob(0, 0, 100, 100), ...boxBlob(30, 30, 70, 70)])
          },
          {
            windingRule: 'NONZERO',
            commandsBlob: boxBlob(110, 0, 140, 30),
            fills: [{ ...white, visible: false }]
          }
        ]
      })
    })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
    const [clipPath] = assertValidClipPaths(svg)
    const paths = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(paths).toHaveLength(1)
    expect(paths[0]?.tagName).toBe('path')
    expect(paths[0]?.getAttribute('clip-rule')).toBe('evenodd')
    expect(paths[0]?.getAttribute('transform')).toContain('translate(20, 20)')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('boolean operation vector mask emits a direct clipPath path with clip-rule="evenodd"', async () => {
    const editor = createEditor()
    const page = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
    const outer = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 20,
      y: 20,
      width: 100,
      height: 100,
      fills: [white]
    })
    const inner = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 45,
      y: 45,
      width: 50,
      height: 50,
      fills: [white]
    })
    editor.select([outer.id, inner.id])
    const created = expectDefined(editor.booleanOperationSelected('SUBTRACT'), 'boolean')
    const boolId = typeof created === 'string' ? created : created.id
    editor.graph.updateNode(boolId, { rotation: 20, isMask: true, maskType: 'VECTOR' })
    editor.graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })

    const resolveBoolean = await booleanPathResolver(ck, renderer)
    const svg = expectDefined(
      renderNodesToSVG(editor.graph, page, [frame.id], {
        xmlDeclaration: false,
        booleanPath: resolveBoolean
      })
    )
    const [clipPath] = assertValidClipPaths(svg)
    const [path] = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(path?.tagName).toBe('path')
    expect(path?.getAttribute('clip-rule')).toBe('evenodd')
    expect(path?.getAttribute('transform')).toContain('rotate(20')
    assertSVGClipsLikeCanvas(editor.graph, page, [frame.id], svg)
  })

  test('text vector mask places text directly inside clipPath with its transform', () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      g.createNode('TEXT', f, {
        x: 30,
        y: 40,
        width: 120,
        height: 40,
        rotation: 15,
        flipY: true,
        text: 'MASK',
        fontSize: 32,
        isMask: true,
        maskType: 'VECTOR',
        fills: [white]
      })
    })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
    const [clipPath] = assertValidClipPaths(svg)
    const [textEl] = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(textEl?.tagName).toBe('text')
    expect(textEl?.getAttribute('transform')).toContain('translate(30, 40)')
    expect(textEl?.getAttribute('transform')).toContain('scale(1, -1)')
    expect(textEl?.getAttribute('transform')).toContain('rotate(15)')
  })

  test('group and instance vector masks flatten nested transforms onto their shapes', () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      const group = g.createNode('GROUP', f, {
        x: 20,
        y: 20,
        width: 100,
        height: 100,
        rotation: 30,
        isMask: true,
        maskType: 'VECTOR'
      })
      g.createNode('RECTANGLE', group.id, { x: 0, y: 0, width: 40, height: 40, fills: [white] })
      g.createNode('ELLIPSE', group.id, {
        x: 50,
        y: 50,
        width: 40,
        height: 40,
        flipX: true,
        fills: [white]
      })
    })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
    const [clipPath] = assertValidClipPaths(svg)
    const shapes = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(shapes.map((el) => el.tagName)).toEqual(['rect', 'ellipse'])
    expect(shapes[0]?.getAttribute('transform')).toContain('rotate(30')
    expect(shapes[1]?.getAttribute('transform')).toContain('translate(50, 50)')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)

    const comp = graph.createNode('COMPONENT', page, { width: 80, height: 80, fills: [] })
    graph.createNode('RECTANGLE', comp.id, { x: 10, y: 10, width: 60, height: 60, fills: [white] })
    const instFrame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
    graph.createInstance(comp.id, instFrame.id, {
      x: 40,
      y: 40,
      rotation: 45,
      isMask: true,
      maskType: 'VECTOR'
    })
    graph.createNode('RECTANGLE', instFrame.id, { width: 200, height: 200, fills: [red] })
    const instSVG = expectDefined(
      renderNodesToSVG(graph, page, [instFrame.id], { xmlDeclaration: false })
    )
    assertValidClipPaths(instSVG)
    assertSVGClipsLikeCanvas(graph, page, [instFrame.id], instSVG)
  })

  test('clipsContent frame vector mask clips its transformed children without <g>', () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      const maskFrame = g.createNode('FRAME', f, {
        x: 30,
        y: 30,
        width: 60,
        height: 60,
        rotation: 20,
        clipsContent: true,
        isMask: true,
        maskType: 'VECTOR',
        fills: []
      })
      g.createNode('RECTANGLE', maskFrame.id, {
        x: 20,
        y: 20,
        width: 100,
        height: 100,
        fills: [white]
      })
    })
    const svg = expectDefined(renderNodesToSVG(graph, page, [frameId], { xmlDeclaration: false }))
    const clipPaths = assertValidClipPaths(svg)
    expect(clipPaths.length).toBe(2)
    const outerClip = expectDefined(
      clipPaths.find((cp) => directElementChildren(cp)[0]?.getAttribute('width') === '100')
    )
    const innerClip = expectDefined(
      clipPaths.find((cp) => directElementChildren(cp)[0]?.getAttribute('width') === '60')
    )
    const childShape = directElementChildren(outerClip)[0]
    expect(childShape?.getAttribute('clip-path')).toBe(`url(#${innerClip.getAttribute('id')})`)
    expect(childShape?.getAttribute('transform')).toContain('translate(30, 30)')
    expect(childShape?.getAttribute('transform')).toContain('translate(20, 20)')
    expect(directElementChildren(innerClip)[0]?.getAttribute('transform')).toBe(
      'matrix(1 0 0 1 -20 -20)'
    )
  })

  test('vector mask drops unused filters/gradients, hides opacity 0, and works in renderRegionSVG', () => {
    const { graph, page } = vectorMaskScene((g, f) => {
      g.createNode('RECTANGLE', f, {
        x: 20,
        y: 20,
        width: 80,
        height: 80,
        rotation: 45,
        flipX: true,
        isMask: true,
        maskType: 'VECTOR',
        fills: [
          {
            type: 'GRADIENT_LINEAR',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 1,
            visible: true,
            gradientStops: [
              { position: 0, color: { r: 1, g: 1, b: 1, a: 1 } },
              { position: 1, color: { r: 0, g: 0, b: 0, a: 1 } }
            ],
            gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
          },
          white
        ],
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            weight: 4,
            opacity: 1,
            visible: true,
            align: 'INSIDE'
          }
        ],
        effects: [
          {
            type: 'DROP_SHADOW',
            color: { r: 0, g: 0, b: 0, a: 0.5 },
            offset: { x: 0, y: 4 },
            radius: 8,
            spread: 0,
            visible: true
          }
        ]
      })
    })
    const regionSVG = expectDefined(
      renderRegionSVG(
        graph,
        page,
        { minX: 0, minY: 0, maxX: 200, maxY: 200 },
        { xmlDeclaration: false }
      )
    )
    assertValidClipPaths(regionSVG)
    expect(regionSVG).not.toContain('<filter')
    expect(regionSVG).not.toContain('<linearGradient')

    const zero = vectorMaskScene((g, f) => {
      g.createNode('RECTANGLE', f, {
        x: 10,
        y: 10,
        width: 50,
        height: 50,
        opacity: 0,
        isMask: true,
        maskType: 'VECTOR',
        fills: [white]
      })
    })
    const zeroSVG = expectDefined(
      renderNodesToSVG(zero.graph, zero.page, [zero.frameId], { xmlDeclaration: false })
    )
    const [emptyClip] = clipPathElements(zeroSVG)
    expect(directElementChildren(expectDefined(emptyClip, 'empty clipPath'))).toHaveLength(0)
  })
})

describe('consecutive vector masks exported to SVG', () => {
  test('a run of vector masks clips to their union, as the canvas draws it', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
    graph.createNode('RECTANGLE', frame.id, {
      name: 'Mask A',
      x: 10,
      y: 10,
      width: 100,
      height: 100,
      isMask: true,
      maskType: 'VECTOR',
      fills: [white]
    })
    graph.createNode('RECTANGLE', frame.id, {
      name: 'Mask B',
      x: 80,
      y: 60,
      width: 110,
      height: 110,
      isMask: true,
      maskType: 'VECTOR',
      fills: [white]
    })
    graph.createNode('RECTANGLE', frame.id, {
      name: 'Masked',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      fills: [red]
    })

    const svg = renderFrameSVG(graph, page, frame.id)
    assertSVGClipsLikeCanvas(graph, page, [frame.id], svg)
    const clipPaths = assertValidClipPaths(svg)
    expect(clipPaths).toHaveLength(1)
    expect(directElementChildren(expectDefined(clipPaths[0], 'clipPath'))).toHaveLength(2)
    expect(svg.match(/<g clip-path="url\(#[^)]+\)">/g)?.length).toBe(1)
  })

  test('consecutive vector masks inside a group mask clip to their union', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
    const group = graph.createNode('GROUP', frame.id, {
      name: 'Mask group',
      x: 30,
      y: 30,
      width: 140,
      height: 140,
      isMask: true,
      maskType: 'VECTOR'
    })
    graph.createNode('RECTANGLE', group.id, {
      name: 'Mask A',
      width: 100,
      height: 100,
      isMask: true,
      maskType: 'VECTOR',
      fills: [white]
    })
    graph.createNode('RECTANGLE', group.id, {
      name: 'Mask B',
      x: 40,
      y: 40,
      width: 100,
      height: 100,
      isMask: true,
      maskType: 'VECTOR',
      fills: [white]
    })
    graph.createNode('RECTANGLE', group.id, {
      name: 'Content',
      width: 140,
      height: 140,
      fills: [white]
    })
    graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })

    const svg = renderFrameSVG(graph, page, frame.id)
    const clipPaths = assertValidClipPaths(svg)
    // The pair shares one clip; a clip applied inside another clip path intersects instead.
    expect(clipPaths).toHaveLength(2)
    const unionClip = expectDefined(
      clipPaths.find((clipPath) => directElementChildren(clipPath).length === 2),
      'union clip'
    )
    for (const shape of directElementChildren(unionClip)) {
      expect(shape.getAttribute('clip-path')).toBeNull()
    }
    const groupClip = expectDefined(
      clipPaths.find((clipPath) => clipPath !== unionClip),
      'group clip'
    )
    expect(directElementChildren(groupClip)[0]?.getAttribute('clip-path')).toBe(
      `url(#${unionClip.getAttribute('id')})`
    )
  })
})

describe('stroked vector masks exported to SVG', () => {
  const strokedEllipse = (fills: Fill[], align: 'CENTER' | 'OUTSIDE') =>
    vectorMaskScene((g, f) => {
      g.createNode('ELLIPSE', f, {
        name: 'Stroked mask',
        x: 40,
        y: 60,
        width: 120,
        height: 80,
        rotation: 30,
        isMask: true,
        maskType: 'VECTOR',
        fills,
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            weight: 20,
            opacity: 1,
            visible: true,
            align
          }
        ]
      })
    })

  async function exportLaidOut(graph: SceneGraph, page: string, id: string): Promise<string> {
    return expectDefined(
      await renderNodesToLaidOutSVG(graph, page, [id], { xmlDeclaration: false }, ck, renderer)
    )
  }

  test('a centered stroke band joins the clip around a filled ellipse mask', async () => {
    const { graph, page, frameId } = strokedEllipse([white], 'CENTER')
    const svg = await exportLaidOut(graph, page, frameId)
    const [clipPath] = assertValidClipPaths(svg)
    const shapes = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(
      shapes.filter((shape) => shape.tagName === 'path' && shape.getAttribute('d'))
    ).not.toHaveLength(0)
    expect(svg).not.toContain('<mask')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('a stroke-only mask clips to the stroke band instead of nothing', async () => {
    const { graph, page, frameId } = strokedEllipse([], 'CENTER')
    const svg = await exportLaidOut(graph, page, frameId)
    assertValidClipPaths(svg)
    expect(svg).not.toContain('<mask')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('an outside stroke-only mask clips to the band outside the ellipse', async () => {
    const { graph, page, frameId } = strokedEllipse([], 'OUTSIDE')
    const svg = await exportLaidOut(graph, page, frameId)
    assertValidClipPaths(svg)
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('a mask with only saved stroke geometry keeps its stroke band', async () => {
    const { graph, page, frameId } = vectorMaskScene((g, f) => {
      g.createNode('VECTOR', f, {
        name: 'Saved band mask',
        x: 20,
        y: 20,
        width: 120,
        height: 80,
        rotation: 30,
        isMask: true,
        maskType: 'VECTOR',
        fills: [],
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            weight: 20,
            opacity: 1,
            visible: true,
            align: 'CENTER'
          }
        ],
        strokeGeometry: [
          {
            windingRule: 'EVENODD',
            commandsBlob: ringBlob([-10, -10, 130, 90], [10, 10, 110, 70])
          }
        ]
      })
    })
    const svg = await exportLaidOut(graph, page, frameId)
    const [clipPath] = assertValidClipPaths(svg)
    const shapes = directElementChildren(expectDefined(clipPath, 'clipPath'))
    expect(shapes).toHaveLength(1)
    expect(shapes[0]?.getAttribute('clip-rule')).toBe('evenodd')
    assertSVGClipsLikeCanvas(graph, page, [frameId], svg)
  })

  test('a stroke-only boolean mask clips to its band without the operands behind it', async () => {
    const editor = createEditor()
    const page = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
    const outer = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 20,
      y: 20,
      width: 100,
      height: 100,
      fills: [white]
    })
    const inner = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 45,
      y: 45,
      width: 50,
      height: 50,
      fills: [white]
    })
    editor.select([outer.id, inner.id])
    const created = expectDefined(editor.booleanOperationSelected('SUBTRACT'), 'boolean')
    const boolId = typeof created === 'string' ? created : created.id
    editor.graph.updateNode(boolId, {
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 20,
          opacity: 1,
          visible: true,
          align: 'CENTER'
        }
      ]
    })
    editor.graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })

    // No booleanPath option: the stroke outline resolves the boolean result on its own.
    const svg = await exportLaidOut(editor.graph, page, frame.id)
    const [clipPath] = assertValidClipPaths(svg)
    expect(directElementChildren(expectDefined(clipPath, 'clipPath'))).toHaveLength(1)
    assertSVGClipsLikeCanvas(editor.graph, page, [frame.id], svg)
  })
})
