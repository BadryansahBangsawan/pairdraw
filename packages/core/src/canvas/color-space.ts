/**
 * GPU capability checks shared by the renderer and the canvas surface. Kept in Core so the
 * document-surface probe and the Vue presentation probe cannot drift apart.
 */

/** A WebGL context's colour-space and renderer capabilities, without the rest of the DOM API. */
export interface ColorSpaceContext {
  drawingBufferColorSpace?: 'srgb' | 'display-p3'
  drawingBufferFormat?: number
  drawingBufferWidth?: number
  drawingBufferHeight?: number
  drawingBufferStorage?: (format: number, width: number, height: number) => void
  RGBA8?: number
  RGBA16F?: number
  getExtension?: (name: string) => {
    UNMASKED_RENDERER_WEBGL?: number
    loseContext?: () => void
  } | null
  getParameter?: (pname: number) => unknown
}

/** A context that can make a float render target; `getExtension` is required here. */
export interface FloatTargetContext extends ColorSpaceContext {
  getExtension: (name: string) => {
    UNMASKED_RENDERER_WEBGL?: number
    loseContext?: () => void
  } | null
}

const UNMASKED_RENDERER_WEBGL = 0x9246

/** Software rasterizers advertise the float extensions but cannot render offscreen float targets. */
const SOFTWARE_RENDERER = /swiftshader|llvmpipe|softpipe|software|basic render/i

export function isHardwareRenderer(renderer: string | null | undefined): boolean {
  if (typeof renderer !== 'string' || renderer.length === 0) return false
  return !SOFTWARE_RENDERER.test(renderer)
}

/** The negative of {@link isHardwareRenderer} when a renderer name is known; unknown is not software. */
export function isSoftwareRenderer(renderer: string | null | undefined): boolean {
  return typeof renderer === 'string' && SOFTWARE_RENDERER.test(renderer)
}

/** The unmasked renderer name a context exposes, or null when the browser withholds it. */
export function rendererName(context: ColorSpaceContext | null | undefined): string | null {
  const info = context?.getExtension?.('WEBGL_debug_renderer_info')
  if (!info || !context?.getParameter) return null
  const renderer = context.getParameter(UNMASKED_RENDERER_WEBGL)
  return typeof renderer === 'string' ? renderer : null
}

/** Whether the context advertises the float colour buffers and blending a P3 target needs. */
export function hasFloatRenderTarget(context: ColorSpaceContext | null | undefined): boolean {
  if (!context?.getExtension) return false
  return (
    context.getExtension('EXT_color_buffer_float') != null &&
    context.getExtension('EXT_float_blend') != null
  )
}

/**
 * Whether a WebGL context can render the RGBA_F16 target CanvasKit makes for a Display-P3
 * document. WebKit Linux is a software renderer without `drawingBufferStorage`; the target there
 * yields a blank frame, so the renderer stays on its sRGB screen surface. Chromium's software
 * renderer can configure the buffer, and a hardware WebKit context has float targets, so both
 * keep the P3 document surface. Software CanvasKit without a GL context renders it on the CPU.
 */
export function supportsFloatRenderTarget(gl: FloatTargetContext | null | undefined): boolean {
  if (!gl) return true
  if (!hasFloatRenderTarget(gl)) return false
  return typeof gl.drawingBufferStorage === 'function' || !isSoftwareRenderer(rendererName(gl))
}
