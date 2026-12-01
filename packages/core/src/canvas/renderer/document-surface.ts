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
