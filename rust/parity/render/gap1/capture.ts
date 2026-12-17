/**
 * Lane GAP1 capture: the colour emoji fixtures of the renderer parity set (ADR-042), recorded with
 * the same surface, matrix and scene script `rust/parity/render/capture.ts` writes.
 *
 * Fixtures: a text with emoji in plain text (the shared `r6-text-emoji-complex`), a saved glyph
 * text (Figma's derived glyphs with `emojiCodePoints`, one of them rotated), a laid-out text with
 * flags, keycaps and ZWJ sequences, and a rotated text node. The Noto images are rasterized under
 * ADR-043's hermetic fonts exactly as the shared capture does it.
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import type { Canvas, CanvasKit } from 'canvaskit-wasm'
import { fromUint8Array } from 'js-base64'

import type { SceneGraph } from '@pairdraw/scene-graph'

import { headlessRenderer } from '../../../../packages/core/src/io/formats/raster/headless.ts'
import {
  headlessRenderNodes,
  initCanvasKit
} from '../../../../packages/core/src/io/formats/raster/index.ts'
import { encodeNode } from '../../scene-graph/core.ts'
import { REPO, jsxGraph } from '../fixtures.ts'

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/gap1'))

const frame = (body: string, w = 480, h = 320) =>
  `<Frame name="Gap1" w={${w}} h={${h}} bg="#ffffff">${body}</Frame>`

interface Grab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
  matrix: number[]
  supersampled: number[] | null
}

type Renderer = {
  renderSceneToCanvas: (c: Canvas, g: SceneGraph, p: string) => void
  supersampledOutput: { outputFromWorld: number[] } | null
}

interface EmojiRaster {
  key: string
  text: string
  skp: Uint8Array
  /** The premultiplied RGBA pixels of the 160 px surface, CanvasKit's own raster. */
  pixels: Uint8Array
}

/** A filename for an emoji text: its code points in hex. */
function emojiKey(text: string): string {
  const points = Array.from(text, (character) =>
    (character.codePointAt(0) ?? 0).toString(16)
  )
  return `emoji-${points.join('-')}`
}

/**
 * Records every emoji raster `rasterizeNotoEmoji` paints: a 160 px surface whose canvas also
 * mirrors its calls (`clear`, `translate`, `scale`, `drawParagraph`) into a `PictureRecorder`,
 * so the paragraph draw can be replayed on Skia m158.
 */
function instrumentEmojiRasters(ck: CanvasKit): Map<string, EmojiRaster> {
  const rasters = new Map<string, EmojiRaster>()
  const paragraphText = new WeakMap<object, string>()

  const makeFromFontCollection =
    ck.ParagraphBuilder.MakeFromFontCollection.bind(ck.ParagraphBuilder)
  ck.ParagraphBuilder.MakeFromFontCollection = (style, collection) => {
    const builder = makeFromFontCollection(style, collection)
    let text = ''
    return new Proxy(builder, {
      get(target, prop) {
        if (prop === 'addText') {
          return (value: string) => {
            text += value
            return target.addText(value)
          }
        }
        if (prop === 'build') {
          return () => {
            const paragraph = target.build()
            paragraphText.set(paragraph as unknown as object, text)
            return paragraph
          }
        }
        const value = Reflect.get(target, prop, target)
        return typeof value === 'function' ? value.bind(target) : value
      }
    })
  }

  const makeSurface = ck.MakeSurface.bind(ck)
  ck.MakeSurface = (width: number, height: number) => {
    const surface = makeSurface(width, height)
    if (!surface || width !== 160 || height !== 160) return surface
    const realCanvas = surface.getCanvas()
    const recorder = new ck.PictureRecorder()
    const recording = recorder.beginRecording(ck.XYWHRect(0, 0, width, height))
    let text = ''
    const mirror = (prop: string | symbol, args: unknown[]) => {
      const method = Reflect.get(recording, prop, recording)
      if (typeof method === 'function') method.apply(recording, args)
    }
    const canvas = new Proxy(realCanvas, {
      get(target, prop) {
        const value = Reflect.get(target, prop, target)
        if (typeof value !== 'function') return value
        if (prop === 'drawParagraph') {
          return (paragraph: object, x: number, y: number) => {
            text = paragraphText.get(paragraph) ?? ''
            const result = value.call(target, paragraph, x, y)
            mirror(prop, [paragraph, x, y])
            return result
          }
        }
        return (...args: unknown[]) => {
          const result = value.apply(target, args)
          mirror(prop, args)
          return result
        }
      }
    })
    const wrapped = new Proxy(surface, {
      get(target, prop) {
        if (prop === 'getCanvas') return () => canvas
        if (prop === 'makeImageSnapshot') {
          return () => {
            const image = target.makeImageSnapshot()
            const pixels = image.readPixels(0, 0, {
              width,
              height,
              colorType: ck.ColorType.RGBA_8888,
              alphaType: ck.AlphaType.Premul,
              colorSpace: ck.ColorSpace.SRGB
            })
            const picture = recorder.finishRecordingAsPicture()
            const skp = picture.serialize()
            picture.delete()
            recorder.delete()
            if (!(pixels instanceof Uint8Array) || !skp)
              throw new Error('emoji raster capture failed')
            const key = emojiKey(text)
            rasters.set(key, { key, text, skp, pixels })
            return image
          }
        }
        const value = Reflect.get(target, prop, target)
        return typeof value === 'function' ? value.bind(target) : value
      }
    })
    return wrapped as typeof surface
  }

  return rasters
}

