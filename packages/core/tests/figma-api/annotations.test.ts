import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { FigmaAPI } from '@pairdraw/core/figma-api'

function setup() {
  const editor = createEditor()
  const figma = new FigmaAPI(editor.graph)
  const frame = figma.createFrame()
  frame.name = 'Card'
  const left = figma.createRectangle()
  const right = figma.createRectangle()
  left.x = 0
  right.x = 100
  return { editor, figma, frame, left, right }
}

test('annotations read and write through the node proxy', () => {
  const { frame } = setup()
  const category = frame.annotations
  frame.annotations = [
    { label: 'Press me', labelMarkdown: '**Press** me', properties: [{ type: 'width' }] }
  ]
  expect(category).toEqual([])
  expect(frame.annotations).toEqual([
    { label: 'Press me', labelMarkdown: '**Press** me', properties: [{ type: 'width' }] }
  ])
})

test('annotation categories behave like Figma live objects', async () => {
  const { editor, figma } = setup()
  const added = await figma.annotations.addAnnotationCategoryAsync({
    label: 'Handoff',
    color: 'violet'
  })
  expect(added).toMatchObject({ label: 'Handoff', color: 'violet', isPreset: false })
  expect(await figma.annotations.getAnnotationCategoriesAsync()).toHaveLength(1)
  added.setLabel('Handoff notes')
  expect((await figma.annotations.getAnnotationCategoryByIdAsync(added.id))?.label).toBe(
    'Handoff notes'
  )
  added.remove()
  expect(await figma.annotations.getAnnotationCategoriesAsync()).toEqual([])
})

test('page measurements add, edit, read for a node, and delete', () => {
  const { editor, figma, left, right } = setup()
  const page = figma.currentPage
  const measurement = page.addMeasurement(
    { node: left, side: 'RIGHT' },
    { node: right, side: 'LEFT' },
    { offset: { type: 'OUTER', fixed: 12 }, freeText: 'gap' }
  )
  expect(page.getMeasurements()).toHaveLength(1)
  expect(page.getMeasurementsForNode(right)).toHaveLength(1)
  expect(measurement.offset).toEqual({ type: 'OUTER', fixed: 12 })
  expect(measurement.freeText).toBe('gap')

  const edited = page.editMeasurement(measurement.id, {
    offset: { type: 'INNER', relative: 0.5 },
    freeText: 'tight'
  })
  expect(edited.offset).toEqual({ type: 'INNER', relative: 0.5 })
  expect(edited.freeText).toBe('tight')
  expect(page.getMeasurements()[0].offset).toEqual({ type: 'INNER', relative: 0.5 })

  expect(() =>
    page.addMeasurement({ node: left, side: 'RIGHT' }, { node: right, side: 'TOP' })
  ).toThrow(/same axis/)

  page.deleteMeasurement(measurement.id)
  expect(page.getMeasurements()).toEqual([])
})
