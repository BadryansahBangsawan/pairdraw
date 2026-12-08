import { sha1 } from '@noble/hashes/legacy.js'
import { bytesToHex } from '@noble/hashes/utils.js'
import { imageSize as readImageHeader } from 'image-size'

import Matrix from './matrix'
import type { Matrix as MatrixType, Size } from './primitives'
import type { Fill, SceneNode } from './types'

/**
 * The name an image's bytes are stored under: the hex SHA-1 of the bytes, as Figma names images,
 * so `.fig` files and the Figma clipboard can carry the name as it is. Documents saved before may
 * hold images under other names; anything that hands images to Figma still checks.
 */
export function computeImageHash(data: Uint8Array): string {
  return bytesToHex(sha1(data))
}

/**
 * Maps `img`'s pixels onto `node` as `fill` places them. `size` is the image's own size when `img`
 * is a downscaled preview, so a tile keeps its size. A crop places the image by its transform;
 * Fill, Fit and Tile ignore it, as Figma does, and turn the image by `imageRotation` first.
 */
export function makeImageFillLocalMatrix(
  fill: Fill,
  node: SceneNode,
  imgW: number,
  imgH: number,
  size: { width: number; height: number } = { width: imgW, height: imgH }
) {
  const scaleMode = fill.imageScaleMode ?? 'FILL'
  if (scaleMode === 'CROP') {
    // Figma turns the crop by its transform alone: `rotation` is automatic for a crop, so an
    // unset transform stretches the image to the layer however the paint's rotation reads.
    const t = fill.imageTransform
    const inverse = t && Matrix.invert([t.m00, t.m01, t.m02, t.m10, t.m11, t.m12, 0, 0, 1])
    if (inverse)
      return Matrix.multiply(
        Matrix.scaled(node.width, node.height),
        inverse,
        Matrix.scaled(1 / imgW, 1 / imgH)
      )
    return Matrix.scaled(node.width / imgW, node.height / imgH)
  }

  const radians = ((fill.imageRotation ?? 0) * Math.PI) / 180
  const cos = Math.abs(Math.cos(radians))
  const sin = Math.abs(Math.sin(radians))
  const turnedW = size.width * cos + size.height * sin
  const turnedH = size.width * sin + size.height * cos
  const turned = Matrix.multiply(
    Matrix.translated(turnedW / 2, turnedH / 2),
    Matrix.rotated(radians),
    Matrix.translated(-size.width / 2, -size.height / 2),
    Matrix.scaled(size.width / imgW, size.height / imgH)
  )
  if (scaleMode === 'TILE') {
    const scale = fill.scale && fill.scale > 0 ? fill.scale : 1
    return Matrix.multiply(Matrix.scaled(scale, scale), turned)
  }
  const fit = scaleMode === 'FIT'
  const scale = (fit ? Math.min : Math.max)(node.width / turnedW, node.height / turnedH)
  return Matrix.multiply(
    Matrix.translated((node.width - turnedW * scale) / 2, (node.height - turnedH * scale) / 2),
    Matrix.scaled(scale, scale),
    turned
  )
}

/** An image fill that CSS draws as a background: its data URL and how it repeats. */
export interface ImagePlacement {
  url: string
  mode: 'CROP' | 'TILE'
}

export type ImageMimeType = 'image/png' | 'image/jpeg' | 'image/gif' | 'image/webp' | 'image/avif'

/** The image types documents store, by the name `image-size` gives each format. */
const IMAGE_MIME_TYPES: Partial<Record<string, ImageMimeType>> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  gif: 'image/gif',
  webp: 'image/webp'
}

/** The raster types a dropped or pasted file can be imported as an image fill from. */
export const IMPORTABLE_RASTER_TYPES: ReadonlySet<string> = new Set([
  'image/png',
  'image/jpeg',
  'image/webp',
  'image/gif',
  'image/avif'
])

/** Whether a file is an SVG image, which some systems report without a media type. */
export function isSVGFile(file: { name: string; type: string }): boolean {
  return (
    file.type === 'image/svg+xml' || (file.type === '' && file.name.toLowerCase().endsWith('.svg'))
  )
}

export interface ImageHeader extends Size {
  type: ImageMimeType
}

/**
 * The type and size of a PNG, JPEG, GIF, or WebP, read from its header by `image-size`, as shown
 * after its EXIF orientation; null for bytes it cannot read and for other formats.
 */
export function imageHeader(data: Uint8Array): ImageHeader | null {
  let header: ReturnType<typeof readImageHeader>
  try {
    header = readImageHeader(data)
  } catch {
    return null
  }
  const type = header.type === undefined ? undefined : IMAGE_MIME_TYPES[header.type]
  if (!type) return null
  // EXIF orientations 5 to 8 turn the stored pixels a quarter turn, and decoders draw them so.
  const turned = header.orientation !== undefined && header.orientation >= 5
  return turned
    ? { type, width: header.height, height: header.width }
    : { type, width: header.width, height: header.height }
}

/** A four-character ISO media brand at `start`, or an empty string when the bytes are short. */
function isoBrand(data: Uint8Array, start: number): string {
  if (start + 4 > data.length) return ''
  return String.fromCharCode(
    data[start] ?? 0,
    data[start + 1] ?? 0,
    data[start + 2] ?? 0,
    data[start + 3] ?? 0
  )
}

/** Whether bytes are an AVIF image, whose `ftyp` box names the brand or lists it as compatible. */
function isAVIF(data: Uint8Array): boolean {
  if (isoBrand(data, 4) !== 'ftyp') return false
  const size = ((data[0] << 24) | (data[1] << 16) | (data[2] << 8) | data[3]) >>> 0
  const isAvif = (brand: string) => brand === 'avif' || brand === 'avis'
  if (isAvif(isoBrand(data, 8))) return true
  const end = Math.min(size >= 16 ? size : data.length, data.length)
  // The major brand is followed by a minor version, then the compatible brands.
  for (let start = 16; start + 4 <= end; start += 4) if (isAvif(isoBrand(data, start))) return true
  return false
}

/**
 * The media type of encoded image bytes, read from their header, for writing them out as a data
 * URL or file. AVIF is read from its ISO media brand, which `image-size` does not decode. Bytes it
 * cannot read are reported as PNG, as image fills began.
 */
export function imageMimeType(data: Uint8Array): ImageMimeType {
  return imageHeader(data)?.type ?? (isAVIF(data) ? 'image/avif' : 'image/png')
}

/** An image's size in pixels, read from its header; null for bytes it cannot read. */
export function imageSize(data: Uint8Array): Size | null {
  const header = imageHeader(data)
  return header && { width: header.width, height: header.height }
}

/**
 * The crop that shows an image as Fill does: scaled to cover a `width` × `height` layer and
 * centred. Figma starts a crop from it, as the image-space window a crop's transform holds.
 */
export function coverImageTransform(
  width: number,
  height: number,
  imageWidth: number,
  imageHeight: number
): MatrixType {
  const scale = Math.max(width / imageWidth, height / imageHeight)
  const m00 = width / scale / imageWidth
  const m11 = height / scale / imageHeight
  return { m00, m01: 0, m02: (1 - m00) / 2, m10: 0, m11, m12: (1 - m11) / 2 }
}
