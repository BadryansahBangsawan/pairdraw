import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { getSharedStyles } from '@pairdraw/scene-graph/shared-styles'

const blue = { r: 0.2, g: 0.4, b: 1, a: 1 }

function setup() {
  const editor = createEditor()
  const pageId = editor.graph.getPages()[0].id
  const rect = editor.graph.createNode('RECTANGLE', pageId, {
    name: 'Button',
    x: 0,
    y: 0,
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: blue, opacity: 1, visible: true }]
  })
  editor.select([rect.id])
  return { editor, rect }
}

describe('creating a fill style from the layer', () => {
  test('the style holds the layer paints and the layer binds to it', () => {
    const { editor, rect } = setup()

    const style = editor.createStyleFromSelection('fill', 'Brand/Primary')
    expect(style).not.toBeNull()

    const styles = getSharedStyles(editor.graph, 'fill')
    expect(styles.map((entry) => entry.name)).toEqual(['Brand/Primary'])
    const styleNode = editor.graph.getNode(style?.id ?? '')
    expect(styleNode?.internalOnly).toBe(true)
    expect(styleNode?.sharedStyleType).toBe('FILL')
    expect(styleNode?.fills).toEqual(editor.graph.getNode(rect.id)?.fills)
    expect(editor.graph.getNode(rect.id)?.fillStyleId).toBe(styles[0]?.id)
  })

  test('a name without one falls back to the layer name, and `/` groups stay in the name', () => {
    const { editor, rect } = setup()

    const style = editor.createStyleFromSelection('fill', '   ')
    expect(style?.name).toBe('Button')
    const grouped = editor.createStyleFromSelection('fill', 'Brand/Deep/Accent')
    expect(grouped?.name).toBe('Brand/Deep/Accent')
    expect(getSharedStyles(editor.graph, 'fill').map((entry) => entry.name)).toEqual([
      'Brand/Deep/Accent',
      'Button'
    ])
    expect(editor.graph.getNode(rect.id)?.fillStyleId).toBe(grouped?.source.id)
  })

  test('undo takes back the style and every binding as one step; redo restores both', () => {
    const { editor, rect } = setup()
    const style = editor.createStyleFromSelection('fill', 'Brand/Primary')
    const styleId = style?.source.id

    expect(editor.undo.undo()).toBe('Create style')
    expect(getSharedStyles(editor.graph, 'fill')).toHaveLength(0)
    expect(editor.graph.getNode(rect.id)?.fillStyleId).toBeNull()

    editor.undo.redo()
    const styles = getSharedStyles(editor.graph, 'fill')
    expect(styles).toHaveLength(1)
    expect(styles[0]?.id).toBe(styleId ?? '')
    expect(editor.graph.getNode(rect.id)?.fillStyleId).toBe(styleId)
  })

  test('every selected layer that supports the kind binds, and the style takes the first layer paints', () => {
    const { editor, rect } = setup()
    const pageId = editor.graph.getPages()[0].id
    const other = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Other',
      x: 120,
      y: 0,
      width: 60,
      height: 60,
      fills: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }]
    })
    editor.select([rect.id, other.id])

    const style = editor.createStyleFromSelection('fill', 'Brand/Primary')
    expect(style?.fills).toEqual(editor.graph.getNode(rect.id)?.fills)
    expect(editor.graph.getNode(other.id)?.fillStyleId).toBe(style?.source.id)
  })
})

