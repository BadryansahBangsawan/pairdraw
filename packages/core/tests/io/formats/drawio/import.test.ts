import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import {
  connectorRouteEnds,
  connectorSublayers,
  createConnector,
  freeEndpoint
} from '@pairdraw/scene-graph/connectors'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { shapeWithTextLabel } from '@pairdraw/scene-graph/generated'
import {
  fitEnclosingGroups,
  groupFitCount,
  resetGroupFitCount
} from '@pairdraw/scene-graph/group-bounds'
import Matrix from '@pairdraw/scene-graph/matrix'

import { BUILTIN_IO_FORMATS, IORegistry } from '#core/io'

const io = new IORegistry(BUILTIN_IO_FORMATS)

/** A draw.io file whose first page holds `cells` on draw.io's default layer. */
function file(cells: string, layers = '<mxCell id="1" parent="0"/>') {
  return `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/>${layers}${cells}</root></mxGraphModel></diagram></mxfile>`
}

const vertex = (id: string, style: string, [x, y, w, h]: number[], value = '', parent = '1') =>
  `<mxCell id="${id}" value="${value}" style="${style}" vertex="1" parent="${parent}"><mxGeometry x="${x}" y="${y}" width="${w}" height="${h}" as="geometry"/></mxCell>`

async function read(source: string, name = 'flow.drawio') {
  const { graph } = await io.readDocument({ name, data: new TextEncoder().encode(source) })
  return graph
}

function onPage(graph: SceneGraph): SceneNode[] {
  return graph.getChildren(graph.getPages()[0].id)
}

function byName(graph: SceneGraph, name: string): SceneNode {
  return expectDefined(
    [...graph.getAllNodes()].find((node) => node.name === name),
    name
  )
}

describe('opening draw.io files', () => {
  test('takes .drawio and .dio files and draw.io’s editable PNG and SVG exports', () => {
    const format = expectDefined(io.getFormat('drawio'))
    for (const name of ['flow.drawio', 'flow.dio', 'flow.drawio.png', 'flow.drawio.svg']) {
      expect({ name, matches: format.matchesFile?.(name) }).toEqual({ name, matches: true })
    }
    expect(format.matchesFile?.('photo.png')).toBe(false)
  })

  test('refuses a file with no diagram, and one with pages it cannot read', async () => {
    await expect(read('<svg xmlns="http://www.w3.org/2000/svg"/>', 'a.drawio.svg')).rejects.toThrow(
      'no draw.io diagram'
    )
    await expect(
      read(`<mxfile><diagram id="x" name="Broken">%%%</diagram></mxfile>`)
    ).rejects.toThrow('Broken')
  })
})

