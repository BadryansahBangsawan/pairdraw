import { expect, test } from 'bun:test'

import type { CanvasKit } from 'canvaskit-wasm'

import {
  documentSurfaceFor,
  type DocumentSurfaceRenderer
} from '#core/canvas/renderer/document-surface'

test('a context without float targets draws a P3 document on the screen surface', () => {
  const renderer = {
    ck: {} as CanvasKit,
    canRenderWideGamutDocument: false,
    documentColorSpace: 'display-p3',
    presentationColorSpace: 'srgb',
    documentSurface: null,
    surface: {
      width: () => 4,
      height: () => 4,
      makeSurface: () => {
        throw new Error('must not build an unsupported float surface')
      }
    }
  } satisfies DocumentSurfaceRenderer

  expect(documentSurfaceFor(renderer)).toBeNull()
})
