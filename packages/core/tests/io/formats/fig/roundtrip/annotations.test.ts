import { expect, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

test('annotations, measurements, and categories keep their values through a fresh reader', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  graph.annotationCategories.set('58274:0', {
    id: '58274:0',
    label: 'Accessibility',
    color: 'teal',
    isPreset: true,
    customColor: null
  })
  graph.annotationCategories.set('58274:9', {
    id: '58274:9',
    label: 'Handoff',
    color: 'violet',
    isPreset: false,
    customColor: { r: 0.5, g: 0.25, b: 1, a: 1 }
  })
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Card',
    width: 200,
    height: 100,
    annotations: [
      {
        label: 'Pressing activates the card',
        labelMarkdown: '**Pressing** activates the *card*',
        properties: ['width', 'fills'],
        categoryId: '58274:9'
      },
      {
        label: 'Hit target is 44px',
        labelMarkdown: 'Hit target is 44px',
        properties: [],
        categoryId: '58274:0'
      }
    ]
  })
  const left = graph.createNode('RECTANGLE', page.id, { name: 'Left', x: 0, y: 0, width: 40, height: 40 })
  const right = graph.createNode('RECTANGLE', page.id, { name: 'Right', x: 100, y: 0, width: 40, height: 40 })
  graph.updateNode(frame.id, {
    measurements: [
      {
        id: '58274:20',
        fromNodeId: left.id,
        toNodeId: right.id,
        fromNodeSide: 'RIGHT',
        toSameSide: true,
        innerOffsetRelative: 0,
        outerOffsetFixed: 12,
        freeText: 'gap'
      }
    ]
  })

  const bytes = await exportFigFile(graph)
  const reopened = await parseFigFile(new Uint8Array(bytes))
  const card = [...reopened.nodes.values()].find((node) => node.name === 'Card')
  expect(card?.annotations).toEqual([
    {
      label: 'Pressing activates the card',
      labelMarkdown: '**Pressing** activates the *card*',
      properties: ['width', 'fills'],
      categoryId: '58274:9'
    },
    {
      label: 'Hit target is 44px',
      labelMarkdown: 'Hit target is 44px',
      properties: [],
      categoryId: '58274:0'
    }
  ])
  const reopenedLeft = [...reopened.nodes.values()].find((node) => node.name === 'Left')
  const reopenedRight = [...reopened.nodes.values()].find((node) => node.name === 'Right')
  expect(card?.measurements).toEqual([
    {
      id: expect.any(String),
      fromNodeId: reopenedLeft?.id as string,
      toNodeId: reopenedRight?.id as string,
      fromNodeSide: 'RIGHT',
      toSameSide: true,
      innerOffsetRelative: 0,
      outerOffsetFixed: 12,
      freeText: 'gap'
    }
  ])
  expect([...reopened.annotationCategories.values()]).toEqual([
    { id: '58274:0', label: 'Accessibility', color: 'teal', isPreset: true, customColor: null },
    {
      id: '58274:9',
      label: 'Handoff',
      color: 'violet',
      isPreset: false,
      customColor: { r: 0.5, g: 0.25, b: 1, a: 1 }
    }
  ])
})
