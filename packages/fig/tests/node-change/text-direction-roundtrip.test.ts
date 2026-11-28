import { describe, expect, test } from 'bun:test'

import { sceneNodeToKiwi } from '#fig/node-change/index'

import { materializeDocument } from '@pairdraw/fig'
import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'

const guid = (localID: number) => ({ sessionID: 0, localID })

/**
 * Writes a text node as `.fig` node changes and reads the document back, as opening the file does,
 * so the test sees what survives the file rather than what the graph held in memory.
 */
function reopenedDirection(props: Partial<SceneNode>): SceneNode['textDirection'] {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const node = graph.createNode('TEXT', page.id, {
    text: 'Hello',
    width: 120,
    height: 32,
    fontSize: 16,
    ...props
  })
  const changes: NodeChange[] = [
    { guid: guid(0), type: 'DOCUMENT', name: 'Document' },
    { guid: guid(1), type: 'CANVAS', parentIndex: { guid: guid(0), position: '!' }, name: 'Page' },
    ...(sceneNodeToKiwi(node, guid(1), 0, { value: 2 }, graph, []) as NodeChange[])
  ]
  const reopened = materializeDocument(changes).graph
  const pageId = reopened.getPages()[0].id
  const text = reopened.getChildren(pageId).find((child) => child.type === 'TEXT')
  if (!text) throw new Error('the round trip lost the text node')
  return text.textDirection
}

describe('a text direction survives a .fig round trip', () => {
  test('keeps RTL on text whose characters read left to right', () => {
    // The case automatic detection gets wrong: it sees Latin and would choose LTR.
    expect(reopenedDirection({ text: 'Hello', textDirection: 'RTL' })).toBe('RTL')
  })

  test('keeps AUTO on Arabic text instead of freezing a detected direction', () => {
    // AUTO must stay automatic: the paragraph detects RTL when it draws, and a later edit may
    // change the script.
    expect(reopenedDirection({ text: 'مرحبا', textDirection: 'AUTO' })).toBe('AUTO')
  })

  test('keeps an explicit LTR on Arabic text', () => {
    expect(reopenedDirection({ text: 'مرحبا', textDirection: 'LTR' })).toBe('LTR')
  })
})