describe('draw.io shapes', () => {
  test('become FigJam shapes with text of the same kind, sized and painted as drawn', async () => {
    const graph = await read(
      file(
        vertex(
          'a',
          'rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;strokeWidth=2;',
          [40, 60, 120, 60],
          'Start'
        ) +
          vertex(
            'b',
            'rhombus;whiteSpace=wrap;html=1;fillColor=none;dashed=1;',
            [280, 40, 100, 100],
            '&lt;b&gt;Ok&lt;/b&gt;?'
          ) +
          vertex('c', 'shape=cylinder3;whiteSpace=wrap;html=1;', [280, 240, 80, 100], 'Store') +
          vertex('d', 'shape=mxgraph.aws4.lambda;', [600, 40, 60, 60], 'Lambda')
      )
    )
    expect(
      onPage(graph).map((node) => [
        node.type,
        node.shapeWithTextType,
        node.x,
        node.y,
        node.width,
        node.height
      ])
    ).toEqual([
      ['SHAPE_WITH_TEXT', 'ROUNDED_RECTANGLE', 40, 60, 120, 60],
      ['SHAPE_WITH_TEXT', 'DIAMOND', 280, 40, 100, 100],
      ['SHAPE_WITH_TEXT', 'ENG_DATABASE', 280, 240, 80, 100],
      // A stencil FigJam has no shape for draws as a rectangle named after it.
      ['SHAPE_WITH_TEXT', 'SQUARE', 600, 40, 60, 60]
    ])
    const [start, decision, , stencil] = onPage(graph)
    expect(start.fills[0]?.color).toMatchObject({ r: 0xda / 255, g: 0xe8 / 255, b: 0xfc / 255 })
    expect(start.strokes[0]).toMatchObject({ weight: 2, color: { r: 0x6c / 255 } })
    expect(decision.fills).toEqual([])
    expect(decision.dashPattern).toEqual([3, 3])
    expect(stencil.name).toBe('mxgraph.aws4.lambda')
    const label = expectDefined(shapeWithTextLabel(graph, decision))
    expect(label).toMatchObject({ text: 'Ok?', fontSize: 12, fontFamily: 'Inter' })
    expect(label.styleRuns).toEqual([{ start: 0, length: 2, style: { fontWeight: 700 } }])
  })

  test('a triangle points the way draw.io points it', async () => {
    const graph = await read(
      file(
        vertex('r', 'triangle;whiteSpace=wrap;', [500, 40, 60, 80]) +
          vertex('s', 'triangle;direction=south;', [600, 40, 80, 60])
      )
    )
    const [right, down] = onPage(graph)
    // Turned a quarter about the centre of the box it fills.
    expect([
      right.shapeWithTextType,
      right.rotation,
      right.x,
      right.y,
      right.width,
      right.height
    ]).toEqual(['TRIANGLE_UP', 90, 490, 50, 80, 60])
    expect([down.shapeWithTextType, down.rotation]).toEqual(['TRIANGLE_DOWN', 0])
  })

  test('text stays text, and a swimlane is a section around its cells', async () => {
    const graph = await read(
      file(
        vertex(
          't',
          'text;html=1;align=left;verticalAlign=top;fontSize=20;fontColor=#ff0000;',
          [40, 20, 200, 30],
          'Title'
        ) +
          vertex('lane', 'swimlane;whiteSpace=wrap;html=1;', [40, 100, 300, 200], 'Team') +
          vertex('in', 'whiteSpace=wrap;html=1;', [20, 40, 100, 50], 'Task', 'lane')
      )
    )
    const title = byName(graph, 'Title')
    expect(title).toMatchObject({
      type: 'TEXT',
      text: 'Title',
      fontSize: 20,
      textAlignHorizontal: 'LEFT',
      textAlignVertical: 'TOP'
    })
    expect(title.fills[0]?.color).toMatchObject({ r: 1, g: 0, b: 0 })
    const lane = byName(graph, 'Team')
    expect(lane).toMatchObject({ type: 'SECTION', x: 40, y: 100, width: 300, height: 200 })
    expect(graph.getChildren(lane.id).map((node) => [node.name, node.x, node.y])).toEqual([
      ['Task', 20, 40]
    ])
  })

  test('frames, sections, rectangles, and ellipses keep rotation and flips, and place their children on the page', async () => {
    const graph = await read(
      file(
        vertex(
          'rect',
          'pairdrawType=RECTANGLE;pairdrawName=Rect;rotation=30;flipH=1;',
          [20, 40, 100, 60]
        ) +
          vertex(
            'oval',
            'ellipse;pairdrawType=ELLIPSE;pairdrawName=Oval;rotation=-45;flipV=1;',
            [160, 40, 80, 40]
          ) +
          vertex(
            'frame',
            'container=1;html=1;pairdrawName=Card;rotation=90;',
            [100, 200, 200, 100]
          ) +
          vertex(
            'childRect',
            'pairdrawType=RECTANGLE;pairdrawName=Child;',
            [20, 30, 60, 40],
            '',
            'frame'
          ) +
          vertex('lane', 'swimlane;html=1;rotation=30;flipH=1;', [400, 200, 240, 160], 'Lane') +
          vertex(
            'laneShape',
            'whiteSpace=wrap;rotation=30;flipH=1;',
            [40, 50, 80, 40],
            'Inside',
            'lane'
          )
      )
    )

    // Single mirror negates draw.io's turn because Pairdraw flips after rotating.
    expect(byName(graph, 'Rect')).toMatchObject({
      type: 'RECTANGLE',
      flipX: true,
      flipY: false,
      rotation: -30
    })
    expect(byName(graph, 'Oval')).toMatchObject({
      type: 'ELLIPSE',
      flipX: false,
      flipY: true,
      rotation: 45
    })
    expect(byName(graph, 'Card')).toMatchObject({
      type: 'FRAME',
      flipX: false,
      flipY: false,
      rotation: 90
    })
    expect(byName(graph, 'Lane')).toMatchObject({
      type: 'SECTION',
      flipX: true,
      flipY: false,
      rotation: -30
    })

    // draw.io places child cells relative to their parent's unrotated box without rotating them with it:
    // Child at (20, 30) inside Card at (100, 200) sits unrotated at (120, 230)..(180, 270) on the page.
    const child = byName(graph, 'Child')
    const childCorners = Matrix.mapPoints(
      getWorldMatrix(child, graph),
      [0, 0, 60, 0, 60, 40, 0, 40]
    ).map((n) => Math.round(n * 10) / 10)
    expect(childCorners).toEqual([120, 230, 180, 230, 180, 270, 120, 270])

    // Inside at (40, 50) inside Lane at (400, 200) with draw.io's flipH=1;rotation=30 sits at the
    // exact world transform of draw.io's (440, 250, 80, 40) cell with flipH=1;rotation=30.
    const inside = byName(graph, 'Inside')
    expect(inside).toMatchObject({ flipX: false, flipY: false, rotation: 0 })
    const insideCorners = Matrix.mapPoints(
      getWorldMatrix(inside, graph),
      [0, 0, 80, 0, 80, 40, 0, 40]
    ).map((n) => Math.round(n * 10) / 10)
    const expectedWorld = Matrix.multiply(
      Matrix.translated(440, 250),
      Matrix.scaled(-1, 1, 40, 20),
      Matrix.rotated((-30 * Math.PI) / 180, 40, 20)
    )
    const expectedInside = Matrix.mapPoints(expectedWorld, [0, 0, 80, 0, 80, 40, 0, 40]).map(
      (n) => Math.round(n * 10) / 10
    )
    expect(insideCorners).toEqual(expectedInside)
  })

  test('rotated and flipped frames with children and edges round-trip in place on the page', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      name: 'RotatedCard',
      x: 100,
      y: 200,
      width: 200,
      height: 100,
      rotation: 90,
      flipX: true
    })
    const rect = graph.createNode('RECTANGLE', frame.id, {
      name: 'InnerRect',
      x: 20,
      y: 30,
      width: 60,
      height: 40
    })
    const connector = createConnector(graph, frame.id, {
      start: freeEndpoint(10, 20),
      end: freeEndpoint(150, 80)
    })

    const written = await io.writeDocument('drawio', graph)
    const xml =
      typeof written.data === 'string' ? written.data : new TextDecoder().decode(written.data)
    const back = await read(xml)

    const cornersOf = (g: SceneGraph, node: SceneNode) =>
      Matrix.mapPoints(getWorldMatrix(node, g), [
        0,
        0,
        node.width,
        0,
        node.width,
        node.height,
        0,
        node.height
      ]).map((n) => Math.round(n * 10) / 10)

    expect(cornersOf(back, byName(back, 'RotatedCard'))).toEqual(cornersOf(graph, frame))
    expect(cornersOf(back, byName(back, 'InnerRect'))).toEqual(cornersOf(graph, rect))

    const backFrame = byName(back, 'RotatedCard')
    const backConn = expectDefined([...back.getAllNodes()].find((n) => n.type === 'CONNECTOR'))
    const beforeEnds = expectDefined(connectorRouteEnds(graph, connector))
    const afterEnds = expectDefined(connectorRouteEnds(back, backConn))
    const beforePage = {
      start: Matrix.mapPoint(getWorldMatrix(frame, graph), beforeEnds.start),
      end: Matrix.mapPoint(getWorldMatrix(frame, graph), beforeEnds.end)
    }
    const afterPage = {
      start: Matrix.mapPoint(getWorldMatrix(backFrame, back), afterEnds.start),
      end: Matrix.mapPoint(getWorldMatrix(backFrame, back), afterEnds.end)
    }
    expect(afterPage.start.x).toBeCloseTo(beforePage.start.x, 1)
    expect(afterPage.start.y).toBeCloseTo(beforePage.start.y, 1)
    expect(afterPage.end.x).toBeCloseTo(beforePage.end.x, 1)
    expect(afterPage.end.y).toBeCloseTo(beforePage.end.y, 1)
  })

  test('groups keep rotation and flips, and place their children where draw.io draws them', async () => {
    const cases = [
      {
        id: 'g-rot',
        name: 'RotatedGroup',
        style: 'group;pairdrawName=RotatedGroup;rotation=25;',
        box: [100, 100, 200, 120] as const,
        expected: { rotation: 25, flipX: false, flipY: false },
        drawio: { rotation: 25, flipH: false, flipV: false }
      },
      {
        id: 'g-flip-h',
        name: 'FlippedHGroup',
        style: 'group;pairdrawName=FlippedHGroup;flipH=1;',
        box: [360, 100, 200, 120] as const,
        expected: { rotation: 0, flipX: true, flipY: false },
        drawio: { rotation: 0, flipH: true, flipV: false }
      },
      {
        id: 'g-flip-v',
        name: 'FlippedVGroup',
        style: 'group;pairdrawName=FlippedVGroup;flipV=1;',
        box: [620, 100, 200, 120] as const,
        expected: { rotation: 0, flipX: false, flipY: true },
        drawio: { rotation: 0, flipH: false, flipV: true }
      },
      {
        id: 'g-rot-flip',
        name: 'RotatedFlippedGroup',
        style: 'group;pairdrawName=RotatedFlippedGroup;rotation=25;flipH=1;',
        box: [100, 300, 200, 120] as const,
        expected: { rotation: -25, flipX: true, flipY: false },
        drawio: { rotation: 25, flipH: true, flipV: false }
      },
      {
        id: 'g-rot-flip-both',
        name: 'RotatedFlippedBothGroup',
        style: 'group;pairdrawName=RotatedFlippedBothGroup;rotation=25;flipH=1;flipV=1;',
        box: [360, 300, 200, 120] as const,
        expected: { rotation: 25, flipX: true, flipY: true },
        drawio: { rotation: 25, flipH: true, flipV: true }
      }
    ]

    const childA = [20, 30, 60, 40] as const
    const childB = [110, 50, 70, 40] as const
    const cells = cases
      .map(
        (c) =>
          vertex(c.id, c.style, [...c.box]) +
          vertex(
            `${c.id}-a`,
            `pairdrawType=RECTANGLE;pairdrawName=${c.name}-A;`,
            [...childA],
            '',
            c.id
          ) +
          vertex(
            `${c.id}-b`,
            `pairdrawType=RECTANGLE;pairdrawName=${c.name}-B;rotation=15;flipH=1;`,
            [...childB],
            '',
            c.id
          )
      )
      .join('')

    const graph = await read(file(cells))

    const drawioCorners = (
      [x, y, w, h]: readonly [number, number, number, number],
      { rotation = 0, flipH = false, flipV = false } = {}
    ) => {
      let matrix = Matrix.translated(x, y)
      if (rotation) {
        matrix = Matrix.multiply(matrix, Matrix.rotated((rotation * Math.PI) / 180, w / 2, h / 2))
      }
      if (flipH || flipV) {
        matrix = Matrix.multiply(
          matrix,
          Matrix.scaled(flipH ? -1 : 1, flipV ? -1 : 1, w / 2, h / 2)
        )
      }
      return Matrix.mapPoints(matrix, [0, 0, w, 0, w, h, 0, h])
    }

    const expectCornersClose = (node: SceneNode, expected: readonly number[]) => {
      const actual = Matrix.mapPoints(getWorldMatrix(node, graph), [
        0,
        0,
        node.width,
        0,
        node.width,
        node.height,
        0,
        node.height
      ])
      for (let i = 0; i < 8; i += 2) {
        const dist = Math.hypot(
          (actual[i] ?? 0) - (expected[i] ?? 0),
          (actual[i + 1] ?? 0) - (expected[i + 1] ?? 0)
        )
        expect(dist).toBeLessThanOrEqual(0.5)
      }
    }

    for (const c of cases) {
      const group = byName(graph, c.name)
      expect(group).toMatchObject({ type: 'GROUP', ...c.expected })
      expectCornersClose(group, drawioCorners(c.box, c.drawio))

      const [gx, gy] = c.box
      const a = byName(graph, `${c.name}-A`)
      const b = byName(graph, `${c.name}-B`)
      expect(a.parentId).toBe(group.id)
      expect(b.parentId).toBe(group.id)
      expectCornersClose(a, drawioCorners([gx + childA[0], gy + childA[1], childA[2], childA[3]]))
      expectCornersClose(
        b,
        drawioCorners([gx + childB[0], gy + childB[1], childB[2], childB[3]], {
          rotation: 15,
          flipH: true
        })
      )
    }
  })
})

