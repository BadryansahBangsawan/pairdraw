import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI, type FigmaNodeProxy } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { duplicateNode } from '#core/editor/clipboard'
import { cloneNode } from '#core/tools/structure/basic'
import { createComponent } from '#core/tools/create/components'
import { flattenNodes, groupNodes, reparentNode } from '#core/tools/structure/hierarchy'
import { booleanUnion } from '#core/tools/vector/boolean'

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
  const other = expectDefined(figma.createRectangle(), 'other')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, figma, component, instance, lockedCopy, slotCopy, loose, other, editor }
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
    expect(() => reparentNode.execute(figma, { id: loose.id, parent_id: lockedCopy.id })).toThrow(
      /New parent is an instance or is inside of an instance\. Instance "Card"/
    )
    expect(() =>
      reparentNode.execute(figma, { id: lockedCopy.id, parent_id: figma.currentPage.id })
    ).toThrow(/Node is inside of an instance\. Instance "Card"/)
    expect(instance.children.length).toBe(2)
  })

  test('paste into the locked part creates nothing', async () => {
    const { graph, editor, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    await editor.pasteFromHTML(
      '<div style="width:10px;height:10px;background:red"></div>',
      undefined
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(lockedCopy.children.length).toBe(0)
  })
})

describe('grouping and cloning through the proxy and tools', () => {
  test('figma.group refuses a new parent inside the instance', () => {
    const { figma, lockedCopy, loose, other } = setup()
    expect(() =>
      figma.group(
        [figma.getNodeById(loose.id), figma.getNodeById(other.id)] as FigmaNodeProxy[],
        figma.getNodeById(lockedCopy.id) as FigmaNodeProxy
      )
    ).toThrow(
      /in group: Cannot move node\. New parent is an instance or is inside of an instance\. Instance "Card"/
    )
    expect(lockedCopy.children.length).toBe(0)
  })

  test('figma.group refuses moving locked layers out to the page', () => {
    const { graph, figma, instance, lockedCopy, slotCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => figma.group([lockedCopy, slotCopy], figma.currentPage)).toThrow(
      /in group: Cannot move node\. Node is inside of an instance\. Instance "Card"/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(instance.children.length).toBe(2)
  })

  test('group_nodes refuses grouping locked layers under the instance', () => {
    const { graph, figma, instance, lockedCopy, slotCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => groupNodes.execute(figma, { ids: [lockedCopy.id, slotCopy.id] })).toThrow(
      /Cannot move node/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(instance.children.length).toBe(2)
  })

  test('clone and clone_node refuse a new layer inside the instance', () => {
    const { graph, figma, instance, lockedCopy, loose } = setup()
    expect(() => lockedCopy.clone()).toThrow(/in clone: Cannot move node/)
    const before = [...graph.nodes.keys()]
    expect(() => cloneNode.execute(figma, { id: lockedCopy.id })).toThrow(/Cannot move node/)
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(instance.children.length).toBe(2)
    expect(() =>
      duplicateNode({ graph }, expectDefined(graph.getNode(loose.id), 'loose'), instance.id, {
        x: 0,
        y: 0
      })
    ).toThrow(/Cannot move node/)
  })
})

describe('create component refuses a source that belongs to another component', () => {
  test('the proxy refuses a layer inside an instance and changes nothing', () => {
    const { graph, figma, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => figma.createComponentFromNode(lockedCopy)).toThrow(
      /in createComponentFromNode: Cannot create component from node\..*Instance "Card"/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(lockedCopy.id)?.type).toBe('FRAME')
  })

  test('the create_component tool refuses the same layer', () => {
    const { graph, figma, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => createComponent.execute(figma, { id: lockedCopy.id })).toThrow(
      /Cannot create component from node/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
  })

  test('the proxy refuses a layer inside a component', () => {
    const { figma, component } = setup()
    const child = expectDefined(component.children[0], 'component child')
    expect(() => figma.createComponentFromNode(child)).toThrow(
      /Cannot create component from node\..*holds this layer/
    )
  })

  test('the editor refuses a layer inside an instance and keeps it a frame', () => {
    const { graph, editor, instance, lockedCopy } = setup()
    editor.select([lockedCopy.id])
    expect(() => editor.createComponentFromSelection()).toThrow(
      /Cannot create component from node\..*Instance "Card"/
    )
    expect(graph.getNode(lockedCopy.id)?.type).toBe('FRAME')
    expect(graph.getNode(lockedCopy.id)?.parentId).toBe(instance.id)
  })
})

describe('boolean and flatten refuse the locked part of an instance', () => {
  test('flatten refuses the instance as parent and changes nothing', () => {
    const { graph, figma, instance, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => figma.flatten([lockedCopy], instance)).toThrow(
      /in flatten: Cannot move node\. New parent is an instance or is inside of an instance\. Instance "Card"/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(instance.id)?.childIds.length).toBe(2)
  })

  test('a boolean operation refuses the instance as parent and changes nothing', () => {
    const { graph, figma, instance, lockedCopy, loose } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => figma.union([lockedCopy, loose], instance)).toThrow(
      /in union: Cannot move node\. New parent is an instance or is inside of an instance\. Instance "Card"/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(instance.id)?.childIds.length).toBe(2)
  })

  test('a boolean operation refuses a locked source', () => {
    const { graph, figma, lockedCopy, loose } = setup()
    const before = [...graph.nodes.keys()]
    const parentBefore = graph.getNode(lockedCopy.id)?.parentId
    expect(() => figma.union([loose, lockedCopy], figma.currentPage)).toThrow(
      /in union: Cannot move node\. Node is inside of an instance\. Instance "Card"/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(lockedCopy.id)?.parentId).toBe(parentBefore)
  })

  test('flatten_nodes refuses a locked layer', () => {
    const { graph, figma, lockedCopy } = setup()
    const before = [...graph.nodes.keys()]
    expect(() => flattenNodes.execute(figma, { ids: [lockedCopy.id] })).toThrow(
      /Cannot move node/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
  })

  test('boolean_union reports the refusal without changing the graph', () => {
    const { graph, figma, instance, lockedCopy, loose } = setup()
    const before = [...graph.nodes.keys()]
    const result = booleanUnion.execute(figma, { ids: [lockedCopy.id, loose.id] }) as {
      error?: string
    }
    expect(result.error).toMatch(/New parent is an instance or is inside of an instance/)
    expect([...graph.nodes.keys()]).toEqual(before)
  })

  test('flatten and boolean allow slot content', () => {
    const { graph, figma, slotCopy } = setup()
    const first = figma.createRectangle()
    const second = figma.createRectangle()
    slotCopy.appendChild(first)
    slotCopy.appendChild(second)
    const vector = figma.flatten([first], slotCopy)
    expect(graph.getNode(vector.id)?.parentId).toBe(slotCopy.id)
    const third = figma.createRectangle()
    const fourth = figma.createRectangle()
    slotCopy.appendChild(third)
    slotCopy.appendChild(fourth)
    const union = figma.union([third, fourth], slotCopy)
    expect(graph.getNode(union.id)?.parentId).toBe(slotCopy.id)
  })
})

describe('ungroup refuses the locked part of an instance', () => {
  test('the proxy and the editor refuse an instance group and change nothing', () => {
    const { graph, figma, editor } = setup()
    const component = figma.createComponent()
    const first = figma.createRectangle()
    const second = figma.createRectangle()
    component.appendChild(first)
    component.appendChild(second)
    const group = figma.group([first, second], component)
    const instance = component.createInstance()
    const copy = graph.getChildren(instance.id)[0]
    const copyProxy = expectDefined(figma.getNodeById(copy.id), 'group copy')
    const before = [...graph.nodes.keys()]
    expect(() => figma.ungroup(copyProxy)).toThrow(
      /in ungroup: Cannot move node\. New parent is an instance or is inside of an instance\. Instance/
    )
    expect([...graph.nodes.keys()]).toEqual(before)

    editor.select([copy.id])
    expect(() => editor.ungroupSelected(graph.getNode(copy.id))).toThrow(
      /in ungroup: Cannot move node\. New parent is an instance or is inside of an instance\. Instance/
    )
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(instance.id)?.childIds).toEqual([copy.id])
  })
})
