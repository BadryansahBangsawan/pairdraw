import { expect, test } from 'bun:test'

import { parseDrawIOFile } from '@pairdraw/drawio'
import { SceneGraph } from '@pairdraw/scene-graph'
import { layoutConnector } from '@pairdraw/scene-graph/connectors'

import { BUILTIN_IO_FORMATS, IORegistry } from '#core/io'

const io = new IORegistry(BUILTIN_IO_FORMATS)

/** A connector routed by hand: it leaves and enters its layers off centre, bends, and is styled. */
const ROUTED_FLOW = `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="A" style="rounded=1;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="120" height="60" as="geometry"/></mxCell><mxCell id="b" value="B" style="rounded=1;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="400" y="240" width="120" height="60" as="geometry"/></mxCell><mxCell id="e" style="edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;exitX=0.25;exitY=0.75;entryX=0.1;entryY=0.9;exitPerimeter=0;entryPerimeter=0;endArrow=block;strokeColor=#123456;strokeWidth=2;jettySize=auto;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="220" y="150"/><mxPoint x="320" y="150"/><mxPoint x="320" y="290"/></mxArray></mxGeometry></mxCell></root></mxGraphModel></diagram></mxfile>`

const ROUTE = [
  { x: 220, y: 150 },
  { x: 320, y: 150 },
  { x: 320, y: 290 }
]

async function read(source: string) {
  return io.readDocument({ name: 'flow.drawio', data: new TextEncoder().encode(source) })
}

/** The edge cell of the written file. */
async function writtenEdge(graph: SceneGraph) {
  const written = await io.writeDocument('drawio', graph)
  const text =
    typeof written.data === 'string' ? written.data : new TextDecoder().decode(written.data)
  const file = parseDrawIOFile(text)
  return file?.pages[0]?.cells.find((cell) => cell.kind === 'edge')
}

/** A card of the kinds a Figma document uses most, written to draw.io and read back. */
function card() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Card',
    x: 0,
    y: 0,
    width: 320,
    height: 200
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Accent',
    x: 24,
    y: 24,
    width: 80,
    height: 40
  })
  graph.createNode('TEXT', frame.id, {
    name: 'Label',
    x: 24,
    y: 90,
    width: 83,
    height: 15,
    text: 'Hello Pairdraw'
  })
  return graph
}

async function roundTrip(graph: SceneGraph): Promise<SceneGraph> {
  const written = await io.writeDocument('drawio', graph)
  const text =
    typeof written.data === 'string' ? written.data : new TextDecoder().decode(written.data)
  const { graph: back } = await io.readDocument({
    name: 'roundtrip.drawio',
    data: new TextEncoder().encode(text)
  })
  return back
}

test('keeps a frame, a rectangle and a text layer through draw.io', async () => {
  const back = await roundTrip(card())
  const [frame] = back.getChildren(back.getPages()[0].id)

  expect(frame?.type).toBe('FRAME')
  expect(frame?.name).toBe('Card')
  const children = back.getChildren(frame.id)
  expect(children.map((node) => [node.type, node.name])).toEqual([
    ['RECTANGLE', 'Accent'],
    ['TEXT', 'Label']
  ])
})

test('writes an unedited connector back with the route and style it was read with', async () => {
  const { graph } = await read(ROUTED_FLOW)

  const edge = await writtenEdge(graph)

  expect(edge?.geometry.points).toEqual(ROUTE)
  expect(edge?.style.values).toEqual({
    edgeStyle: 'orthogonalEdgeStyle',
    rounded: '0',
    html: '1',
    exitX: '0.25',
    exitY: '0.75',
    entryX: '0.1',
    entryY: '0.9',
    exitPerimeter: '0',
    entryPerimeter: '0',
    endArrow: 'block',
    strokeColor: '#123456',
    strokeWidth: '2',
    jettySize: 'auto'
  })
})

