/**
 * ADR-049 oracle: runs the real TS `rasterizePlatformEmoji` in Chromium on this OS and saves,
 * per emoji, the 160 px unpremultiplied sRGB RGBA of the CanvasKit image it returns, plus the
 * 2D canvas's text metrics. `rust/renderer/examples/emoji_platform.rs` compares against it.
 *
 * Usage, from the worktree root: env -u CI bun rust/parity/render/emoji-platform/capture.ts [out-dir] [channel]
 * `channel` is a Playwright browser channel (`chromium` is the full new headless build; none is
 * the headless shell).
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import { chromium } from '@playwright/test'

const REPO = resolve(import.meta.dir, '../../../..')
const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/emoji-platform'))
const CHANNEL = process.argv[3]
const ORIGIN = 'http://emoji.invalid'

const CASES: Record<string, string[]> = {
  plain: ['😀', '😂', '🥰', '😎', '🤔', '🔥', '🎉', '🚀', '⭐', '🍕', '🐶', '🌈', '💯', '✅'],
  'skin-tone': ['👍🏻', '👍🏿', '✋🏽', '👋🏼', '🤝🏾'],
  joined: ['👨‍👩‍👧‍👦', '👩‍👩‍👦', '🧑🏾‍💻', '👩🏼‍🔬', '🏳️‍🌈', '🐕‍🦺', '👩‍❤️‍👨', '🧑‍🤝‍🧑'],
  flag: ['🇮🇩', '🇯🇵', '🇺🇸', '🇧🇷', '🏴󠁧󠁢󠁥󠁮󠁧󠁿'],
  keycap: ['1️⃣', '#️⃣', '*️⃣', '🔟'],
  // U+FE0F asks for emoji presentation, U+FE0E for text presentation; bare is the default.
  presentation: [
    '\u2764',
    '\u2764\uFE0F',
    '\u263A',
    '\u263A\uFE0F',
    '\u270C',
    '\u270C\uFE0F',
    '\u00A9',
    '\u00A9\uFE0F',
    '\u2122\uFE0F',
    '\u231A',
    '\u231A\uFE0E',
    '\u2B50\uFE0E',
    '\u2764\uFE0E',
    '\u263A\uFE0E',
    '\u270C\uFE0E',
    '\u00A9\uFE0E',
    '\u2122\uFE0E',
    '\u{1F600}\uFE0E',
    '\u{1F525}\uFE0E'
  ],
  'no-emoji-glyph': ['A', '中', '∑', '\uE000', '\u{10FFFD}', 'é', 'あ', '한', 'ก', 'ا', '★', '→']
}

const cases = Object.entries(CASES).flatMap(([group, texts]) =>
  texts.map((text) => ({ group, text }))
)

const ENTRY = `
import CanvasKitInit from ${JSON.stringify(join(REPO, 'node_modules/canvaskit-wasm/bin/canvaskit.js'))}
import { rasterizePlatformEmoji } from ${JSON.stringify(join(REPO, 'packages/core/src/canvas/text/emoji/raster.ts'))}

let ck
globalThis.capture = async (text) => {
  ck ??= await CanvasKitInit({ locateFile: () => '/canvaskit.wasm' })
  const image = rasterizePlatformEmoji(ck, text)
  if (!image) return null
  const pixels = image.readPixels(0, 0, {
    width: 160, height: 160, colorType: ck.ColorType.RGBA_8888,
    alphaType: ck.AlphaType.Unpremul, colorSpace: ck.ColorSpace.SRGB
  })
  image.delete()
  // The same font and baseline as the function sets, for the metrics only.
  const context = new OffscreenCanvas(160, 160).getContext('2d')
  context.font = '160px "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji"'
  context.textBaseline = 'alphabetic'
  const m = context.measureText(text)
  let binary = ''
  for (const byte of pixels) binary += String.fromCharCode(byte)
  return {
    rgba: btoa(binary),
    metrics: {
      width: m.width,
      actualBoundingBoxLeft: m.actualBoundingBoxLeft,
      actualBoundingBoxRight: m.actualBoundingBoxRight,
      actualBoundingBoxAscent: m.actualBoundingBoxAscent,
      actualBoundingBoxDescent: m.actualBoundingBoxDescent,
      fontBoundingBoxAscent: m.fontBoundingBoxAscent,
      fontBoundingBoxDescent: m.fontBoundingBoxDescent
    }
  }
}
`

await rm(OUT, { recursive: true, force: true })
await mkdir(OUT, { recursive: true })
const entry = join(OUT, 'entry.js')
await writeFile(entry, ENTRY)
const built = await Bun.build({
  entrypoints: [entry],
  target: 'browser',
  format: 'iife',
  tsconfig: join(REPO, 'tsconfig.json')
})
if (!built.success) throw new AggregateError(built.logs, 'bundle failed')
const script = await built.outputs[0].text()
await rm(entry)
const wasm = Buffer.from(
  await Bun.file(join(REPO, 'node_modules/canvaskit-wasm/bin/canvaskit.wasm')).arrayBuffer()
)

const browser = await chromium.launch(CHANNEL ? { channel: CHANNEL } : {})
try {
  const page = await browser.newPage()
  page.on('pageerror', (error) => console.error(error.message))
  await page.route('**/*', (route) => {
    const path = new URL(route.request().url()).pathname
    if (path === '/canvaskit.wasm') {
      return route.fulfill({ body: wasm, contentType: 'application/wasm' })
    }
    if (path === '/bundle.js') {
      return route.fulfill({ body: script, contentType: 'text/javascript; charset=utf-8' })
    }
    return route.fulfill({
      body: '<!doctype html><meta charset="utf-8"><script src="/bundle.js"></script>',
      contentType: 'text/html; charset=utf-8'
    })
  })
  await page.goto(`${ORIGIN}/`)

  const saved = []
  for (const [index, { group, text }] of cases.entries()) {
    const result = await page.evaluate(
      (value) =>
        (
          globalThis as unknown as {
            capture: (text: string) => Promise<{ rgba: string; metrics: object } | null>
          }
        ).capture(value),
      text
    )
    const codepoints = [...text].map((c) => c.codePointAt(0)!.toString(16).toUpperCase())
    const file = `${String(index).padStart(2, '0')}-${codepoints.join('_')}.ts.rgba`
    if (result) await writeFile(join(OUT, file), Buffer.from(result.rgba, 'base64'))
    saved.push({
      group,
      text,
      codepoints,
      file: result ? file : null,
      metrics: result?.metrics ?? null
    })
  }
  const info = {
    browser: browser.version(),
    channel: CHANNEL ?? 'headless-shell',
    platform: `${process.platform} ${process.arch}`,
    cases: saved
  }
  await writeFile(join(OUT, 'cases.json'), `${JSON.stringify(info, null, 2)}\n`)
  console.log(
    `${saved.length} cases, ${saved.filter((c) => c.file).length} images, Chromium ${info.browser} (${info.channel}) -> ${OUT}`
  )
} finally {
  await browser.close()
}