function instrument(ck: CanvasKit, renderer: Renderer) {
  const grabs: Grab[] = []
  const original = renderer.renderSceneToCanvas.bind(renderer)
  renderer.renderSceneToCanvas = (canvas, graph, pageId) => {
    const clip = canvas.getDeviceClipBounds()
    const width = clip[2] - clip[0]
    const height = clip[3] - clip[1]
    const matrix = [...canvas.getTotalMatrix()]
    const supersampled = renderer.supersampledOutput
      ? [...renderer.supersampledOutput.outputFromWorld]
      : null
    const recorder = new ck.PictureRecorder()
    const recording = recorder.beginRecording(ck.XYWHRect(0, 0, width, height))
    recording.concat(canvas.getTotalMatrix())
    original(recording, graph, pageId)
    const picture = recorder.finishRecordingAsPicture()
    const bytes = picture.serialize()
    picture.delete()
    recorder.delete()
    original(canvas, graph, pageId)
    const info = {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    }
    const direct = canvas.readPixels(0, 0, info)
    if (!bytes || !(direct instanceof Uint8Array)) throw new Error('capture failed')
    grabs.push({ picture: bytes, direct, width, height, matrix, supersampled })
  }
  return grabs
}

function sceneJSON(graph: SceneGraph, pageId: string, grab: Grab): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
  const script = `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(',')}]}]`
  const images: Record<string, string> = {}
  for (const [hash, bytes] of graph.images) images[hash] = fromUint8Array(bytes)
  return `${JSON.stringify(
    {
      pageId,
      width: grab.width,
      height: grab.height,
      matrix: grab.matrix,
      supersampledOutput: grab.supersampled,
      documentColorSpace: graph.documentColorSpace ?? null,
      images,
      script
    },
    null,
    1
  )}\n`
}

/** A square outline in Figma's saved-glyph commands, as the app saves a glyph. */
function squareGlyph(size: number): Uint8Array {
  const bytes = new Uint8Array(37)
  const view = new DataView(bytes.buffer)
  const commands: Array<[number, number, number]> = [
    [1, 0, 0],
    [2, size, 0],
    [2, size, size],
    [2, 0, size]
  ]
  for (const [index, [command, x, y]] of commands.entries()) {
    bytes[index * 9] = command
    view.setFloat32(index * 9 + 1, x, true)
    view.setFloat32(index * 9 + 5, y, true)
  }
  return bytes
}

/** The saved emoji glyphs of a text: Figma's squares, one rotated. */
async function savedEmojiGraph(): Promise<SceneGraph> {
  const graph = await jsxGraph(
    'gap1-emoji-saved',
    frame(
      `<Text name="SavedEmoji" x={20} y={20} w={300} h={120} size={40} color="#1d4ed8">👍🏽🚀A</Text>`
    )
  )
  const page = graph.getPages()[0]
  if (!page) throw new Error('no page')
  const node = [...graph.nodes.values()].find((candidate) => candidate.name === 'SavedEmoji')
  if (!node) throw new Error('no saved emoji layer')
  const blob = squareGlyph(1)
  graph.updateNode(node.id, {
    derivedTextGlyphs: [
      {
        commandsBlob: blob.slice(),
        x: 4,
        y: 40,
        fontSize: 40,
        firstCharacter: 0,
        emojiCodePoints: [0x1f44d, 0x1f3fd]
      },
      {
        commandsBlob: blob.slice(),
        x: 52,
        y: 40,
        fontSize: 40,
        firstCharacter: 4,
        rotation: 0.5,
        emojiCodePoints: [0x1f680]
      },
      {
        commandsBlob: blob.slice(),
        x: 92,
        y: 40,
        fontSize: 40,
        firstCharacter: 6
      }
    ]
  })
  return graph
}

