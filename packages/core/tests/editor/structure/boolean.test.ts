import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { TRANSPARENT } from '@pairdraw/core/constants'
import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'
import { getAxisAlignedWorldBounds } from '@pairdraw/scene-graph/coordinate'

describe('booleanOperationSelected', () => {
  test('wraps selected nodes in a boolean operation container', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 10,
      y: 20,
      width: 30,
      height: 40
    })
    const second = editor.graph.createNode('ELLIPSE', pageId, {
      x: 80,
      y: 90,
      width: 20,
      height: 10
    })

    editor.select([first.id, second.id])
    editor.booleanOperationSelected('UNION')

    const [booleanId] = [...editor.state.selectedIds]
    const booleanNode = editor.graph.getNode(booleanId)
    expect(booleanNode?.type).toBe('BOOLEAN_OPERATION')
    expect(booleanNode?.booleanOperation).toBe('UNION')
    expect(booleanNode?.fills).toEqual(first.fills)
    expect(booleanNode?.childIds).toEqual([first.id, second.id])
    expect(editor.graph.getNode(first.id)?.parentId).toBe(booleanId)
    expect(editor.graph.getNode(second.id)?.parentId).toBe(booleanId)
  })

  test('does not wrap unsupported text nodes', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('TEXT', pageId, {
      text: 'Nope',
      fontFamily: 'Definitely Missing Font'
    })
    const second = editor.graph.createNode('RECTANGLE', pageId)

    editor.select([first.id, second.id])
    const result = editor.booleanOperationSelected('UNION')

    expect(result).toBeNull()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([first.id, second.id])
    expect(editor.state.selectedIds).toEqual(new Set([first.id, second.id]))
  })

  test('does not wrap complex script text without shaping support', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('TEXT', pageId, {
      text: 'مرحبا',
      fontFamily: 'Inter'
    })
    const second = editor.graph.createNode('RECTANGLE', pageId)

    editor.select([first.id, second.id])
    const result = editor.booleanOperationSelected('UNION')

    expect(result).toBeNull()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([first.id, second.id])
  })

  test('does not wrap visible image fills', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      fills: [
        {
          type: 'IMAGE',
          imageHash: 'image',
          imageScaleMode: 'FILL',
          color: TRANSPARENT,
          opacity: 1,
          visible: true
        }
      ]
    })
    const second = editor.graph.createNode('RECTANGLE', pageId)

    editor.select([first.id, second.id])
    const result = editor.booleanOperationSelected('UNION')

    expect(result).toBeNull()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([first.id, second.id])
  })

  test('undo and redo preserve parent order and selection', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const before = editor.graph.createNode('RECTANGLE', pageId, { name: 'Before' })
    const first = editor.graph.createNode('RECTANGLE', pageId, { name: 'First' })
    const second = editor.graph.createNode('ELLIPSE', pageId, { name: 'Second' })
    const after = editor.graph.createNode('RECTANGLE', pageId, { name: 'After' })

    editor.select([first.id, second.id])
    editor.booleanOperationSelected('EXCLUDE')
    const [booleanId] = [...editor.state.selectedIds]
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([before.id, booleanId, after.id])

    editor.undo.undo()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([
      before.id,
      first.id,
      second.id,
      after.id
    ])
    expect(editor.state.selectedIds).toEqual(new Set([first.id, second.id]))

    editor.undo.redo()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([before.id, booleanId, after.id])
    expect(editor.graph.getNode(booleanId)?.booleanOperation).toBe('EXCLUDE')
    expect(editor.state.selectedIds).toEqual(new Set([booleanId]))
  })

  // Recorded in Figma desktop 126 with Union, Subtract, Intersect, and Exclude from the canvas.
  test('takes the fill of the topmost operand, or the base for Subtract, and no strokes', () => {
    const solid = (r: number, g: number, b: number) => [
      { type: 'SOLID' as const, color: { r, g, b, a: 1 }, opacity: 1, visible: true }
    ]
    const operands = (editor: ReturnType<typeof createEditor>) => {
      const pageId = editor.state.currentPageId
      const base = editor.graph.createNode('RECTANGLE', pageId, { fills: solid(0, 1, 0) })
      const top = editor.graph.createNode('RECTANGLE', pageId, {
        x: 20,
        fills: solid(0, 0, 1),
        strokes: [{ ...solid(0, 0, 0)[0], weight: 1, align: 'CENTER' }]
      })
      // Selected top first: the stack, not the selection order, decides.
      editor.select([top.id, base.id])
      return { base, top }
    }
    for (const operation of ['UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE'] as const) {
      const editor = createEditor()
      const { base, top } = operands(editor)
      editor.booleanOperationSelected(operation)
      const [booleanId] = [...editor.state.selectedIds]
      const booleanNode = editor.graph.getNode(booleanId)
      const source = operation === 'SUBTRACT' ? base : top
      expect(booleanNode?.fills).toEqual(source.fills)
      expect(booleanNode?.strokes).toEqual([])
      expect(booleanNode?.childIds).toEqual([base.id, top.id])
    }
  })
})