test('writes a moved connector with the route its new ends make', async () => {
  const { graph } = await read(ROUTED_FLOW)
  const [, b] = graph
    .getChildren(graph.getPages()[0].id)
    .filter((node) => node.type === 'SHAPE_WITH_TEXT')
  graph.updateNode(b.id, { x: 520, y: 340 })

  const edge = await writtenEdge(graph)

  expect(edge?.geometry.points).not.toEqual(ROUTE)
})

test('writes a connector whose route was dragged with the route it now takes', async () => {
  const { graph } = await read(ROUTED_FLOW)
  const connector = [...graph.getAllNodes()].find((node) => node.type === 'CONNECTOR')
  if (!connector) throw new Error('expected a connector')
  graph.updateNode(connector.id, {
    connectorControlPoints: [{ position: { x: 200, y: 150 }, direction: 'HORIZONTAL' }]
  })

  const edge = await writtenEdge(graph)

  expect(edge?.geometry.points).not.toEqual(ROUTE)
})

test('writes a connector inside an edited frame with its live geometry rather than the stale draw.io route', async () => {
  const withParentFrame = `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="A" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="80" height="40" as="geometry"/></mxCell><mxCell id="b" value="B" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="440" y="240" width="80" height="40" as="geometry"/></mxCell><mxCell id="f" value="" style="container=1;html=1;" vertex="1" parent="1"><mxGeometry x="100" y="100" width="200" height="200" as="geometry"/></mxCell><mxCell id="free" style="edgeStyle=orthogonalEdgeStyle;endArrow=classic;html=1;" edge="1" parent="f"><mxGeometry relative="1" as="geometry"><mxPoint x="20" y="40" as="sourcePoint"/><mxPoint x="180" y="40" as="targetPoint"/><mxArray as="points"><mxPoint x="100" y="120"/></mxArray></mxGeometry></mxCell><mxCell id="bridged" style="edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;" edge="1" parent="f" source="a" target="b"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="160" y="60"/></mxArray></mxGeometry></mxCell></root></mxGraphModel></diagram></mxfile>`

  const { graph } = await read(withParentFrame)
  const frame = graph.getChildren(graph.getPages()[0].id).find((node) => node.type === 'FRAME')
  if (!frame) throw new Error('expected a frame')
  const [free, bridged] = [...graph.getAllNodes()].filter((node) => node.type === 'CONNECTOR')
  if (!free || !bridged) throw new Error('expected two connectors')

  // Unedited connectors inside a frame keep their original draw.io waypoints.
  const initialWritten = await io.writeDocument('drawio', graph)
  const initialText =
    typeof initialWritten.data === 'string'
      ? initialWritten.data
      : new TextDecoder().decode(initialWritten.data)
  const initialCells = parseDrawIOFile(initialText)?.pages[0]?.cells ?? []
  expect(
    initialCells.find((cell) => cell.kind === 'edge' && !cell.source && !cell.target)?.geometry
      .points
  ).toEqual([{ x: 100, y: 120 }])
  expect(
    initialCells.find((cell) => cell.kind === 'edge' && cell.source && cell.target)?.geometry.points
  ).toEqual([{ x: 160, y: 60 }])

  // Rotating and moving the parent frame changes the coordinate frame of connectors inside it.
  graph.updateNode(frame.id, { rotation: 90, x: 400, y: 250 })
  layoutConnector(graph, bridged)

  const written = await io.writeDocument('drawio', graph)
  const text =
    typeof written.data === 'string' ? written.data : new TextDecoder().decode(written.data)
  const cells = parseDrawIOFile(text)?.pages[0]?.cells ?? []
  const freeCell = cells.find((cell) => cell.kind === 'edge' && !cell.source && !cell.target)
  const bridgedCell = cells.find((cell) => cell.kind === 'edge' && cell.source && cell.target)

  expect(freeCell?.geometry.sourcePoint).toEqual({ x: 160, y: 20 })
  expect(freeCell?.geometry.targetPoint).toEqual({ x: 160, y: 180 })
  expect(freeCell?.geometry.points).not.toEqual([{ x: 100, y: 120 }])
  expect(bridgedCell?.geometry.points).not.toEqual([{ x: 160, y: 60 }])
})
