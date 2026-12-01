import type { Canvas, CanvasKit, Surface } from 'canvaskit-wasm'

import type { ColorProfile } from '@pairdraw/scene-graph'
import type { RenderColorSpace } from '@pairdraw/scene-graph/color'

import { documentImageInfo } from './colors'

/** A surface in the document's profile the size of the screen's, while the two differ. */
export interface DocumentSurface {
  surface: Surface
  width: number
  height: number
  space: ColorProfile
}

/** The parts of a renderer a document surface needs, without its drawing methods. */
export interface DocumentSurfaceRenderer {
  ck: CanvasKit
  canRenderWideGamutDocument: boolean
  documentColorSpace: RenderColorSpace
  presentationColorSpace: RenderColorSpace
  documentSurface: DocumentSurface | null
  surface: Pick<Surface, 'width' | 'height' | 'makeSurface'>
}

export interface FloatTargetContext {
  drawingBufferStorage?: (format: number, width: number, height: number) => void
  getExtension(name: string): { UNMASKED_RENDERER_WEBGL: number } | null
  getParameter(pname: number): unknown
}

const SOFTWARE_RENDERER = /swiftshader|llvmpipe|softpipe|software|basic render/i

function isSoftwareRenderer(gl: FloatTargetContext): boolean {
  const info = gl.getExtension('WEBGL_debug_renderer_info')
  if (!info) return false
  const renderer = gl.getParameter(info.UNMASKED_RENDERER_WEBGL)
  return typeof renderer === 'string' && SOFTWARE_RENDERER.test(renderer)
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
  const context = gl
  if (
    context.getExtension('EXT_color_buffer_float') == null ||
    context.getExtension('EXT_float_blend') == null
  )
    return false
  return typeof context.drawingBufferStorage === 'function' || !isSoftwareRenderer(context)
}

/**
 * Where the scene is drawn this frame: the screen surface when it is in the document's color space,
 * or a surface in the document's space the size of the screen's, which {@link presentDocumentSurface}
 * then draws onto the screen. Skia blends in the space of the surface it draws on, so a P3 document
 * on an sRGB screen blends in P3, as Figma blends it, and is converted only to be shown. Null when
 * the screen surface serves, or when no such surface can be made.
 */
export function documentSurfaceFor(r: DocumentSurfaceRenderer): Surface | null {
  const space = r.documentColorSpace
  if (space === r.presentationColorSpace) {
    releaseDocumentSurface(r)
    return null
  }
  if (!r.canRenderWideGamutDocument) return null
  const width = r.surface.width()
  const height = r.surface.height()
  const kept = r.documentSurface
  if (kept?.space === space && kept.width === width && kept.height === height) return kept.surface
  releaseDocumentSurface(r)
  const surface = r.surface.makeSurface(documentImageInfo(r.ck, space, width, height))
  r.documentSurface = { surface, width, height, space }
  return surface
}

/** Draws what the document surface holds onto the screen, converted into the screen's space. */
export function presentDocumentSurface(screen: Canvas, surface: Surface): void {
  const image = surface.makeImageSnapshot()
  try {
    screen.drawImage(image, 0, 0)
  } finally {
    image.delete()
  }
}

export function releaseDocumentSurface(r: Pick<DocumentSurfaceRenderer, 'documentSurface'>): void {
  r.documentSurface?.surface.dispose()
  r.documentSurface = null
}
