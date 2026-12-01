import { expect, test } from 'bun:test'

import {
  hasFloatRenderTarget,
  isHardwareRenderer,
  isSoftwareRenderer,
  rendererName,
  supportsFloatRenderTarget,
  type FloatTargetContext
} from '#core/canvas'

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
  expect(hasFloatRenderTarget(glWith(FLOAT_TARGETS))).toBe(true)
  expect(hasFloatRenderTarget(glWith([]))).toBe(false)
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

test('renderer names tell software rasterizers from hardware', () => {
  expect(isHardwareRenderer('ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device))')).toBe(false)
  expect(isHardwareRenderer('Mesa/X.org, llvmpipe (LLVM 15.0.7, 256 bits)')).toBe(false)
  expect(isHardwareRenderer('Microsoft Basic Render Driver')).toBe(false)
  expect(isHardwareRenderer('ANGLE (Apple, ANGLE Metal Renderer: Apple M5)')).toBe(true)
  expect(isHardwareRenderer('Adreno (TM) 740')).toBe(true)
  expect(isHardwareRenderer(null)).toBe(false)
  expect(isHardwareRenderer('')).toBe(false)
  expect(isSoftwareRenderer('llvmpipe')).toBe(true)
  expect(isSoftwareRenderer('Apple GPU')).toBe(false)
  expect(isSoftwareRenderer(null)).toBe(false)
})

test('rendererName reads the unmasked name when the browser exposes it', () => {
  expect(rendererName(glWith(FLOAT_TARGETS, { renderer: 'Apple GPU' }))).toBe('Apple GPU')
  expect(rendererName(glWith(FLOAT_TARGETS))).toBe(null)
})
