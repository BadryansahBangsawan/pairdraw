import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

import { createNodePropSelectionState } from '#vue/controls/node-props/helpers'
import { MIXED } from '#vue/controls/node-props/use'

test('a layer whose runs differ shows Mixed where the panel reads it', () => {
  const editor = createEditor()
  const node = editor.graph.createNode('TEXT', editor.state.currentPageId, {
    text: 'Hello world',
    fontFamily: 'Inter',
    fontSize: 16,
    styleRuns: [{ start: 0, length: 5, style: { fontSize: 20 } }] as never
  })
  editor.select([node.id])

  const state = createNodePropSelectionState(editor)
  expect(state.merged('fontSize')).toBe(MIXED)
  expect(state.merged('fontFamily')).toBe('Inter')
})

test('a layer whose runs all match the layer shows the value', () => {
  const editor = createEditor()
  const node = editor.graph.createNode('TEXT', editor.state.currentPageId, {
    text: 'Hello world',
    fontFamily: 'Inter',
    fontSize: 16
  })
  editor.select([node.id])

  expect(createNodePropSelectionState(editor).merged('fontSize')).toBe(16)
})
