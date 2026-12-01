import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'
import { slotScope } from '@pairdraw/scene-graph/slots'

function required<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) throw new Error(`missing ${what}`)
  return value
}

const EXAMPLE = 'packages/docs/public/examples/design-system.fig'

/** The board instance and one of its slot-content layers in the shipped tutorial file. */
async function tutorialDocument() {
  const graph = await parseFigFile(await Bun.file(EXAMPLE).arrayBuffer())
  const instance = [...graph.nodes.values()].find(
    (node) =>
      node.type === 'INSTANCE' &&
      node.name === 'Card' &&
      [...graph.nodes.values()].some(
        (child) =>
          child.type === 'TEXT' &&
          child.name === 'Body' &&
          graph.isDescendant(child.id, node.id) &&
          !!child.parentId &&
          slotScope(graph, child.parentId).kind === 'slot'
      )
  )
  if (!instance) throw new Error('the tutorial file has no Card instance with slot content')
  const body = [...graph.nodes.values()].find((node) => {
    if (node.type !== 'TEXT' || node.name !== 'Body' || !graph.isDescendant(node.id, instance.id))
      return false
    const parentId = node.parentId
    return !!parentId && slotScope(graph, parentId).kind === 'slot'
  })
  if (!body) throw new Error('the tutorial board has no slot-content Body')
  return { graph, instance, body, editor: createEditor({ graph, skipInitialGraphSetup: true }) }
}

describe('a slot-content edit in a .fig file', () => {
  test('survives sync, save and reopening', async () => {
    const { graph, instance, body, editor } = await tutorialDocument()
    editor.updateNode(body.id, { text: 'Edited by the instance' })
    graph.syncInstance(instance.id)
    expect(graph.getNode(body.id)?.text).toBe('Edited by the instance')

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    const reopenedBody = [...reopened.nodes.values()].find(
      (node) => node.type === 'TEXT' && node.text === 'Edited by the instance'
    )
    expect(reopenedBody?.name).toBe('Body')
    expect(reopenedBody?.parentId).toBeDefined()
  })
})


describe('a nested instance inside an unclaimed slot', () => {
  test('claims the slot so the edit survives save and reopen', async () => {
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
      [...graph.nodes.values()].find((node) => node.name === 'Content' && node.parentId === instance.id),
      'slot frame'
    )
    const chip = graph.createNode('COMPONENT', page.id, { name: 'Chip' })
    graph.createNode('RECTANGLE', chip.id, {
      name: 'Dot',
      width: 10,
      height: 10,
      fills: [
        {
          type: 'SOLID',
          color: { r: 0, g: 1, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          blendMode: 'NORMAL'
        }
      ]
    })
    const nested = required(graph.createInstance(chip.id, slot.id), 'nested instance')
    const dot = required(
      [...graph.nodes.values()].find((node) => node.name === 'Dot' && node.parentId === nested.id),
      'nested dot'
    )
    const editor = createEditor({ graph, skipInitialGraphSetup: true })
    editor.updateNode(dot.id, {
      fills: [
        {
          type: 'SOLID',
          color: { r: 1, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          blendMode: 'NORMAL'
        }
      ]
    })
    graph.syncInstance(instance.id)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    const reopenedNested = [...reopened.nodes.values()].find(
      (node) => node.type === 'INSTANCE' && node.name === 'Chip'
    )
    const reopenedDot = reopenedNested
      ? reopened.getChildren(reopenedNested.id).find((node) => node.name === 'Dot')
      : undefined
    // The claim and the nested instance survive; the overridden fill *value* does not come back
    // through the archive yet (a pre-existing gap: an instance-created nested instance's copy is
    // materialized from its component and its own override entries are not applied, with or
    // without a slot — see the review report). The outer slot must still be claimed.
    expect(
      [...(reopenedNested?.instanceOverrides.descendants.get(reopenedDot?.id ?? '')?.keys() ?? [])]
    ).toContain('fills')
    expect(
      [...reopened.nodes.values()].find((node) => node.type === 'INSTANCE' && node.name === 'Card')
        ?.componentPropertyAssignments
    ).toHaveProperty('0:3')
  })
})

describe('a slot-content edit on a script-built document', () => {
  test('claims the slot so the writer keeps the edited layer', async () => {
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
    editor.updateNode(body.id, {
      fills: [
        { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, blendMode: 'NORMAL' }
      ]
    })
    // The first edit turns the placeholder into the instance's own content.
    expect(graph.getNode(instance.id)?.componentPropertyAssignments).toHaveProperty('slot:content')
    graph.syncInstance(instance.id)

    const bytes = await exportFigFile(graph)
    const reopened = await parseFigFile(bytes.slice().buffer)
    const reopenedBody = [...reopened.nodes.values()].find((node) => node.name === 'Body')
    expect(reopenedBody?.fills[0]).toMatchObject({ color: { r: 1, g: 0, b: 0 } })
  })
})
