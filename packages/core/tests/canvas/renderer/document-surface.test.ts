import { expect, test } from 'bun:test'

import type { CanvasKit } from 'canvaskit-wasm'

import {
  documentSurfaceFor,
  supportsFloatRenderTarget,
  type DocumentSurfaceRenderer,
  type FloatTargetContext
} from '#core/canvas/renderer/document-surface'

const UNMASKED_RENDERER_WEBGL = 0x9246

function glWith(
  extensions: string[],
  options: { renderer?: string; storage?: boolean } = {}
): FloatTargetContext {
  return {
    drawingBufferStorage: options.storage ? () => undefined : undefined,
    getExtension: (name: string): { UNMASKED_RENDERER_WEBGL: number } | null => {
      if (name === 'WEBGL_debug_renderer_info') {
        return options.renderer ? { UNMASKED_RENDERER_WEBGL } : null
      }
      return extensions.includes(name) ? { UNMASKED_RENDERER_WEBGL } : null
    },
    getParameter: () => options.renderer
  }
}

const FLOAT_TARGETS = ['EXT_color_buffer_float', 'EXT_float_blend']

test('a P3 document surface needs float colour buffers and blending', () => {
  expect(supportsFloatRenderTarget(null)).toBe(true)
  expect(supportsFloatRenderTarget(glWith([]))).toBe(false)
  expect(supportsFloatRenderTarget(glWith(['EXT_color_buffer_float']))).toBe(false)
  expect(supportsFloatRenderTarget(glWith(['EXT_float_blend']))).toBe(false)
  expect(supportsFloatRenderTarget(glWith(FLOAT_TARGETS))).toBe(true)
})

test('a software WebKit context without a configurable buffer stays on sRGB', () => {
  expect(supportsFloatRenderTarget(glWith(FLOAT_TARGETS, { renderer: 'llvmpipe (LLVM 17)' }))).toBe(
    false
  )
})

test('a software Chromium context with drawingBufferStorage keeps the P3 surface', () => {
  expect(
    supportsFloatRenderTarget(glWith(FLOAT_TARGETS, { renderer: 'SwiftShader', storage: true }))
  ).toBe(true)
})

test('a hardware WebKit context keeps the P3 surface', () => {
  expect(supportsFloatRenderTarget(glWith(FLOAT_TARGETS, { renderer: 'Apple GPU' }))).toBe(true)
})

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
