import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

function required<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) throw new Error(`missing ${what}`)
  return value
}

/** Layers outside every component definition: the instance copies a reopened file shows. */
function shownLayer(graph: SceneGraph, name: string, type: string) {
  return [...graph.nodes.values()].find((node) => {
    if (node.type !== type || node.name !== name) return false
    let parent = node.parentId ? graph.getNode(node.parentId) : undefined
    while (parent) {
      if (parent.type === 'COMPONENT') return false
      parent = parent.parentId ? graph.getNode(parent.parentId) : undefined
    }
    return true
  })
}

/** A component with one slot, whose instance holds a nested instance of another component. */
function slotWithNestedInstance() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const card = graph.createNode('COMPONENT', page.id, {
    name: 'Card',
    componentPropertyDefinitions: [
      { id: 'slot:content', name: 'Content', type: 'SLOT', defaultValue: '' }
    ]
  })
  graph.createNode('FRAME', card.id, {
    name: 'Content',
    width: 100,
    height: 100,
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:content' }]
  })
  const chip = graph.createNode('COMPONENT', page.id, { name: 'Chip', width: 100, height: 40 })
  graph.createNode('TEXT', chip.id, { name: 'Label', text: 'one', width: 40, height: 16 })
  const instance = required(graph.createInstance(card.id, page.id), 'instance')
  const slot = required(
    [...graph.nodes.values()].find((node) => node.name === 'Content' && node.parentId === instance.id),
    'slot frame'
  )
  graph.createInstance(chip.id, slot.id)
  const label = required(
    [...graph.nodes.values()].find(
      (node) => node.name === 'Label' && graph.isDescendant(node.id, slot.id)
    ),
    'nested label'
  )
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, editor, instance, label }
}

describe('a nested instance placed in slot content', () => {
  test('keeps an edit to its text through save and a fresh reopen', async () => {
    const { graph, editor, label } = slotWithNestedInstance()
    editor.updateNode(label.id, { text: 'two' } as never)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)

    const copy = shownLayer(reopened, 'Chip', 'INSTANCE')
    expect(copy).toBeDefined()
    const labelCopy = shownLayer(reopened, 'Label', 'TEXT')
    expect(labelCopy?.text).toBe('two')
  })

  test('keeps the edit of a nested layer inside a file made in Figma', async () => {
    const file = 'packages/docs/public/examples/design-system.fig'
    const graph = await parseFigFile(await Bun.file(file).arrayBuffer())
    const editor = createEditor({ graph, skipInitialGraphSetup: true })
    const target = (() => {
      for (const node of graph.nodes.values()) {
        if (node.type !== 'INSTANCE') continue
        const inner = [...graph.nodes.values()].find(
          (candidate) => candidate.type === 'INSTANCE' && graph.isDescendant(candidate.id, node.id)
        )
        if (!inner) continue
        const text = [...graph.nodes.values()].find(
          (candidate) =>
            candidate.type === 'TEXT' && candidate.text && graph.isDescendant(candidate.id, inner.id)
        )
        if (text) return text
      }
      throw new Error('the file has no nested instance text')
    })()
    editor.updateNode(target.id, { text: 'EDITED-BY-REPRO' } as never)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    expect([...reopened.nodes.values()].some((node) => node.text === 'EDITED-BY-REPRO')).toBe(true)
  })
})
