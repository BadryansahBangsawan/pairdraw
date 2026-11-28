import { beforeAll, describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { initCodec } from '@pairdraw/kiwi/fig/codec'

import { exportFigFile, parseFigFile } from '#core/io/formats/fig'

function document() {
  const editor = createEditor()
  const graph = editor.graph
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, {
    name: 'Grid',
    x: 0,
    y: 0,
    width: 200,
    height: 200,
    layoutMode: 'GRID'
  })
  // A position binding needs a layer layout does not place: an auto-layout child's x follows its flow.
  const cell = graph.createNode('RECTANGLE', page, {
    name: 'Cell',
    x: 0,
    y: 0,
    width: 50,
    height: 50
  })
  const collection = graph.createCollection('Sizes')
  const offset = graph.createVariable('Position/X', 'FLOAT', collection.id, 24)
  const gap = graph.createVariable('Grid/Column gap', 'FLOAT', collection.id, 8)
  return { editor, graph, frame, cell, offset, gap }
}

describe('panel fields bind variables', () => {
  beforeAll(async () => {
    await initCodec()
  })

  test('a bound x and grid column gap resolve and survive a .fig save', async () => {
    const { editor, graph, frame, cell, offset, gap } = document()
    editor.bindVariable(cell.id, 'x', offset.id)
    editor.bindVariable(frame.id, 'gridColumnGap', gap.id)

    expect(graph.getNode(cell.id)?.x).toBe(24)
    expect(graph.getNode(frame.id)?.gridColumnGap).toBe(8)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    const cellAgain = reopened
      .getPages()
      .flatMap((page) => reopened.getChildren(page.id))
      .find((node) => node.name === 'Cell')
    const frameAgain = reopened
      .getPages()
      .flatMap((page) => reopened.getChildren(page.id))
      .find((node) => node.name === 'Grid')

    expect(cellAgain?.boundVariables.x).toBeDefined()
    expect(cellAgain?.x).toBe(24)
    expect(frameAgain?.boundVariables.gridColumnGap).toBeDefined()
    expect(frameAgain?.gridColumnGap).toBe(8)
  })

  test('binding and unbinding one panel field is one undo step each', () => {
    const { editor, graph, cell, offset } = document()
    editor.bindVariable(cell.id, 'x', offset.id)
    expect(graph.getNode(cell.id)?.boundVariables.x).toBe(offset.id)

    expect(editor.undo.undo()).toBe('Bind variable')
    expect(graph.getNode(cell.id)?.boundVariables.x).toBeUndefined()

    editor.undo.redo()
    expect(graph.getNode(cell.id)?.boundVariables.x).toBe(offset.id)
  })
})

describe('paragraph bindings', () => {
  test('a bound paragraph spacing and indent survive a .fig save', async () => {
    const editor = createEditor()
    const graph = editor.graph
    const page = graph.getPages()[0].id
    const label = graph.createNode('TEXT', page, {
      name: 'Body',
      text: 'One\n\nTwo',
      x: 0,
      y: 0,
      paragraphSpacing: 12,
      paragraphIndent: 24
    })
    const collection = graph.createCollection('Text')
    const spacing = graph.createVariable('Paragraph/Spacing', 'FLOAT', collection.id, 12)
    const indent = graph.createVariable('Paragraph/Indent', 'FLOAT', collection.id, 24)
    editor.bindVariable(label.id, 'paragraphSpacing', spacing.id)
    editor.bindVariable(label.id, 'paragraphIndent', indent.id)

    // A value outside the binding proves the resolver applied the variable's number.
    graph.updateNode(label.id, { paragraphSpacing: 99, paragraphIndent: 99 })
    editor.bindVariable(label.id, 'paragraphSpacing', spacing.id)
    editor.bindVariable(label.id, 'paragraphIndent', indent.id)
    expect(graph.getNode(label.id)?.paragraphSpacing).toBe(12)
    expect(graph.getNode(label.id)?.paragraphIndent).toBe(24)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    const body = reopened
      .getPages()
      .flatMap((page) => reopened.getChildren(page.id))
      .find((node) => node.name === 'Body')
    expect(body?.boundVariables.paragraphSpacing).toBeDefined()
    expect(body?.boundVariables.paragraphIndent).toBeDefined()
    expect(body?.paragraphSpacing).toBe(12)
    expect(body?.paragraphIndent).toBe(24)
  })
})