describe('container placement inside a rotated frame', () => {
  function rotatedFrameWithChildren() {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', pageId, {
      x: 100,
      y: 200,
      width: 300,
      height: 300,
      rotation: 90
    })
    const first = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 10,
      y: 20,
      width: 30,
      height: 30
    })
    const second = editor.graph.createNode('RECTANGLE', frame.id, {
      x: 60,
      y: 70,
      width: 20,
      height: 20
    })
    const before = [first, second].map((node) => getAxisAlignedWorldBounds(node, editor.graph))
    return { editor, frame, first, second, before }
  }

  function expectContainerInFrameAxes(editor: ReturnType<typeof createEditor>, id: string) {
    const container = editor.graph.getNode(id)
    expect(container?.x).toBeCloseTo(10, 6)
    expect(container?.y).toBeCloseTo(20, 6)
    expect(container?.width).toBeCloseTo(70, 6)
    expect(container?.height).toBeCloseTo(70, 6)
  }

  test('a boolean operation sits in the frame axes and keeps its operands where drawn', () => {
    const { editor, first, second, before } = rotatedFrameWithChildren()
    editor.select([first.id, second.id])
    editor.booleanOperationSelected('UNION')

    const [booleanId] = [...editor.state.selectedIds]
    expectContainerInFrameAxes(editor, booleanId)
    const after = [first, second].map((node) => getAxisAlignedWorldBounds(node, editor.graph))
    for (const [index, bounds] of after.entries()) {
      expect(bounds.x).toBeCloseTo(before[index].x, 6)
      expect(bounds.y).toBeCloseTo(before[index].y, 6)
    }
  })

  test('a group sits in the frame axes and keeps its children where drawn', () => {
    const { editor, first, second, before } = rotatedFrameWithChildren()
    editor.select([first.id, second.id])
    editor.groupSelected()

    const [groupId] = [...editor.state.selectedIds]
    expect(editor.graph.getNode(groupId)?.type).toBe('GROUP')
    expectContainerInFrameAxes(editor, groupId)
    const after = [first, second].map((node) => getAxisAlignedWorldBounds(node, editor.graph))
    for (const [index, bounds] of after.entries()) {
      expect(bounds.x).toBeCloseTo(before[index].x, 6)
      expect(bounds.y).toBeCloseTo(before[index].y, 6)
    }
  })
})

describe('booleanOperationSelected inside an instance', () => {
  test('refuses the locked part and leaves the graph and undo unchanged', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const component = editor.graph.createNode('COMPONENT', pageId, { width: 100, height: 100 })
    editor.graph.createNode('RECTANGLE', component.id, { width: 30, height: 30 })
    editor.graph.createNode('RECTANGLE', component.id, { x: 10, width: 30, height: 30 })
    const instance = editor.graph.createInstance(component.id, pageId)
    if (!instance) throw new Error('missing instance')
    const copies = editor.graph.getChildren(instance.id)
    editor.select(copies.map((node) => node.id))
    const before = [...editor.graph.nodes.keys()]

    expect(() => editor.booleanOperationSelected('UNION')).toThrow(
      /Cannot move node\. New parent is an instance or is inside of an instance\. Instance/
    )
    expect([...editor.graph.nodes.keys()]).toEqual(before)
    expect(editor.graph.getNode(instance.id)?.childIds).toEqual(copies.map((node) => node.id))
    expect(editor.undo.canUndo).toBe(false)
  })
})

