import { readFileSync } from 'node:fs'

import { expect, test, useEditorSetupWithClear } from '#tests/e2e/fixtures'
import { testPath } from '#tests/helpers/paths'

const editor = useEditorSetupWithClear('/?test')

/** Dispatches the paste a browser fires for Cmd/Ctrl+V with this clipboard content. */
function paste(text: string) {
  return editor.page.evaluate((text) => {
    const data = new DataTransfer()
    data.setData('text/plain', text)
    window.dispatchEvent(
      new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true })
    )
  }, text)
}

function topLevelLayers() {
  return editor.page.evaluate(() => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    return store.graph.getChildren(store.state.currentPageId).map((node) => ({
      id: node.id,
      name: node.name,
      type: node.type,
      width: node.width,
      height: node.height,
      text: node.type === 'TEXT' ? node.text : null
    }))
  })
}

function fixture(name: string): string {
  return readFileSync(testPath('fixtures', 'paste-code', name), 'utf8')
}

test('pastes a React component with Tailwind classes as editable layers', async () => {
  await paste(fixture('paper-tailwind.tsx'))

  await expect
    .poll(topLevelLayers)
    .toContainEqual(expect.objectContaining({ type: 'FRAME', width: 1024, height: 640 }))

  // The fixture's root div is the frame; the heading is a descendant, not a top-level layer.
  const pastedHeading = await editor.page.evaluate(() => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const holds = (id: string): boolean =>
      store.graph
        .getChildren(id)
        .some(
          (node) =>
            (node.type === 'TEXT' && node.text === 'Design that ships as code') || holds(node.id)
        )
    return holds(store.state.currentPageId)
  })
  expect(pastedHeading).toBe(true)
  // One undo step for the whole paste.
  await editor.page.keyboard.press('ControlOrMeta+z')
  await expect.poll(topLevelLayers).toHaveLength(0)
})

test('keeps prose as a text layer rather than reading it as code', async () => {
  await paste(fixture('negative-prose.txt'))

  const layers = await topLevelLayers()
  expect(layers).toHaveLength(1)
  expect(layers[0]?.type).toBe('TEXT')
  expect(layers[0]?.text).toContain('Meeting notes')
})

test('pastes inline styled React without a stylesheet', async () => {
  await paste(fixture('paper-react-css.tsx'))

  await expect
    .poll(topLevelLayers)
    .toContainEqual(expect.objectContaining({ type: 'FRAME', width: 1024, height: 640 }))
})
