import { describe, expect, test } from 'bun:test'

import { nodeChangeToProps } from '#fig/node-change/convert'
import { sceneNodeToKiwi } from '#fig/node-change/index'

import { SceneGraph } from '@pairdraw/scene-graph'

const key = 'a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4'

function styleRecord() {
  return nodeChangeToProps(
    {
      guid: { sessionID: 1, localID: 2 },
      phase: 'CREATED',
      type: 'RECTANGLE',
      name: 'Brand',
      styleType: 'FILL',
      styleDescription: 'Brand blue',
      isPublishable: false,
      version: '1:2',
      key
    } as never,
    []
  )
}

describe('style metadata Figma writes on a style record', () => {
  test('the reader keeps a style description and its publish flag', () => {
    const props = styleRecord()
    const raw = props.source?.fig.rawNodeFields ?? {}
    expect(raw.key).toBe(key)
    expect(raw.version).toBe('1:2')
    expect(raw.styleDescription).toBe('Brand blue')
    expect(props.isPublishable).toBe(false)
  })

  test('the writer gives a style its publish flag and keeps its key', () => {
    const graph = new SceneGraph()
    const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, { name: 'Brand' })
    graph.updateNode(node.id, {
      sharedStyleType: 'FILL',
      internalOnly: true,
      isPublishable: false
    })
    node.source.id = '1:2'
    node.source.fig.rawNodeFields = { key, version: '1:2' }
    expect(node.sharedStyleType).toBe('FILL')

    const [change] = sceneNodeToKiwi(node, { sessionID: 1, localID: 1 }, 0, { value: 2 }, graph, [])

    expect(change?.styleType).toBe('FILL')
    expect(change?.isPublishable).toBe(false)
    expect(change?.key).toBe(key)
  })
})