describe('creating other kinds from the layer', () => {
  test('a stroke style holds the strokes and binds strokeStyleId', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Outlined',
      x: 0,
      y: 0,
      width: 60,
      height: 60,
      strokes: [{ type: 'SOLID', color: blue, opacity: 1, visible: true, weight: 2, align: 'CENTER' }]
    })
    editor.select([rect.id])

    const style = editor.createStyleFromSelection('stroke', 'Frame/Outline')
    expect(style?.sharedStyleType).toBe('FILL')
    expect(style?.name).toBe('Frame/Outline')
    expect(getSharedStyles(editor.graph, 'stroke').map((entry) => entry.name)).toEqual([
      'Frame/Outline'
    ])
    expect(editor.graph.getNode(rect.id)?.strokeStyleId).toBe(style?.source.id)
    expect(style?.strokes).toEqual(editor.graph.getNode(rect.id)?.strokes)
  })

  test('an effect style holds the effects and binds effectStyleId', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Card',
      x: 0,
      y: 0,
      width: 120,
      height: 80,
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 0.25 },
          offset: { x: 0, y: 4 },
          radius: 12,
          spread: 0,
          visible: true
        }
      ]
    })
    editor.select([rect.id])

    const style = editor.createStyleFromSelection('effect', 'Elevation/1')
    expect(style?.sharedStyleType).toBe('EFFECT')
    expect(getSharedStyles(editor.graph, 'effect').map((entry) => entry.name)).toEqual([
      'Elevation/1'
    ])
    expect(editor.graph.getNode(rect.id)?.effectStyleId).toBe(style?.source.id)
    expect(style?.effects).toEqual(editor.graph.getNode(rect.id)?.effects)
  })
})

describe('which layers a created style takes and binds', () => {
  test('the style takes the first layer that shows the kind, skipping a group first in the selection', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const group = editor.graph.createNode('GROUP', pageId, { name: 'Group' })
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Card',
      x: 0,
      y: 0,
      width: 80,
      height: 80,
      fills: [{ type: 'SOLID', color: blue, opacity: 1, visible: true }]
    })
    editor.select([group.id, rect.id])

    const style = editor.createStyleFromSelection('fill', 'Brand/Grouped')

    expect(style?.fills).toEqual(editor.graph.getNode(rect.id)?.fills)
    expect((style?.fills ?? []).length).toBe(1)
    expect(editor.graph.getNode(rect.id)?.fillStyleId).toBe(style?.source.id)
  })

  test('nothing is created when no selected layer shows the kind', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const bare = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Bare',
      width: 40,
      height: 40
    })
    editor.select([bare.id])

    expect(editor.canCreateStyle('fill')).toBe(false)
    expect(editor.createStyleFromSelection('fill', 'Empty')).toBeNull()
    expect(getSharedStyles(editor.graph, 'fill')).toHaveLength(0)

    const text = editor.graph.createNode('TEXT', pageId, { name: 'Label', text: 'Hi' })
    editor.select([text.id])
    expect(editor.canCreateStyle('text')).toBe(true)
    editor.select([bare.id])
    expect(editor.canCreateStyle('text')).toBe(false)
  })

  test('a field left undefined on a hand-built node carries no style', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const partial = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Partial',
      width: 40,
      height: 40,
      fills: [{ type: 'SOLID', color: blue, opacity: 1, visible: true }]
    })
    // A `.pen`, `.fig` or HTML import can build a node with the field unset even though the type
    // says it is required; that must not read as a paint to save.
    ;(partial as { fills?: unknown }).fills = undefined
    editor.select([partial.id])

    expect(editor.canCreateStyle('fill')).toBe(false)
    expect(editor.createStyleFromSelection('fill', 'Partial')).toBeNull()
    expect(getSharedStyles(editor.graph, 'fill')).toHaveLength(0)
  })

  test('a mixed selection binds only the layers that support the kind', () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Painted',
      width: 40,
      height: 40,
      fills: [{ type: 'SOLID', color: blue, opacity: 1, visible: true }]
    })
    const text = editor.graph.createNode('TEXT', pageId, { name: 'Label', text: 'Hi' })
    editor.select([rect.id, text.id])

    const style = editor.createStyleFromSelection('text', 'Body/Small')
    expect(style).not.toBeNull()
    expect(editor.graph.getNode(text.id)?.textStyleId).toBe(style?.source.id)
    expect(editor.graph.getNode(rect.id)?.textStyleId).toBeNull()
  })
})