describe('draw.io edges', () => {
  const shapes =
    vertex('a', 'whiteSpace=wrap;', [40, 60, 120, 60], 'A') +
    vertex('b', 'whiteSpace=wrap;', [400, 60, 120, 60], 'B') +
    vertex('c', 'whiteSpace=wrap;', [400, 260, 120, 60], 'C')

  test('become connectors joined to their shapes, with draw.io’s line, ends, and label', async () => {
    const graph = await read(
      file(
        shapes +
          `<mxCell id="e" value="goes" style="edgeStyle=orthogonalEdgeStyle;endArrow=open;startArrow=oval;strokeColor=#ff0000;strokeWidth=2;dashed=1;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>` +
          `<mxCell id="f" value="" style="endArrow=block;endFill=0;exitX=1;exitY=0.25;entryX=0;entryY=0.5;" edge="1" parent="1" source="a" target="c"><mxGeometry relative="1" as="geometry"/></mxCell>` +
          `<mxCell id="g" value="" style="curved=1;" edge="1" parent="1" source="b"><mxGeometry relative="1" as="geometry"><mxPoint x="700" y="300" as="targetPoint"/></mxGeometry></mxCell>`
      )
    )
    const [goes, exits, loose] = onPage(graph).filter((node) => node.type === 'CONNECTOR')
    expect(goes).toMatchObject({
      connectorLineType: 'ELBOWED',
      connectorStartCap: 'CIRCLE_FILLED',
      connectorEndCap: 'ARROW_LINES',
      connectorStart: { nodeId: byName(graph, 'A').id, magnet: 'AUTO' },
      connectorEnd: { nodeId: byName(graph, 'B').id, magnet: 'AUTO' }
    })
    const parts = expectDefined(connectorSublayers(graph, goes))
    expect(parts.label.text).toBe('goes')
    expect(parts.line.strokes[0]).toMatchObject({
      weight: 2,
      color: { r: 1, g: 0, b: 0 },
      dashPattern: [6, 6]
    })
    // exitX/exitY pin an end to a point of its shape; an unfilled triangle is an open arrow.
    expect(exits).toMatchObject({
      connectorLineType: 'STRAIGHT',
      connectorEndCap: 'ARROW_LINES',
      connectorStart: { magnet: 'NONE', position: { x: 120, y: 15 } },
      connectorEnd: { magnet: 'NONE', position: { x: 0, y: 30 } }
    })
    // draw.io's default arrowhead is a filled triangle, FigJam's triangle arrow.
    expect(loose).toMatchObject({
      connectorLineType: 'CURVED',
      connectorEndCap: 'ARROW_EQUILATERAL',
      connectorEnd: { nodeId: null, position: { x: 700, y: 300 } }
    })
  })

  test('bent through points leave and enter by the sides facing them and run through them', async () => {
    const graph = await read(
      file(
        shapes +
          `<mxCell id="e" style="edgeStyle=orthogonalEdgeStyle;" edge="1" parent="1" source="b" target="c"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="600" y="90"/><mxPoint x="600" y="290"/></mxArray></mxGeometry></mxCell>`
      )
    )
    const connector = expectDefined(onPage(graph).find((node) => node.type === 'CONNECTOR'))
    expect([connector.connectorStart?.magnet, connector.connectorEnd?.magnet]).toEqual([
      'RIGHT',
      'RIGHT'
    ])
    const { line } = expectDefined(connectorSublayers(graph, connector))
    const points = (line.vectorNetwork?.vertices ?? []).map((v) => [
      connector.x + line.x + v.x,
      connector.y + line.y + v.y
    ])
    expect(points.some(([x]) => x === 600)).toBe(true)
    expect(points.at(0)?.[0]).toBeGreaterThan(520)
  })

  test('curved through a point off a corner leave and enter where draw.io ends them', async () => {
    // Beyond both shapes' right sides but further below B and above C than across.
    const graph = await read(
      file(
        shapes +
          `<mxCell id="e" style="curved=1;" edge="1" parent="1" source="b" target="c"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="600" y="190"/></mxArray></mxGeometry></mxCell>`
      )
    )
    const connector = expectDefined(onPage(graph).find((node) => node.type === 'CONNECTOR'))
    expect([connector.connectorStart?.magnet, connector.connectorEnd?.magnet]).toEqual([
      'BOTTOM',
      'TOP'
    ])
  })

  test('bent toward a shape inside a group join it by the side facing the point', async () => {
    // The group holds C at 400, 260 on the page; the curve to it runs on the page.
    const graph = await read(
      file(
        vertex('a', 'whiteSpace=wrap;', [40, 60, 120, 60], 'A') +
          vertex('g', 'group;', [300, 200, 300, 200], '') +
          vertex('c', 'whiteSpace=wrap;', [100, 60, 120, 60], 'C', 'g') +
          `<mxCell id="e" style="curved=1;" edge="1" parent="1" source="a" target="c"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="460" y="160"/></mxArray></mxGeometry></mxCell>`
      )
    )
    const connector = expectDefined(
      [...graph.getAllNodes()].find((node) => node.type === 'CONNECTOR')
    )
    expect(connector.connectorEnd?.magnet).toBe('TOP')
  })

  test('take the labels draw.io keeps along them, where it keeps them', async () => {
    const graph = await read(
      file(
        shapes +
          `<mxCell id="e" value="" style="" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>` +
          `<mxCell id="l1" value="first" style="edgeLabel;html=1;" vertex="1" connectable="0" parent="e"><mxGeometry x="-0.5" relative="1" as="geometry"/></mxCell>` +
          `<mxCell id="l2" value="second" style="edgeLabel;html=1;" vertex="1" connectable="0" parent="e"><mxGeometry x="0.5" relative="1" as="geometry"/></mxCell>`
      )
    )
    const connector = expectDefined(onPage(graph).find((node) => node.type === 'CONNECTOR'))
    expect(connector.connectorLabelPosition).toEqual({
      section: 'MIDDLE_TO_START',
      offset: 0.5,
      offAxis: 'NONE'
    })
    expect(connectorSublayers(graph, connector)?.label.text).toBe('first')
    // A second label draws as text by the edge.
    expect(byName(graph, 'second').type).toBe('TEXT')
  })

  test('keep a hidden extra label hidden', async () => {
    const graph = await read(
      file(
        shapes +
          `<mxCell id="e" value="shown" style="" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>` +
          `<mxCell id="l" value="hidden" style="edgeLabel;" vertex="1" parent="e" visible="0"><mxGeometry x="0.5" relative="1" as="geometry"/></mxCell>`
      )
    )
    expect(byName(graph, 'hidden').visible).toBe(false)
  })
})