/** Laid-out emoji sequences: flags, keycaps, a ZWJ family and a skin tone. */
async function laidOutEmojiGraph(): Promise<SceneGraph> {
  return jsxGraph(
    'gap1-emoji-laid-out',
    frame(`
      <Text x={20} y={20} size={30} color="#0f172a">Flags 🇯🇵 🇮🇩 ZWJ 👨‍👩‍👧‍👦</Text>
      <Text x={20} y={70} size={30} color="#0f172a">Keycap 1\uFE0F\u20E3 and tone 👍🏽</Text>
      <Text x={20} y={120} size={48} weight={800} color="#1d4ed8">Big 🎨✨</Text>
      <Text x={20} y={190} size={36} color="#be123c">Plain Aボ語 text</Text>`)
  )
}

/** A rotated text node drawing laid-out emoji. */
async function rotatedEmojiGraph(): Promise<SceneGraph> {
  return jsxGraph(
    'gap1-emoji-rotated',
    frame(
      `<Text x={40} y={40} w={260} h={120} size={36} color="#0f172a" rotate={18}>Rotated 🚀✨</Text>`
    )
  )
}

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true })
  await mkdir(OUT, { recursive: true })
  const ck = await initCanvasKit()
  // By default no Noto Color Emoji face is served (the real Google catalog has no matching
  // subset), so emoji paragraphs draw blank and no emoji raster artifacts are written. Only the
  // opt-in `PAIRDRAW_COLOUR_EMOJI=1` serves the committed full Noto TTF and records the colour
  // rasters under `emoji/` for `gap1c_probe`.
  const emojiRasters =
    process.env.PAIRDRAW_COLOUR_EMOJI === '1' ? instrumentEmojiRasters(ck) : new Map()
  const { renderer } = await headlessRenderer(ck)
  const grabs = instrument(ck, renderer)
  const manifest: string[] = []

  const capture = async (name: string, graph: SceneGraph, pageId: string) => {
    const before = grabs.length
    const nodeIds = graph.getNode(pageId)?.childIds ?? []
    const png = await headlessRenderNodes(graph, pageId, nodeIds, { scale: 1 }, ck)
    if (!png || grabs.length !== before + 1) throw new Error(`${name}: expected one render pass`)
    const grab = grabs[before]
    if (!grab) throw new Error(`${name}: no grab`)
    await writeFile(join(OUT, `${name}.skp`), grab.picture)
    await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct)
    await writeFile(join(OUT, `${name}.export.png`), png)
    await writeFile(join(OUT, `${name}.scene.json`), sceneJSON(graph, pageId, grab))
    manifest.push(`${name}\tscene\t${grab.width}\t${grab.height}\n`)
    console.error(`${name} scene ${grab.width}x${grab.height}`)
  }

  const graphs: Array<[string, SceneGraph]> = [
    ['gap1-emoji-saved', await savedEmojiGraph()],
    ['gap1-emoji-laid-out', await laidOutEmojiGraph()],
    ['gap1-emoji-rotated', await rotatedEmojiGraph()]
  ]
  for (const [name, graph] of graphs) {
    const page = graph.getPages()[0]
    if (!page) throw new Error(`${name}: no page`)
    await capture(name, graph, page.id)
  }
  await writeFile(join(OUT, 'manifest.tsv'), manifest.join(''))
  console.error(`captured ${manifest.length} fixtures into ${OUT}`)
  if (emojiRasters.size > 0) {
    const dir = join(OUT, 'emoji')
    await mkdir(dir, { recursive: true })
    const rows: string[] = []
    for (const raster of [...emojiRasters.values()].sort((a, b) =>
      a.key.localeCompare(b.key)
    )) {
      await writeFile(join(dir, `${raster.key}.skp`), raster.skp)
      await writeFile(join(dir, `${raster.key}.rgba`), raster.pixels)
      rows.push(`${raster.key}\t${raster.text}\t160\t160\n`)
    }
    await writeFile(join(dir, 'manifest.tsv'), rows.join(''))
    console.error(`captured ${emojiRasters.size} emoji rasters into ${dir}`)
  }
}

await main()
