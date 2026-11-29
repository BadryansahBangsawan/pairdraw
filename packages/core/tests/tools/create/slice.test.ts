import { expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { createSlice } from '#core/tools/create/basic'
import { reparentNode } from '#core/tools/structure/hierarchy'
import { SceneGraph } from '@pairdraw/scene-graph'

test('create_slice and figma.createSlice make real slice layers', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const viaProxy = figma.createSlice()
  viaProxy.name = 'Proxy slice'

  const created = await createSlice.execute(figma, {
    x: 10,
    y: 10,
    width: 40,
    height: 30,
    name: 'Tool slice'
  })

  expect(typeof created.id).toBe('string')
  expect(created.type).toBe('SLICE')
  expect(figma.graph.getNode(viaProxy.id)?.type).toBe('SLICE')
  expect(figma.graph.getNode(created.id)?.type).toBe('SLICE')
  expect(figma.graph.getNode(created.id)).toMatchObject({ x: 10, y: 10, width: 40, height: 30 })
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
  expect(() =>
    reparentNode.execute(figma, { id: rect.id, parent_id: slice.id })
  ).toThrow(/Cannot add a layer to a slice/)
})
