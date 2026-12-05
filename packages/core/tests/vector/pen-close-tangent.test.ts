import { afterEach, describe, expect, test } from 'bun:test'

import { createEditor, type Editor } from '@pairdraw/core'

import { getNodeOrThrow } from '#core-tests/helpers/assert'

let editor: Editor

afterEach(() => editor.dispose())

function commitClosedVector(): ReturnType<typeof getNodeOrThrow> {
  const page = editor.graph.getNode(editor.state.currentPageId)
  const [id] = page?.childIds ?? []
  if (!id) throw new Error('Expected a vector layer after penCommit')
  return getNodeOrThrow(editor.graph, id)
}

describe('penCommit closing handles after dragging the last vertex', () => {
  test('clicking the first vertex to close preserves the last vertex outgoing handle and does not fabricate a handle on the first vertex', () => {
    editor = createEditor()
    editor.penAddVertex(0, 0)
    editor.penAddVertex(100, 0)
    editor.penAddVertex(100, 100)
    // User pulls an outgoing bezier handle on vertex 2 before closing.
    editor.penSetDragTangent(40, 0)
    // User clicks vertex 0 (without dragging) to close the path.
    editor.penSetPendingClose(true)
    editor.penCommit(true)

    const node = commitClosedVector()
    const closing = node.vectorNetwork?.segments.at(-1)
    expect(closing).toMatchObject({
      start: 2,
      end: 0,
      tangentStart: { x: 40, y: 0 },
      tangentEnd: { x: 0, y: 0 }
    })
  })

  test('dragging the first vertex to close keeps the last vertex outgoing handle on tangentStart', () => {
    editor = createEditor()
    editor.penAddVertex(0, 0)
    editor.penAddVertex(100, 0)
    editor.penAddVertex(100, 100)
    editor.penSetDragTangent(40, 0)
    editor.penSetPendingClose(true)
    editor.penSetDragTangent(15, -30, {
      keepOpposite: true,
      oppositeTangent: { x: 0, y: 0 }
    })
    editor.penCommit(true)

    const node = commitClosedVector()
    const closing = node.vectorNetwork?.segments.at(-1)
    expect(closing).toMatchObject({
      start: 2,
      end: 0,
      tangentStart: { x: 40, y: 0 },
      tangentEnd: { x: -15, y: 30 }
    })
  })
})
