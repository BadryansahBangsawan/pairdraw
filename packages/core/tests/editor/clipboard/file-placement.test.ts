import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

function svgFile(name = 'mark.svg', width = 40, height = 20) {
  return new File(
    [
      `<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><rect width="${width}" height="${height}" fill="#f00"/></svg>`
    ],
    name,
    { type: 'image/svg+xml' }
  )
}

/** A PNG signature and the IHDR of a 4000 × 3000 image, with no pixel data after it. */
function truncatedPNG() {
  return new Uint8Array([
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x0f, 0xa0, 0x00, 0x00, 0x0b, 0xb8, 0x08, 0x02, 0x00, 0x00, 0x00
  ])
}

/** Runs `run` with `decode` as the browser's `createImageBitmap`, which Bun does not have. */
async function withImageDecoder(
  decode: (source: ImageBitmapSource) => Promise<ImageBitmap>,
  run: () => Promise<void>
) {
  Object.defineProperty(globalThis, 'createImageBitmap', {
    value: decode,
    configurable: true,
    writable: true
  })
  try {
    await run()
  } finally {
    Reflect.deleteProperty(globalThis, 'createImageBitmap')
  }
}

describe('dropped file placement', () => {
  test('places files in order with one selection and undo entry', async () => {
    const editor = createEditor()

    await editor.placeFiles([svgFile(), svgFile('symbol.svg', 20, 10)], 200, 100)

    const roots = editor.graph.getChildren(editor.state.currentPageId)
    expect(roots.map((node) => node.name)).toEqual(['mark', 'symbol'])
    expect(roots.map((node) => node.x)).toEqual([160, 220])
    expect([...editor.state.selectedIds]).toEqual(roots.map((node) => node.id))
    expect(editor.undo.undoLabel).toBe('Place files')

    editor.undoAction()
    expect(editor.graph.getChildren(editor.state.currentPageId)).toHaveLength(0)
    expect(editor.state.selectedIds.size).toBe(0)

    editor.redoAction()
    expect(editor.graph.getChildren(editor.state.currentPageId)).toHaveLength(2)
    expect(editor.state.selectedIds.size).toBe(2)
  })

  test('reads every file before mutating the graph', async () => {
    const editor = createEditor()
    const unreadable = {
      name: 'broken.svg',
      type: 'image/svg+xml',
      text: () => Promise.reject(new Error('read failed'))
    } as File

    await expect(editor.placeFiles([svgFile(), unreadable], 200, 100)).rejects.toThrow(
      'read failed'
    )
    expect(editor.graph.getChildren(editor.state.currentPageId)).toHaveLength(0)
    expect(editor.undo.canUndo).toBe(false)
  })

  test('accepts an SVG filename when the drag source omits its MIME type', async () => {
    const editor = createEditor()
    const file = new File(
      ['<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="5"/></svg>'],
      'fallback.SVG'
    )

    await editor.placeFiles([file], 50, 50)

    const frame = editor.graph.getChildren(editor.state.currentPageId)[0]
    expect(frame.name).toBe('fallback')
    expect(frame.type).toBe('FRAME')
  })

  test('reads PNG dimensions from the header without decoding pixels through CanvasKit', async () => {
    // The browser decodes off the main thread; this one takes every image.
    const decoded: Blob[] = []
    const editor = createEditor()
    const file = new File([truncatedPNG()], 'photo.png', { type: 'image/png' })

    await withImageDecoder(
      (source) => {
        if (source instanceof Blob) decoded.push(source)
        return Promise.resolve({ width: 1, height: 1, close: () => undefined } as ImageBitmap)
      },
      () => editor.placeFiles([file], 100, 100)
    )

    expect(decoded.map((blob) => blob.type)).toEqual(['image/png'])
    const placed = editor.graph.getChildren(editor.state.currentPageId)
    expect(placed).toHaveLength(1)
    expect(placed[0]).toMatchObject({ name: 'photo', type: 'RECTANGLE', width: 4000, height: 3000 })
  })

  test('does not place an image whose header reads but whose pixels do not decode', async () => {
    const editor = createEditor()
    const file = new File([truncatedPNG()], 'broken.png', { type: 'image/png' })

    expect(await editor.placeFiles([file], 100, 100)).toBeUndefined()

    expect(editor.graph.getChildren(editor.state.currentPageId)).toHaveLength(0)
    expect(editor.graph.images.size).toBe(0)
    expect(editor.undo.canUndo).toBe(false)
  })

  test('does not place an image the browser fails to decode', async () => {
    const editor = createEditor()
    const file = new File([truncatedPNG()], 'broken.png', { type: 'image/png' })

    await withImageDecoder(
      () =>
        Promise.reject(
          new DOMException('The source image could not be decoded.', 'InvalidStateError')
        ),
      () => editor.placeFiles([file], 100, 100)
    )

    expect(editor.graph.getChildren(editor.state.currentPageId)).toHaveLength(0)
    expect(editor.undo.canUndo).toBe(false)
  })

  test('does not re-layout unrelated auto-layout frames on the page when placing a file', async () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const unrelated = editor.graph.createNode('FRAME', pageId, {
      name: 'Unrelated',
      layoutMode: 'VERTICAL',
      paddingTop: 10,
      width: 200,
      height: 100
    })
    const unrelatedChild = editor.graph.createNode('RECTANGLE', unrelated.id, {
      width: 40,
      height: 40
    })

    const updated = new Set<string>()
    const unsub = editor.graph.observeNodeChanges({
      created: () => undefined,
      before: (node) => updated.add(node.id)
    })
    try {
      await editor.placeFiles([svgFile()], 200, 100)
    } finally {
      unsub()
    }

    expect(updated.has(unrelated.id)).toBe(false)
    expect(updated.has(unrelatedChild.id)).toBe(false)
  })
})
