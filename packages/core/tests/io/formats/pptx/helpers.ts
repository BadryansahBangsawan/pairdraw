import { expect } from 'bun:test'

import { unzipSync } from 'fflate'
import { toUint8Array } from 'js-base64'

import { SceneGraph, type Fill } from '@pairdraw/scene-graph'

// 1x1 transparent PNG: a stub rasterizer output for tests that only read the placement.
const TINY_PNG = toUint8Array(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
)

export const stubRasterize = () => Promise.resolve(TINY_PNG)

export function makeGraph(): SceneGraph {
  return new SceneGraph()
}

export function solidFill(r: number, g: number, b: number, a = 1): Fill {
  return { type: 'SOLID', color: { r, g, b, a }, opacity: 1, visible: true }
}

export function pageId(graph: SceneGraph): string {
  return graph.getPages()[0].id
}

export function makeSlideFrame(graph: SceneGraph, name: string) {
  return graph.createNode('FRAME', pageId(graph), {
    name,
    width: 1280,
    height: 720,
    fills: [solidFill(1, 1, 1)]
  })
}

export function unzipPPTX(data: Uint8Array): Record<string, Uint8Array> {
  return unzipSync(data)
}

export function slideXML(files: Record<string, Uint8Array>, index: number): string {
  const entry = files[`ppt/slides/slide${index}.xml`]
  expect(entry).toBeDefined()
  return new TextDecoder().decode(entry)
}

/** Slide frames in these tests are 1280px wide on a 13.333in slide, so px → in uses that scale. */
export function inches(px: number): number {
  return px / (1280 / 13.333)
}

const EMU_PER_INCH = 914400

export function gradientFill(): Fill {
  return {
    type: 'GRADIENT_LINEAR',
    color: { r: 0, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true,
    gradientStops: [
      { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
      { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
    ]
  }
}

export interface PicBox {
  x: number
  y: number
  width: number
  height: number
  centerX: number
  centerY: number
  rot: number | null
  flipH: boolean
}

export function picBox(xml: string): PicBox {
  const picMatch = xml.match(/<p:pic>[\s\S]*?<\/p:pic>/)
  expect(picMatch).not.toBeNull()
  const pic = picMatch?.[0] ?? ''
  const xfrmMatch = pic.match(
    /<a:xfrm([^>]*)>\s*<a:off x="(-?\d+)" y="(-?\d+)"\/>\s*<a:ext cx="(-?\d+)" cy="(-?\d+)"\/>\s*<\/a:xfrm>/
  )
  expect(xfrmMatch).not.toBeNull()
  const attrs = xfrmMatch?.[1] ?? ''
  const rotMatch = attrs.match(/\srot="(-?\d+)"/)
  const x = Number(xfrmMatch?.[2]) / EMU_PER_INCH
  const y = Number(xfrmMatch?.[3]) / EMU_PER_INCH
  const width = Number(xfrmMatch?.[4]) / EMU_PER_INCH
  const height = Number(xfrmMatch?.[5]) / EMU_PER_INCH
  return {
    x,
    y,
    width,
    height,
    centerX: x + width / 2,
    centerY: y + height / 2,
    rot: rotMatch ? Number(rotMatch[1]) / 60000 : null,
    flipH: /\sflipH="1"/.test(attrs)
  }
}
