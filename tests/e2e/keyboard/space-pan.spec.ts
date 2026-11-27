import { expect, test, useEditorSetupWithClear } from '#tests/e2e/fixtures'
import { getPageChildren } from '#tests/helpers/store'
import { toolbarToolTestId } from '#tests/helpers/test-ids'

const editor = useEditorSetupWithClear()

function view() {
  return editor.page.evaluate(() => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    return { panX: store.state.panX, panY: store.state.panY, tool: store.state.activeTool }
  })
}

async function center() {
  const box = await editor.canvas.canvas.boundingBox()
  if (!box) throw new Error('Canvas has no bounding box — is it visible?')
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

async function spaceDrag() {
  const at = await center()
  await editor.page.mouse.move(at.x, at.y)
  await editor.page.keyboard.down('Space')
  await editor.page.mouse.down()
  await editor.page.mouse.move(at.x + 80, at.y + 50, { steps: 6 })
  await editor.page.mouse.up()
  await editor.page.keyboard.up('Space')
  await editor.canvas.waitForRender()
}

test('Space pans after a tool button was clicked, as a pointer user leaves it focused', async () => {
  await editor.canvas.setView({ panX: 0, panY: 0, zoom: 1 })
  const layers = (await getPageChildren(editor.page)).length

  await editor.page.getByTestId(toolbarToolTestId('RECTANGLE')).click()
  await expect(editor.page.getByTestId(toolbarToolTestId('RECTANGLE'))).toBeFocused()

  await spaceDrag()
  const after = await view()
  expect(after.panX).toBeCloseTo(80, 0)
  expect(after.panY).toBeCloseTo(50, 0)
  // Space pans instead of drawing with the rectangle tool that is still active.
  expect((await getPageChildren(editor.page)).length).toBe(layers)
  expect(after.tool).toBe('RECTANGLE')
})

test('Space pans after a panel button was clicked', async () => {
  await editor.canvas.setView({ panX: 0, panY: 0, zoom: 1 })
  await editor.canvas.drawRect(200, 200, 120, 80)
  await editor.page.getByRole('button', { name: 'Add fill' }).click()
  await expect(editor.page.getByRole('button', { name: 'Add fill' })).toBeFocused()

  await spaceDrag()
  const after = await view()
  expect(after.panX).toBeCloseTo(80, 0)
  expect(after.panY).toBeCloseTo(50, 0)
})

test('a button reached by keyboard still activates on Space', async () => {
  await editor.page.getByTestId(toolbarToolTestId('RECTANGLE')).focus()
  await editor.page.keyboard.press('Space')
  await expect.poll(async () => (await view()).tool).toBe('RECTANGLE')
})

test('Space activates a button that code focused after the click', async () => {
  await editor.canvas.setView({ panX: 0, panY: 0, zoom: 1 })
  await editor.page.getByTestId(toolbarToolTestId('RECTANGLE')).click()
  // A dialog's OK button or a menu's roving focus moves focus by code, not by the pointer.
  await editor.page.getByTestId(toolbarToolTestId('FRAME')).focus()
  const before = await view()

  await editor.page.keyboard.press('Space')
  await expect.poll(async () => (await view()).tool).toBe('FRAME')
  const after = await view()
  expect(after.panX).toBe(before.panX)
  expect(after.panY).toBe(before.panY)
})
