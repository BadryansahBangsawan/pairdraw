import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI, type FigmaNodeProxy } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { reparentNode } from '#core/tools/structure/hierarchy'

function setup() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const component = figma.createComponent()
  component.name = 'Card'
  const locked = expectDefined(figma.createFrame(), 'frame')
  locked.name = 'Header'
  component.appendChild(locked)
  const slot = expectDefined(component.createSlot(), 'slot')
  slot.name = 'Content'
  const instance = expectDefined(component.createInstance(), 'instance')
  const [lockedCopy, slotCopy] = instance.children as FigmaNodeProxy[]
  const loose = expectDefined(figma.createRectangle(), 'loose')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, figma, component, instance, lockedCopy, slotCopy, loose, editor }
}

describe('placing a layer inside an instance outside its slot', () => {
  test('appendChild refuses and names the instance', () => {
    const { instance, lockedCopy, loose } = setup()
    expect(() => lockedCopy.appendChild(loose)).toThrow(
      /in appendChild: Cannot move node\. New parent is an instance or is inside of an instance\. Instance "Card"/
    )
    expect(() => lockedCopy.appendChild(loose)).toThrow(/slot|detach/i)
    expect(loose.parent?.id).toBe(instance.parent?.id ?? '')
  })

  test('insertChild refuses the same way', () => {
    const { lockedCopy, loose } = setup()
    expect(() => lockedCopy.insertChild(0, loose)).toThrow(
      /in insertChild: Cannot move node\. New parent is an instance or is inside of an instance/
    )
  })

  test('placing content in the slot is allowed', () => {
    const { graph, instance, slotCopy, loose } = setup()
    slotCopy.appendChild(loose)
    expect(graph.getNode(slotCopy.id)?.childIds).toContain(loose.id)
    expect(graph.getNode(instance.id)?.componentPropertyAssignments).not.toEqual({})
  })

  test('moving a layer out of the locked part refuses, naming the instance', () => {
    const { figma, lockedCopy } = setup()
    expect(() => figma.currentPage.appendChild(lockedCopy)).toThrow(
      /in appendChild: Cannot move node\. Node is inside of an instance\. Instance "Card"/
    )
  })

  test('reparent_node refuses both directions', () => {
    const { figma, instance, lockedCopy, loose } = setup()
    expect(() =>
      reparentNode.execute(figma, { id: loose.id, parent_id: lockedCopy.id })
    ).toThrow(/New parent is an instance or is inside of an instance\. Instance "Card"/)
    expect(() =>
      reparentNode.execute(figma, { id: lockedCopy.id, parent_id: figma.currentPage.id })
    ).toThrow(/Node is inside of an instance\. Instance "Card"/)
    expect(instance.children.length).toBe(2)
  })

  test('paste into the locked part creates nothing', async () => {
    const { graph, editor, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    await editor.pasteFromHTML('<div style="width:10px;height:10px;background:red"></div>', undefined)
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(lockedCopy.children.length).toBe(0)
  })
})