describe('changing an existing boolean group', () => {
  test('changes its operation in place and one undo restores it', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 0,
      y: 0,
      width: 40,
      height: 40
    })
    const second = editor.graph.createNode('ELLIPSE', pageId, {
      x: 20,
      y: 20,
      width: 40,
      height: 40
    })
    editor.select([first.id, second.id])
    editor.booleanOperationSelected('UNION')
    const booleanId = [...editor.state.selectedIds][0]
    const before = editor.graph.getNode(booleanId as string)
    if (!before || !booleanId) throw new Error('missing boolean')

    const result = editor.booleanOperationSelected('SUBTRACT')

    expect(result).not.toBeNull()
    const changed = editor.graph.getNode(booleanId)
    expect(changed?.booleanOperation).toBe('SUBTRACT')
    expect(changed?.id).toBe(before.id)
    expect(changed?.childIds).toEqual(before.childIds)
    expect(editor.state.selectedIds).toEqual(new Set([booleanId]))
    expect(editor.undo.canUndo).toBe(true)

    editor.undo.undo()

    expect(editor.graph.getNode(booleanId)?.booleanOperation).toBe('UNION')
    expect(editor.graph.getNode(booleanId)?.childIds).toEqual(before.childIds)
  })

  test('picking the current operation changes nothing and adds no undo entry', () => {
    const figma = new FigmaAPI(new SceneGraph())
    const first = figma.createRectangle()
    const second = figma.createRectangle()
    const boolean = figma.union([first, second], figma.currentPage)

    const editor = createEditor({ graph: figma.graph, skipInitialGraphSetup: true })
    editor.select([boolean.id])

    expect(editor.booleanOperationSelected('UNION')).toBeNull()
    expect(editor.graph.getNode(boolean.id)?.booleanOperation).toBe('UNION')
    expect(editor.undo.canUndo).toBe(false)
  })

  test('keeps today’s create behaviour for a mixed selection', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 0,
      y: 0,
      width: 40,
      height: 40
    })
    const second = editor.graph.createNode('ELLIPSE', pageId, {
      x: 20,
      y: 20,
      width: 40,
      height: 40
    })
    editor.select([first.id, second.id])
    editor.booleanOperationSelected('UNION')
    const booleanId = [...editor.state.selectedIds][0] as string
    const third = editor.graph.createNode('RECTANGLE', pageId, {
      x: 80,
      y: 0,
      width: 20,
      height: 20
    })

    editor.select([booleanId, third.id])
    editor.booleanOperationSelected('SUBTRACT')

    const created = editor.graph.getNode([...editor.state.selectedIds][0] as string)
    expect(created?.type).toBe('BOOLEAN_OPERATION')
    expect(created?.booleanOperation).toBe('SUBTRACT')
    expect(created?.id).not.toBe(booleanId)
    expect(created?.childIds).toEqual([booleanId, third.id])
  })
})

test('leaves a boolean copy inside an instance with its component’s operation', () => {
  const figma = new FigmaAPI(new SceneGraph())
  const component = figma.createComponent()
  const first = figma.createRectangle()
  const second = figma.createRectangle()
  second.x = 20
  const boolean = figma.union([first, second], component)
  const instance = component.createInstance()
  const copy = [...instance.children].find((node) => node.type === 'BOOLEAN_OPERATION')
  if (!copy) throw new Error('missing boolean copy')
  const editor = createEditor({ graph: figma.graph, skipInitialGraphSetup: true })
  editor.select([copy.id])
  editor.booleanOperationSelected('SUBTRACT')
  expect(copy.booleanOperation).toBe('UNION')
  expect(boolean.booleanOperation).toBe('UNION')
})
