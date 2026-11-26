import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI } from '@pairdraw/core/figma-api'

// Recorded in Figma desktop 126: Combine as variants from the canvas pads the set and outlines it;
// the plugin API's combineAsVariants wraps the components exactly.

function components(editor: ReturnType<typeof createEditor>) {
  const page = editor.state.currentPageId
  const a = editor.graph.createNode('COMPONENT', page, {
    name: 'v=a',
    x: 200,
    width: 60,
    height: 60
  })
  const b = editor.graph.createNode('COMPONENT', page, {
    name: 'v=b',
    x: 300,
    y: 50,
    width: 60,
    height: 60
  })
  return [a, b]
}

describe('combine as variants', () => {
  test('the canvas command pads the set by 20 and outlines it with a dashed purple stroke', () => {
    const editor = createEditor()
    try {
      const [a, b] = components(editor)
      editor.select([a.id, b.id])
      editor.createComponentSetFromComponents()
      const set = editor.graph.getNode(a.parentId ?? '')
      expect(set).toMatchObject({ type: 'COMPONENT_SET', x: 180, y: -20, width: 200, height: 150 })
      expect(set?.fills).toEqual([])
      expect(set?.cornerRadius).toBe(5)
      expect(set?.strokes[0]).toMatchObject({ weight: 1, align: 'INSIDE', dashPattern: [10, 5] })
      expect(editor.graph.getNode(a.id)).toMatchObject({ x: 20, y: 20 })
      expect(editor.graph.getNode(b.id)).toMatchObject({ x: 120, y: 70 })
    } finally {
      editor.dispose()
    }
  })

  test('plain names become one Property 1 whose values are the names', () => {
    const editor = createEditor()
    try {
      const page = editor.state.currentPageId
      const a = editor.graph.createNode('COMPONENT', page, { name: 'Button', width: 60 })
      const b = editor.graph.createNode('COMPONENT', page, { name: 'Card', x: 100, width: 60 })
      editor.select([a.id, b.id])
      editor.createComponentSetFromComponents()
      const set = editor.graph.getNode(a.parentId ?? '')
      expect(set?.componentPropertyDefinitions).toMatchObject([
        {
          name: 'Property 1',
          type: 'VARIANT',
          defaultValue: 'Button',
          variantOptions: ['Button', 'Card']
        }
      ])
      expect(editor.graph.getNode(a.id)).toMatchObject({
        name: 'Button',
        componentPropertyValues: { 'Property 1': 'Button' }
      })
      expect(editor.graph.getNode(b.id)).toMatchObject({
        name: 'Card',
        componentPropertyValues: { 'Property 1': 'Card' }
      })
    } finally {
      editor.dispose()
    }
  })

  test('two components with the same name still get distinct options', () => {
    const editor = createEditor()
    try {
      const page = editor.state.currentPageId
      const a = editor.graph.createNode('COMPONENT', page, { name: 'Button', width: 60 })
      const b = editor.graph.createNode('COMPONENT', page, { name: 'Button', x: 100, width: 60 })
      const c = editor.graph.createNode('COMPONENT', page, { name: '  ', x: 200, width: 60 })
      editor.select([a.id, b.id, c.id])
      editor.createComponentSetFromComponents()
      const set = editor.graph.getNode(a.parentId ?? '')
      expect(set?.componentPropertyDefinitions?.[0]?.variantOptions).toEqual([
        'Button',
        'Button 2',
        'Variant'
      ])
      expect(editor.graph.getNode(b.id)?.componentPropertyValues).toEqual({
        'Property 1': 'Button 2'
      })
      expect(editor.graph.getNode(c.id)?.componentPropertyValues).toEqual({
        'Property 1': 'Variant'
      })
    } finally {
      editor.dispose()
    }
  })

  test('undo is one step and puts the components back in place', () => {
    const editor = createEditor()
    try {
      const [a, b] = components(editor)
      const pageId = editor.state.currentPageId
      const before = [a.id, b.id].map((id) => {
        const node = editor.graph.getNode(id)
        return [node?.x, node?.y, node?.parentId]
      })
      const beforeOrder = editor.graph.getChildren(pageId).map((node) => node.id)
      editor.select([a.id, b.id])
      editor.createComponentSetFromComponents()
      const setId = editor.graph.getNode(a.id)?.parentId ?? ''
      expect(editor.undo.undo()).toBe('Combine as variants')
      expect(editor.graph.getNode(setId)).toBeUndefined()
      expect(
        [a.id, b.id].map((id) => {
          const node = editor.graph.getNode(id)
          return [node?.x, node?.y, node?.parentId]
        })
      ).toEqual(before)
      expect(editor.graph.getChildren(pageId).map((node) => node.id)).toEqual(beforeOrder)
      expect([...editor.state.selectedIds]).toEqual([a.id, b.id])
    } finally {
      editor.dispose()
    }
  })

  test('only two or more sibling, writable components are eligible', () => {
    const editor = createEditor()
    try {
      const page = editor.state.currentPageId
      const a = editor.graph.createNode('COMPONENT', page, { name: 'a', width: 60 })
      const b = editor.graph.createNode('COMPONENT', page, { name: 'b', x: 100, width: 60 })
      expect(editor.canCombineComponentsAsVariants([a, b])).toBe(true)
      expect(editor.canCombineComponentsAsVariants([a])).toBe(false)

      const frame = editor.graph.createNode('FRAME', page, { width: 10, height: 10 })
      const c = editor.graph.createNode('COMPONENT', frame.id, { name: 'c', width: 60 })
      expect(editor.canCombineComponentsAsVariants([a, c])).toBe(false)
      expect(editor.canCombineComponentsAsVariants([a, frame])).toBe(false)

      const instance = editor.graph.createInstance(a.id, page)
      if (!instance) throw new Error('no instance')
      expect(editor.canCombineComponentsAsVariants([a, instance])).toBe(false)

      const library = editor.graph.createNode('COMPONENT', page, {
        name: 'lib',
        x: 200,
        width: 60,
        internalOnly: true
      })
      expect(editor.canCombineComponentsAsVariants([a, library])).toBe(false)
      expect(editor.canCombineComponentsAsVariants([a, b, library])).toBe(false)
    } finally {
      editor.dispose()
    }
  })

  test('the plugin API wraps the components exactly', () => {
    const editor = createEditor()
    try {
      const figma = new FigmaAPI(editor.graph)
      figma.currentPage = figma.wrapNode(editor.state.currentPageId)
      const a = figma.createComponent()
      a.name = 'v=a'
      a.resize(60, 60)
      a.x = 200
      const b = figma.createComponent()
      b.name = 'v=b'
      b.resize(60, 60)
      b.x = 300
      b.y = 50
      const set = figma.combineAsVariants([a, b], figma.currentPage)
      expect([set.x, set.y, set.width, set.height]).toEqual([200, 0, 160, 110])
      expect(set.fills).toEqual([])
      expect(set.strokes).toEqual([])
      expect(set.children.map((child) => [child.x, child.y])).toEqual([
        [0, 0],
        [100, 50]
      ])
    } finally {
      editor.dispose()
    }
  })
})
