import { expect, test, useEditorSetupWithClear } from '#tests/e2e/fixtures'

test.use({ viewport: { width: 1000, height: 620 } })

const editor = useEditorSetupWithClear('/?test&no-chrome&no-rulers')

test('image fill placement: fill and tile turn, a crop without a transform does not', async () => {
  await editor.page.evaluate(async () => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const fixture = document.createElement('canvas')
    fixture.width = 512
    fixture.height = 256
    const context = fixture.getContext('2d')
    if (!context) throw new Error('Image fixture canvas unavailable')
    for (const [index, color] of ['#ef4444', '#3b82f6', '#14b8a6', '#facc15'].entries()) {
      context.fillStyle = color
      context.fillRect((index % 2) * 256, Math.floor(index / 2) * 128, 256, 128)
    }
    const blob = await new Promise<Blob>((resolve, reject) => {
      fixture.toBlob(
        (value) => (value ? resolve(value) : reject(new Error('encode failed'))),
        'image/png'
      )
    })
    const hash = store.storeImage(new Uint8Array(await blob.arrayBuffer()))
    const pageId = store.state.currentPageId
    const board = store.graph.createNode('FRAME', pageId, {
      name: 'Image placement board',
      x: 0,
      y: 0,
      width: 900,
      height: 420,
      fills: [{ type: 'SOLID', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true }]
    })
    const paint = (overrides: Record<string, unknown>) => ({
      type: 'IMAGE' as const,
      color: { r: 0, g: 0, b: 0, a: 1 },
      imageHash: hash,
      opacity: 1,
      visible: true,
      blendMode: 'NORMAL' as const,
      ...overrides
    })
    const cases = [
      ['Fill, turned a quarter', { imageScaleMode: 'FILL', imageRotation: 90 }],
      ['Tile at half scale, turned', { imageScaleMode: 'TILE', scale: 0.5, imageRotation: 90 }],
      ['Crop with no transform ignores rotation', { imageScaleMode: 'CROP', imageRotation: 90 }]
    ] as const
    for (const [index, [name, overrides]] of cases.entries()) {
      store.graph.createNode('RECTANGLE', board.id, {
        name,
        x: 60 + index * 290,
        y: 80,
        width: 240,
        height: 140,
        fills: [paint(overrides)]
      })
    }
    store.clearSelection()
    store.zoomToFit()
    store.requestRender()
  })
  await editor.canvas.waitForRender()
  editor.canvas.assertNoErrors()
  expect(await editor.canvas.screenshotCanvasRegion()).toMatchSnapshot('image-fill-placement.png')
})
