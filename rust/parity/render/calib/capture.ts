/**
 * Calibration capture for row 3.1 (ADR-020). For every fixture it renders the page the way the
 * raster export does (2× supersampled surface in the document colour space) and keeps three
 * things from the 2× surface, before the downsample:
 *
 * - `<name>.skp`: the SkPicture CanvasKit 0.41.1 (Skia m149) records for the same draw calls;
 * - `<name>.direct.rgba`: the pixels CanvasKit drew directly;
 * - `<name>.replay.rgba`: the pixels CanvasKit draws when it plays the `.skp` back.
 *
 * `direct` against `replay` proves the picture carries the whole render; the Rust players
 * (`rust/parity/render/calib/player`) draw the same `.skp` with Skia m158 and m150, and
 * `compare.py` measures each against `replay`. `manifest.json` lists every fixture with its class
 * and size. Run it under `rust/parity/render/calib/capture.sh`, which isolates fonts and HOME as
 * `ts-cli.sh` does.
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import type { Canvas, CanvasKit } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'

import {
  loadDocument,
  measureDocumentText,
  populateDocumentPage
} from '../../../../packages/cli/src/headless.ts'
import {
  headlessRenderNodes,
  initCanvasKit
} from '../../../../packages/core/src/io/formats/raster/index.ts'
import { headlessRenderer } from '../../../../packages/core/src/io/formats/raster/headless.ts'
import { DOCUMENT_FIXTURES, type FixtureClass, JSX_FIXTURES, jsxGraph, REPO } from '../fixtures.ts'

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/calib/capture'))


interface Captured {
  name: string
  class: FixtureClass
  width: number
  height: number
  colorSpace: string
  /** `direct` and `replay` RGBA bytes differ in this many bytes (0 when the picture is whole). */
  replayDiffBytes: number
}

// --- Capture ------------------------------------------------------------------------------------

interface Grab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
}

/**
 * Wraps the shared export renderer's `renderSceneToCanvas` once: it records the same calls into
 * a `PictureRecorder` whose canvas starts with the export canvas's matrix, then draws for real
 * and reads the 2× surface back.
 */
function instrument(ck: CanvasKit, renderer: { renderSceneToCanvas: (c: Canvas, g: SceneGraph, p: string) => void }) {
  const grabs: Grab[] = []
  const original = renderer.renderSceneToCanvas.bind(renderer)
  renderer.renderSceneToCanvas = (canvas, graph, pageId) => {
    const clip = canvas.getDeviceClipBounds()
    const width = clip[2] - clip[0]
    const height = clip[3] - clip[1]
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
    grabs.push({ picture: bytes, direct, width, height })
  }
  return grabs
}

function replay(ck: CanvasKit, bytes: Uint8Array, width: number, height: number): Uint8Array {
  const picture = ck.MakePicture(bytes)
  if (!picture) throw new Error('CanvasKit could not read its own picture')
  const surface = ck.MakeSurface(width, height)
  if (!surface) throw new Error('no replay surface')
  const canvas = surface.getCanvas()
  canvas.clear(ck.TRANSPARENT)
  canvas.drawPicture(picture)
  surface.flush()
  const image = surface.makeImageSnapshot()
  const pixels = image.readPixels(0, 0, {
    width,
    height,
    colorType: ck.ColorType.RGBA_8888,
    alphaType: ck.AlphaType.Premul,
    colorSpace: ck.ColorSpace.SRGB
  })
  image.delete()
  surface.delete()
  picture.delete()
  if (!(pixels instanceof Uint8Array)) throw new Error('no replay pixels')
  return pixels
}

function countDiff(a: Uint8Array, b: Uint8Array): number {
  if (a.length !== b.length) return Math.max(a.length, b.length)
  let n = 0
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) n++
  return n
}


async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true })
  await mkdir(OUT, { recursive: true })
  const ck = await initCanvasKit()
  const { renderer } = await headlessRenderer(ck)
  const grabs = instrument(ck, renderer)
  const manifest: Captured[] = []

  const capture = async (name: string, klass: FixtureClass, graph: SceneGraph, pageId: string) => {
    const before = grabs.length
    const nodeIds = graph.getNode(pageId)?.childIds ?? []
    const png = await headlessRenderNodes(graph, pageId, nodeIds, { scale: 1 }, ck)
    if (!png || grabs.length !== before + 1) throw new Error(`${name}: expected one render pass`)
    const grab = grabs[before]
    if (!grab) throw new Error(`${name}: no grab`)
    const replayed = replay(ck, grab.picture, grab.width, grab.height)
    await writeFile(join(OUT, `${name}.skp`), grab.picture)
    await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct)
    await writeFile(join(OUT, `${name}.replay.rgba`), replayed)
    await writeFile(join(OUT, `${name}.export.png`), png)
    const entry: Captured = {
      name,
      class: klass,
      width: grab.width,
      height: grab.height,
      colorSpace: graph.documentColorSpace ?? 'SRGB',
      replayDiffBytes: countDiff(grab.direct, replayed)
    }
    manifest.push(entry)
    console.error(`${name} ${klass} ${grab.width}x${grab.height} replayDiff=${entry.replayDiffBytes}`)
  }

  for (const fixture of JSX_FIXTURES) {
    const graph = await jsxGraph(fixture.name, fixture.jsx)
    const page = graph.getPages()[0]
    if (!page) throw new Error('no page')
    await capture(fixture.name, fixture.class, graph, page.id)
  }
  for (const doc of DOCUMENT_FIXTURES) {
    const graph = await loadDocument(join(REPO, 'rust/parity/fixtures', doc.file))
    const page = doc.page
      ? graph.getPages().find((candidate) => candidate.name === doc.page)
      : graph.getPages()[0]
    if (!page) throw new Error(`${doc.name}: page not found`)
    populateDocumentPage(graph, page.id)
    await measureDocumentText(graph)
    await capture(doc.name, 'documents', graph, page.id)
  }
  await writeFile(join(OUT, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`)
  // The Rust players read this one: name, class, width, height.
  await writeFile(
    join(OUT, 'manifest.tsv'),
    manifest.map((e) => `${e.name}\t${e.class}\t${e.width}\t${e.height}\n`).join('')
  )
  console.error(`captured ${manifest.length} fixtures into ${OUT}`)
}

await main()
