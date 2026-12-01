import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'

function required<T>(value: T | null | undefined, what: string): T {
  if (value == null) throw new Error(`missing ${what}`)
  return value
}

const red = [
  {
    type: 'SOLID' as const,
    color: { r: 1, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL' as const
  }
]

/** A component with one slot, an instance of it, and a placeholder layer inside that slot. */
function slotDocument() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const component = graph.createNode('COMPONENT', page.id, {
    name: 'Card',
    componentPropertyDefinitions: [
      { id: 'slot:content', name: 'Content', type: 'SLOT', defaultValue: '' }
    ]
  })
  graph.createNode('FRAME', component.id, {
    name: 'Content',
    width: 100,
    height: 100,
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:content' }]
  })
  const instance = required(graph.createInstance(component.id, page.id), 'instance')
  const slot = required(
    [...graph.nodes.values()].find(
      (node) => node.name === 'Content' && node.parentId === instance.id
    ),
    'slot frame'
  )
  const body = graph.createNode('RECTANGLE', slot.id, { name: 'Body', width: 40, height: 20 })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, editor, instance, slot, body }
}

function assignment(instance: SceneNode): SceneNode['componentPropertyAssignments'] {
  return instance.componentPropertyAssignments
}

describe('the first edit inside a slot', () => {
  test('undo puts the slot back under the component', () => {
    const { graph, editor, instance, body } = slotDocument()
    editor.updateNodeWithUndo(body.id, { fills: red }, 'Fill')
    expect(assignment(required(graph.getNode(instance.id), 'instance'))).toHaveProperty(
      'slot:content'
    )

    editor.undo.undo()

    const afterUndo = required(graph.getNode(instance.id), 'instance')
    expect(afterUndo.componentPropertyAssignments).not.toHaveProperty('slot:content')
    const bodyAfterUndo = required(graph.getNode(body.id), 'body')
    expect(bodyAfterUndo.fills).toEqual([])
  })

  test('redo claims the slot again', () => {
    const { graph, editor, instance, body } = slotDocument()
    editor.updateNodeWithUndo(body.id, { fills: red }, 'Fill')
    editor.undo.undo()
    editor.undo.redo()

    expect(assignment(required(graph.getNode(instance.id), 'instance'))).toHaveProperty(
      'slot:content'
    )
    expect(required(graph.getNode(body.id), 'body').fills).toEqual(red as never)
  })

  test('a write that changes nothing neither records nor claims', () => {
    const { graph, editor, instance, body } = slotDocument()
    const current = required(graph.getNode(body.id), 'body').fills
    editor.updateNode(body.id, { fills: current })

    expect(assignment(required(graph.getNode(instance.id), 'instance'))).not.toHaveProperty(
      'slot:content'
    )
  })
})

function componentsInSlot() {
  const document = slotDocument()
  const first = document.graph.createNode('COMPONENT', document.slot.id, {
    name: 'First',
    width: 10,
    height: 10
  })
  const second = document.graph.createNode('COMPONENT', document.slot.id, {
    name: 'Second',
    width: 10,
    height: 10
  })
  return { ...document, first, second }
}

describe('the combine-capability check', () => {
  test('does not claim the unclaimed slot on an editable document', () => {
    const { graph, editor, instance, first, second } = componentsInSlot()
    editor.select([first.id, second.id])
    const before = JSON.stringify(assignment(required(graph.getNode(instance.id), 'instance')))
    const undoBefore = editor.undo.canUndo

    expect(editor.canCombineComponentsAsVariants(editor.getSelectedNodes())).toBe(true)
    expect(JSON.stringify(assignment(required(graph.getNode(instance.id), 'instance')))).toBe(
      before
    )
    expect(editor.undo.canUndo).toBe(undoBefore)
  })

  test('does not claim the unclaimed slot on a read-only document', () => {
    const { graph, editor, instance, first, second } = componentsInSlot()
    editor.setReadOnly(true)
    editor.select([first.id, second.id])
    const before = JSON.stringify(assignment(required(graph.getNode(instance.id), 'instance')))
    const undoBefore = editor.undo.canUndo

    expect(() => editor.canCombineComponentsAsVariants(editor.getSelectedNodes())).not.toThrow()
    expect(JSON.stringify(assignment(required(graph.getNode(instance.id), 'instance')))).toBe(
      before
    )
    expect(editor.undo.canUndo).toBe(undoBefore)
  })
})

describe('combining components in a slot', () => {
  test('still claims the slot when the user runs the action', () => {
    const { graph, editor, instance, first, second } = componentsInSlot()
    editor.select([first.id, second.id])

    editor.createComponentSetFromComponents()

    expect(assignment(required(graph.getNode(instance.id), 'instance'))).toHaveProperty(
      'slot:content'
    )
    expect(editor.undo.canUndo).toBe(true)
  })
})
