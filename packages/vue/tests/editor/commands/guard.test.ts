import { describe, expect, test } from 'bun:test'

import { computed, createApp } from 'vue'

import { createDefaultEditorState, createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'
import { InstanceGuardError } from '@pairdraw/scene-graph/slots'
import {
  clearCommandRefusal,
  commandRefusal,
  createEditorCommandActions,
  type EditorCommand,
  type EditorCommandId
} from '@pairdraw/vue/editor/commands'
import { EDITOR_KEY } from '@pairdraw/vue/editor/context'

import { useEditorCommands } from '#vue/editor/commands/use'

/** A card component with two rectangles; its instance holds them as locked copies. */
function lockedInstance() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const editor = createEditor({ graph, state: createDefaultEditorState(page.id) })
  const component = graph.createNode('COMPONENT', page.id, { width: 100, height: 100 })
  graph.createNode('RECTANGLE', component.id, { width: 30, height: 30 })
  graph.createNode('RECTANGLE', component.id, { width: 30, height: 30, x: 40 })
  const instance = graph.createInstance(component.id, page.id)
  if (!instance) throw new Error('missing instance')
  const copies = graph.getChildren(instance.id).map((node) => node.id)
  editor.select(copies)
  const app = createApp({ render: () => null })
  app.provide(EDITOR_KEY, editor)
  const commands = app.runWithContext(() => useEditorCommands())
  return { graph, editor, instance, copies, commands }
}

const GATED: EditorCommandId[] = [
  'selection.group',
  'selection.createComponent',
  'selection.duplicate',
  'selection.flatten',
  'selection.booleanUnion',
  'selection.booleanExclude'
]

describe('structure commands on a locked instance selection', () => {
  test.each(GATED)('%s is disabled and running it changes nothing', (id) => {
    const { graph, editor, instance, copies, commands } = lockedInstance()
    const before = [...graph.nodes.keys()]
    const command = commands.getCommand(id)
    expect(command.enabled.value).toBe(false)
    expect(() => commands.runCommand(id)).not.toThrow()
    expect(commands.runCommand(id)).toBeUndefined()
    expect([...graph.nodes.keys()]).toEqual(before)
    expect(graph.getNode(instance.id)?.childIds).toEqual(copies)
    expect(editor.undo.canUndo).toBe(false)
  })

  test('ungroup of a locked group is disabled too', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const editor = createEditor({ graph, state: createDefaultEditorState(page.id) })
    const component = graph.createNode('COMPONENT', page.id, { width: 100, height: 100 })
    const group = graph.createNode('GROUP', component.id, { name: 'Pair', width: 40, height: 40 })
    graph.createNode('RECTANGLE', group.id, { width: 20, height: 20 })
    graph.createNode('RECTANGLE', group.id, { width: 20, height: 20, x: 20 })
    const instance = graph.createInstance(component.id, page.id)
    if (!instance) throw new Error('missing instance')
    editor.select([graph.getChildren(instance.id)[0].id])
    const app = createApp({ render: () => null })
    app.provide(EDITOR_KEY, editor)
    const commands = app.runWithContext(() => useEditorCommands())
    expect(commands.getCommand('selection.ungroup').enabled.value).toBe(false)
  })
})

describe('a guard refusing at run time', () => {
  test('is caught, recorded, and never thrown', () => {
    const refusal = 'in flatten: Cannot move node. New parent is an instance or is inside of an instance.'
    const command: EditorCommand = {
      id: 'selection.flatten',
      label: 'Flatten',
      enabled: computed(() => true),
      run: () => {
        throw new InstanceGuardError('flatten', refusal)
      }
    }
    const commands = createEditorCommandActions({
      'selection.flatten': command
    } as Record<EditorCommandId, EditorCommand>)
    expect(() => commands.runCommand('selection.flatten')).not.toThrow()
    expect(commandRefusal.get()?.reason).toContain('Cannot move node')
    expect(commandRefusal.get()?.reason).toContain(refusal)
  })

  test('does not turn an unrelated error into a refusal', () => {
    clearCommandRefusal()
    const command: EditorCommand = {
      id: 'selection.flatten',
      label: 'Flatten',
      enabled: computed(() => true),
      run: () => {
        throw new TypeError('boom')
      }
    }
    const commands = createEditorCommandActions({
      'selection.flatten': command
    } as Record<EditorCommandId, EditorCommand>)
    expect(() => commands.runCommand('selection.flatten')).toThrow(TypeError)
    expect(commandRefusal.get()).toBeNull()
  })
})

describe('a mixed selection with one locked member', () => {
  test('refuses the command regardless of selection order', () => {
    for (const order of ['loose-first', 'locked-first'] as const) {
      const graph = new SceneGraph()
      const page = graph.getPages()[0]
      const editor = createEditor({ graph, state: createDefaultEditorState(page.id) })
      const component = graph.createNode('COMPONENT', page.id, { width: 100, height: 100 })
      graph.createNode('RECTANGLE', component.id, { width: 30, height: 30 })
      const instance = graph.createInstance(component.id, page.id)
      if (!instance) throw new Error('missing instance')
      const copy = graph.getChildren(instance.id)[0]
      const loose = graph.createNode('RECTANGLE', page.id, { width: 30, height: 30 })
      editor.select(
        order === 'loose-first' ? [loose.id, copy.id] : [copy.id, loose.id]
      )
      const app = createApp({ render: () => null })
      app.provide(EDITOR_KEY, editor)
      const commands = app.runWithContext(() => useEditorCommands())
      expect(commands.getCommand('selection.group').enabled.value).toBe(false)
      expect(commands.getCommand('selection.flatten').enabled.value).toBe(false)
      expect(commands.getCommand('selection.booleanUnion').enabled.value).toBe(false)
    }
  })
})
