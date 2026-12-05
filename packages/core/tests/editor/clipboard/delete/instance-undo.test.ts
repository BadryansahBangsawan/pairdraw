import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

describe('undoing a delete inside an instance', () => {
  test('leaves the layer following its component again', () => {
    const editor = createEditor()
    const page = editor.state.currentPageId
    const component = editor.graph.createNode('COMPONENT', page, {
      name: 'Button',
      width: 120,
      height: 44
    })
    const mainCaption = editor.graph.createNode('TEXT', component.id, {
      name: 'Caption',
      text: 'Button',
      width: 60,
      height: 20
    })
    const instance = editor.graph.createInstance(component.id, page, { x: 200, y: 0 })
    if (!instance) throw new Error('no instance')
    const caption = editor.graph.getChildren(instance.id)[0]

    editor.select([caption.id])
    editor.deleteSelected()
    editor.undoAction()

    // The delete was undone, so the instance holds no visibility override any more: hiding the
    // caption in the main component hides it in the instance too.
    editor.updateNodeWithUndo(mainCaption.id, { visible: false })
    editor.flushComponentSync()

    expect(editor.graph.getNode(caption.id)?.visible).toBe(false)
  })
})