test('style values named like built-in object members fall back as unknown values do', async () => {
  const graph = await read(
    file(
      vertex(
        'a',
        'triangle;direction=constructor;align=constructor;verticalAlign=toString;',
        [0, 0, 80, 60],
        'A'
      ) +
        vertex('b', '', [200, 0, 80, 60], 'B') +
        `<mxCell id="e" style="endArrow=constructor;startArrow=valueOf;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>`
    )
  )
  const shape = byName(graph, 'A')
  // An unknown direction points east, as draw.io's default does: FigJam's triangle turned a quarter.
  expect(shape.rotation).toBe(90)
  const connector = expectDefined(onPage(graph).find((node) => node.type === 'CONNECTOR'))
  expect([connector.connectorStartCap, connector.connectorEndCap]).toEqual([
    'ARROW_LINES',
    'ARROW_LINES'
  ])
  const label = expectDefined(
    [...graph.getAllNodes()].find((node) => node.type === 'TEXT' && node.text === 'A')
  )
  expect([label.textAlignHorizontal, label.textAlignVertical]).toEqual(['CENTER', 'CENTER'])
})

describe('draw.io pages and layers', () => {
  test('each page is a page, each of several layers a group, in draw.io’s order', async () => {
    const graph = await read(
      `<mxfile><diagram id="p1" name="One"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="2" value="Notes" parent="0" visible="0"/>${vertex('a', '', [0, 0, 50, 50], 'Below')}${vertex('b', '', [100, 0, 50, 50], 'Hidden note', '2')}${vertex('c', '', [200, 0, 50, 50], 'Above')}</root></mxGraphModel></diagram><diagram id="p2" name="Two"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel></diagram></mxfile>`
    )
    expect(graph.getPages().map((page) => page.name)).toEqual(['One', 'Two'])
    const [base, notes] = onPage(graph)
    expect([base.type, base.name, notes.type, notes.name, notes.visible]).toEqual([
      'GROUP',
      'Layer 1',
      'GROUP',
      'Notes',
      false
    ])
    expect(graph.getChildren(base.id).map((node) => node.name)).toEqual(['Below', 'Above'])
    expect(graph.getChildren(notes.id).map((node) => node.name)).toEqual(['Hidden note'])
  })

  test('a single hidden or locked layer is a group that stays so', async () => {
    const graph = await read(
      file(
        vertex('a', '', [0, 0, 50, 50], 'Shape'),
        '<mxCell id="1" value="Only" style="locked=1;" parent="0" visible="0"/>'
      )
    )
    const [layer] = onPage(graph)
    expect([layer.type, layer.name, layer.visible, layer.locked]).toEqual([
      'GROUP',
      'Only',
      false,
      true
    ])
  })

  test('a cell listed before its parent still lands inside it', async () => {
    const graph = await read(
      file(
        vertex('child', '', [10, 10, 40, 40], 'Child', 'g') +
          vertex('g', 'group;', [100, 100, 60, 60], '', '1')
      )
    )
    const child = byName(graph, 'Child')
    const group = expectDefined(graph.getNode(expectDefined(child.parentId)))
    expect(group.type).toBe('GROUP')
    expect([group.x + child.x, group.y + child.y]).toEqual([110, 110])
  })

  test('a free edge end stays where draw.io put it when its layer fits around its shapes', async () => {
    const graph = await read(
      file(
        vertex('a', '', [300, 300, 50, 50], 'A', '2') +
          `<mxCell id="e" style="" edge="1" parent="2" source="a"><mxGeometry relative="1" as="geometry"><mxPoint x="700" y="700" as="targetPoint"/></mxGeometry></mxCell>`,
        '<mxCell id="1" parent="0"/><mxCell id="2" parent="0"/>'
      )
    )
    const connector = expectDefined(
      [...graph.getAllNodes()].find((node) => node.type === 'CONNECTOR')
    )
    const layer = expectDefined(graph.getNode(expectDefined(connector.parentId)))
    const end = expectDefined(connector.connectorEnd).position
    expect([layer.x + end.x, layer.y + end.y]).toEqual([700, 700])
  })

  test('fits a deep group chain once per ancestor, not once per group and ancestor', async () => {
    const cellsFor = (depth: number) =>
      Array.from({ length: depth }, (_, i) =>
        vertex(`g${i}`, 'group;', [0, 0, 100, 100], `G${i}`, i === 0 ? '1' : `g${i - 1}`)
      ).join('') + vertex('leaf', '', [1, 1, 20, 20], 'Leaf', `g${depth - 1}`)

    // A fit walks the chain above its group, so one call per group refitted every ancestor again
    // for each group above it. Counting the fits, on chains small enough to read, says which one
    // the import does: as many as the chain is long, or as many as its square.
    const refitsFor = async (depth: number) => {
      resetGroupFitCount()
      const graph = await read(file(cellsFor(depth)))
      expect([...graph.getAllNodes()].filter((node) => node.type === 'GROUP')).toHaveLength(depth)
      return groupFitCount()
    }

    expect(await refitsFor(50)).toBe(50)
    expect(await refitsFor(100)).toBe(100)
    // The depths the cubic import showed seconds at: one fit per group, not per ancestor pair.
    expect(await refitsFor(300)).toBe(300)
    expect(await refitsFor(600)).toBe(600)
    expect(await refitsFor(900)).toBe(900)
  })

  test('one pass fits a nested chain with siblings to the same bounds as the per-group loop', async () => {
    // A chain three deep with a sibling leaf beside the inner group at two levels, so a fit moves
    // boxes holding more than one child. Fitting the whole id set once must land every group on the
    // same bounds as the old innermost-first loop over single ids.
    const cells =
      vertex('outer', 'group;', [0, 0, 10, 10], 'Outer') +
      vertex('mid', 'group;', [0, 0, 10, 10], 'Mid', 'outer') +
      vertex('inner', 'group;', [0, 0, 10, 10], 'Inner', 'mid') +
      vertex('leafA', '', [2, 3, 20, 20], 'A', 'inner') +
      vertex('leafB', '', [40, 5, 10, 10], 'B', 'mid') +
      vertex('leafC', '', [70, 60, 15, 15], 'C', 'outer')
    const names = ['Outer', 'Mid', 'Inner', 'A', 'B', 'C']
    const boundsOf = (graph: SceneGraph) =>
      names.map((name) => {
        const node = byName(graph, name)
        return [name, node.x, node.y, node.width, node.height]
      })

    resetGroupFitCount()
    const once = await read(file(cells))
    const onceFits = groupFitCount()

    // The old loop on a fresh raw graph: build the same chain without the importer's fit, then fit
    // each group on its own, innermost first.
    const raw = new SceneGraph()
    const page = raw.getPages()[0].id
    const outer = raw.createNode('GROUP', page, {
      x: 0,
      y: 0,
      width: 10,
      height: 10,
      name: 'Outer'
    })
    const mid = raw.createNode('GROUP', outer.id, {
      x: 0,
      y: 0,
      width: 10,
      height: 10,
      name: 'Mid'
    })
    const inner = raw.createNode('GROUP', mid.id, {
      x: 0,
      y: 0,
      width: 10,
      height: 10,
      name: 'Inner'
    })
    raw.createNode('RECTANGLE', inner.id, { x: 2, y: 3, width: 20, height: 20, name: 'A' })
    raw.createNode('RECTANGLE', mid.id, { x: 40, y: 5, width: 10, height: 10, name: 'B' })
    raw.createNode('RECTANGLE', outer.id, { x: 70, y: 60, width: 15, height: 15, name: 'C' })
    for (const id of [outer.id, mid.id, inner.id].toReversed()) fitEnclosingGroups(raw, [id])

    expect(boundsOf(once)).toEqual(boundsOf(raw))
    expect(onceFits).toBe(3)
  })
})
