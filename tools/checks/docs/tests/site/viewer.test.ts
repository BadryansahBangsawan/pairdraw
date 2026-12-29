import { describe, expect, test } from 'bun:test'
import { readFile } from 'node:fs/promises'

import { around, boundsOf, fit, holds, reveal, zoomAt } from '#docs/viewer/camera'
import { MAX_BYTES, kindOf, sizeName } from '#docs/viewer/kind'
import { layerAt, rowsOf, treeOf, type Layer } from '#docs/viewer/layers'

function layer(
  id: string,
  depth: number,
  x: number,
  y: number,
  w: number,
  h: number,
  more: Partial<Layer> = {}
): Layer {
  return {
    id,
    name: id,
    kind: 'FRAME',
    depth,
    hidden: false,
    w,
    h,
    at: [1, 0, 0, 1, x, y],
    ...more
  }
}

describe('what is read', () => {
  test('names, not contents, decide the kind', () => {
    expect(kindOf('Kopi Senja.FIG', 10)).toBe('fig')
    expect(kindOf('a.b.svg', 10)).toBe('svg')
    expect(kindOf('poster.psd', 10)).toEqual({ reason: 'type', type: '.psd' })
    expect(kindOf('README', 10)).toEqual({ reason: 'type', type: 'README' })
  })
  test('an empty file and one over the limit are refused before they are read', () => {
    expect(kindOf('a.fig', 0)).toEqual({ reason: 'empty' })
    expect(kindOf('a.fig', MAX_BYTES)).toBe('fig')
    expect(kindOf('a.fig', 640_000_000)).toEqual({ reason: 'big', size: '640 MB' })
  })
  test('a small file is told in kilobytes', () => {
    expect([sizeName(2_100), sizeName(85_700_000)]).toEqual(['3 KB', '86 MB'])
  })
  test('a long ending does not break the card', () => {
    expect(kindOf('a.averylongending', 1)).toEqual({ reason: 'type', type: '.averylo…' })
  })
})

describe('the camera', () => {
  const view = { x: 340, y: 100, w: 1000, h: 600 }
  test('fits a page without making it larger than life', () => {
    expect(fit({ x: 0, y: 0, w: 100, h: 100 }, view)).toEqual({ scale: 1, x: 790, y: 350 })
    expect(fit({ x: -50, y: 0, w: 2000, h: 100 }, view).scale).toBe(0.5)
  })
  test('zooming keeps the point under the pointer', () => {
    const next = zoomAt({ x: 10, y: 20, scale: 1 }, 2, 110, 220)
    expect((110 - next.x) / next.scale).toBe(100)
    expect((220 - next.y) / next.scale).toBe(200)
  })
  test('shows a layer by the shortest way', () => {
    const camera = { x: 340, y: 100, scale: 1 }
    expect(reveal(camera, { x: 10, y: 10, w: 50, h: 50 }, view)).toEqual(camera)
    expect(reveal(camera, { x: 1000, y: 0, w: 50, h: 50 }, view).x).toBe(290)
  })
  test('a turned layer has an upright box and holds only its own points', () => {
    const turned = [0, 1, -1, 0, 100, 0] as const
    expect(boundsOf(turned, 40, 20)).toEqual({ x: 80, y: 0, w: 20, h: 40 })
    expect(holds(turned, 40, 20, 90, 30)).toBe(true)
    expect(holds(turned, 40, 20, 110, 10)).toBe(false)
  })
  test('no boxes have no box around them', () => {
    expect(around([])).toBeNull()
  })
})

describe('layers', () => {
  const tree = treeOf([
    layer('Home', 0, 0, 0, 100, 100),
    layer('Button', 1, 10, 10, 40, 20, { kind: 'INSTANCE' }),
    layer('Label', 2, 15, 15, 20, 10, { kind: 'TEXT' }),
    layer('Ghost', 1, 60, 60, 20, 20, { hidden: true }),
    layer('In ghost', 2, 60, 60, 20, 20),
    layer('Detail', 0, 200, 0, 100, 100)
  ])
  test('know their parent, extent and place among siblings', () => {
    expect(tree.map((l) => l.parent)).toEqual([-1, 0, 1, 0, 3, -1])
    expect(tree.map((l) => l.end)).toEqual([5, 3, 3, 5, 5, 6])
    expect([tree[3].position, tree[3].siblings]).toEqual([2, 2])
  })
  test('the list shows what open layers hold', () => {
    expect(rowsOf(tree, new Set())).toEqual([0, 5])
    expect(rowsOf(tree, new Set([0]))).toEqual([0, 1, 3, 5])
  })
  test('a click takes a component whole, then goes into it', () => {
    expect(layerAt(tree, 20, 20, -1)).toBe(1)
    expect(layerAt(tree, 20, 20, 1)).toBe(2)
    expect(layerAt(tree, 90, 90, -1)).toBe(0)
    expect(layerAt(tree, 150, 50, -1)).toBe(-1)
  })
  test('hidden layers are not clicked', () => {
    expect(layerAt(tree, 65, 65, -1)).toBe(0)
  })
})

describe('the built reader', () => {
  test('names no folder of the computer that built it', async () => {
    const bytes = await readFile(new URL(import.meta.resolve('#docs/viewer/site-viewer.wasm')))
    for (const folder of ['/Users/', '/home/', '/Volumes/']) {
      expect(bytes.includes(folder)).toBe(false)
    }
  })
  test('can ask for nothing and takes at most 1 GB', async () => {
    const bytes = await readFile(new URL(import.meta.resolve('#docs/viewer/site-viewer.wasm')))
    // No imports: it has no way to a network, a clock or the page.
    expect(WebAssembly.Module.imports(new WebAssembly.Module(bytes))).toEqual([])
    const { instance } = await WebAssembly.instantiate(bytes)
    const memory = instance.exports.memory
    if (!(memory instanceof WebAssembly.Memory)) throw new Error('It has no memory')
    const pages = memory.buffer.byteLength / 65_536
    expect(() => memory.grow(16_384 - pages + 1)).toThrow()
  })
})
