import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { createShape, createSlice } from '#core/tools/create/basic'
import { createVector } from '#core/tools/create/vector'
import { reparentNode } from '#core/tools/structure/hierarchy'

/** The node a create tool made, by the id its result reports. */
function createdId(result: unknown): string {
  if (
    result !== null &&
    typeof result === 'object' &&
    'id' in result &&
    typeof result.id === 'string'
  )
    return result.id
  throw new Error('create_slice did not report a node')
}

test('create_slice and figma.createSlice make real slice layers', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const viaProxy = figma.createSlice()
  viaProxy.name = 'Proxy slice'

  const created = createdId(
    await createSlice.execute(figma, {
      x: 10,
      y: 10,
      width: 40,
      height: 30,
      name: 'Tool slice'
    })
  )

  expect(figma.graph.getNode(viaProxy.id)?.type).toBe('SLICE')
  expect(figma.graph.getNode(created)?.type).toBe('SLICE')
  expect(figma.graph.getNode(created)).toMatchObject({ x: 10, y: 10, width: 40, height: 30 })
})

test('create_slice refuses the locked part of an instance', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const component = figma.createComponent()
  const header = figma.createFrame()
  header.name = 'Header'
  component.appendChild(header)
  const instance = component.createInstance()
  const locked = instance.children[0]
  if (!locked) throw new Error('missing copy')
  expect(() =>
    createSlice.execute(figma, { x: 0, y: 0, width: 10, height: 10, parent_id: locked.id })
  ).toThrow(/inside of an instance/)
})

test('the proxy and the reparent tool refuse a slice as a parent', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const slice = figma.createSlice()
  const rect = figma.createRectangle()
  expect(() => slice.appendChild(rect)).toThrow(/Cannot add a layer to a slice/)
  expect(() => slice.insertChild(0, rect)).toThrow(/Cannot add a layer to a slice/)
  expect(() => reparentNode.execute(figma, { id: rect.id, parent_id: slice.id })).toThrow(
    /Cannot add a layer to a slice/
  )
})

test('creation tools refuse a slice parent before leaving an orphan node behind', () => {
  const figma = new FigmaAPI(new SceneGraph())
  const slice = figma.createSlice()
  const countBefore = figma.currentPage.children.length

  expect(() =>
    createShape.execute(figma, {
      type: 'RECTANGLE',
      x: 0,
      y: 0,
      width: 20,
      height: 20,
      parent_id: slice.id
    })
  ).toThrow(/Cannot add a layer to a slice/)
  expect(() =>
    createSlice.execute(figma, {
      x: 0,
      y: 0,
      width: 20,
      height: 20,
      parent_id: slice.id
    })
  ).toThrow(/Cannot add a layer to a slice/)
  expect(() =>
    createVector.execute(figma, {
      x: 0,
      y: 0,
      path: 'M 0 0 L 10 10 Z',
      parent_id: slice.id
    })
  ).toThrow(/Cannot add a layer to a slice/)

  expect(figma.currentPage.children.length).toBe(countBefore)
  expect(figma.graph.getChildren(slice.id)).toEqual([])
})

test('editor slot helpers treat slices as non-containers and undo/redo tracks slice edits', () => {
  const editor = createEditor()
  const pageId = editor.state.currentPageId
  const frameId = editor.createShape('FRAME', 0, 0, 200, 200)
  const rectId = editor.createShape('RECTANGLE', 0, 0, 20, 20, pageId)
  const sliceId = editor.createShape('SLICE', 10, 20, 100, 50, frameId)

  expect(editor.acceptsChildren(sliceId)).toBe(false)
  expect(editor.acceptingParent(sliceId)).toBe(frameId)
  editor.reorderChildWithUndo(rectId, sliceId, 0)
  expect(editor.reparentNodes([rectId], sliceId)).toBe(false)
  expect(editor.graph.getNode(rectId)?.parentId).toBe(pageId)
  expect(editor.graph.getChildren(sliceId)).toEqual([])

  editor.updateNodeWithUndo(sliceId, { x: 30, width: 120 }, 'Move slice')
  expect(editor.graph.getNode(sliceId)).toMatchObject({ x: 30, width: 120 })
  editor.undoAction()
  expect(editor.graph.getNode(sliceId)).toMatchObject({ x: 10, width: 100 })
  editor.redoAction()
  expect(editor.graph.getNode(sliceId)).toMatchObject({ x: 30, width: 120 })

  editor.select([sliceId])
  editor.deleteSelected()
  expect(editor.graph.getNode(sliceId)).toBeUndefined()
  editor.undoAction()
  expect(editor.graph.getNode(sliceId)).toMatchObject({ type: 'SLICE', x: 30, width: 120 })
})
