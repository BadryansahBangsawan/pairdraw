import { readFile } from 'node:fs/promises'
import { constants, crc32, deflateRawSync } from 'node:zlib'

import { expect, test, type Page, type Request } from '@playwright/test'

/** The tests run from the repository's root. */
const FIXTURES = 'rust/parity/fixtures/'

const fixture = (name: string): Promise<Buffer> => readFile(FIXTURES + name)

async function drop(page: Page, name: string, buffer: Buffer): Promise<void> {
  await page.evaluate(() => delete document.body.dataset.opened)
  await page.locator('input[type=file]').last().setInputFiles({ name, mimeType: '', buffer })
}

/** Everything a page asks a server for; `blob:` and `data:` never leave the tab. */
function watch(page: Page): Request[] {
  const asked: Request[] = []
  page.context().on('request', (request) => {
    if (!/^(blob|data):/.test(request.url())) asked.push(request)
  })
  return asked
}

/** A zip of one deflated entry, with the size and checksum it claims. */
function zip(name: string, data: Buffer, claims: { crc?: number; size?: number } = {}): Buffer {
  const packed = deflateRawSync(data, { level: 9 })
  const entry = Buffer.from(name)
  const sum = claims.crc ?? crc32(data)
  const size = claims.size ?? data.length
  const local = Buffer.alloc(30)
  local.writeUInt32LE(0x04034b50, 0)
  local.writeUInt16LE(20, 4)
  local.writeUInt16LE(8, 8)
  local.writeUInt32LE(sum, 14)
  local.writeUInt32LE(packed.length, 18)
  local.writeUInt32LE(size, 22)
  local.writeUInt16LE(entry.length, 26)
  const central = Buffer.alloc(46)
  central.writeUInt32LE(0x02014b50, 0)
  central.writeUInt16LE(20, 4)
  central.writeUInt16LE(20, 6)
  central.writeUInt16LE(8, 10)
  central.writeUInt32LE(sum, 16)
  central.writeUInt32LE(packed.length, 20)
  central.writeUInt32LE(size, 24)
  central.writeUInt16LE(entry.length, 28)
  const start = local.length + entry.length + packed.length
  const end = Buffer.alloc(22)
  end.writeUInt32LE(0x06054b50, 0)
  end.writeUInt16LE(1, 8)
  end.writeUInt16LE(1, 10)
  end.writeUInt32LE(central.length + entry.length, 12)
  end.writeUInt32LE(start, 16)
  return Buffer.concat([local, entry, packed, central, entry, end])
}

/** A canvas of a few megabytes whose one chunk unpacks to 2 GB. */
function chunkBomb(): Buffer {
  const block = deflateRawSync(Buffer.alloc(100_000_000), {
    level: 9,
    finishFlush: constants.Z_FULL_FLUSH
  })
  const chunk = Buffer.concat([...Array.from({ length: 20 }, () => block), Buffer.from([3, 0])])
  const size = Buffer.alloc(8)
  size.writeUInt32LE(101, 0)
  size.writeUInt32LE(chunk.length, 4)
  const tail = Buffer.alloc(4)
  tail.writeUInt32LE(chunk.length, 0)
  return Buffer.concat([Buffer.from('fig-kiwi'), size, chunk, tail, chunk])
}

test.beforeEach(async ({ page }) => {
  await page.goto('/')
})

test('nothing leaves the tab', async ({ page, context }) => {
  const asked = watch(page)
  const first = await fixture('gold-preview.fig')
  await drop(page, 'gold.fig', first)
  await expect(page.locator('.world img').first()).toBeVisible()
  // What came was the viewer's own code, asked for without a body.
  const own = new URL(page.url()).origin
  expect(asked.every((r) => r.method() === 'GET' && r.url().startsWith(own))).toBe(true)
  expect(asked.some((r) => r.url().endsWith('.wasm'))).toBe(true)

  asked.length = 0
  await context.setOffline(true)
  await page.getByRole('treeitem').first().click()
  await expect(page.getByRole('button', { name: 'Copy CSS' })).toBeVisible()
  const saved = page.waitForEvent('download')
  await page.getByRole('button', { name: 'PNG' }).click()
  const png = await readFile(await (await saved).path())
  expect(png.subarray(1, 4).toString()).toBe('PNG')
  // Another file is read, drawn and named without the network too, a missing font included.
  await drop(page, 'board.pen', await fixture('pencil_simple.pen'))
  await expect(page.locator('.world img').first()).toBeVisible()
  await expect(page.getByText(/Not in the file: .+\. Drawn in Inter\./)).toBeVisible()
  // And so is one after a refusal, which ends its reader.
  await drop(page, 'a.fig', (await fixture('slots.fig')).subarray(0, 9000))
  await expect(page.getByRole('heading', { level: 3 })).toHaveText('It is torn')
  await drop(page, 'slots.fig', await fixture('slots.fig'))
  await expect(page.locator('.world img').first()).toBeVisible()
  expect(asked).toEqual([])
})

test('the page is loaded without the viewer', async ({ page }) => {
  // A route keeps the cache out, so every body is here to read.
  await page.route('**', (route) => route.continue())
  const loaded: Promise<string>[] = []
  page.on('response', (response) => loaded.push(response.text().catch(() => '')))
  await page.goto('/', { waitUntil: 'networkidle' })
  const texts = await Promise.all(loaded)
  expect(texts.length).toBeGreaterThan(1)
  expect(texts.filter((text) => text.includes('Drawing needs the app'))).toEqual([])
})

test('gives the page back when its reader cannot be fetched', async ({ page }) => {
  await page.route('**/*.wasm', (route) => route.abort())
  await drop(page, 'a.fig', await fixture('slots.fig'))
  await expect(page.locator('body')).toHaveAttribute('data-opened', 'lost')
  await expect(page.locator('.viewer')).toHaveCount(0)
  await page.unroute('**/*.wasm')
  await drop(page, 'a.fig', await fixture('slots.fig'))
  await expect(page.getByRole('treeitem').first()).toBeVisible()
})

test('a file is read only once the viewer is here', async ({ page }) => {
  await page.addInitScript(() => {
    const blobs: { arrayBuffer: (this: Blob) => Promise<ArrayBuffer> } = Blob.prototype
    const read = blobs.arrayBuffer
    blobs.arrayBuffer = function (): Promise<ArrayBuffer> {
      const here = performance
        .getEntriesByType('resource')
        .filter((r) => 'responseEnd' in r && r.responseEnd)
      document.body.dataset.here ??= here.map((r) => r.name).join(' ')
      return read.call(this)
    }
  })
  await page.goto('/')
  await drop(page, 'a.fig', await fixture('slots.fig'))
  await expect(page.locator('body')).toHaveAttribute('data-opened', 'true')
  await expect(page.locator('body')).toHaveAttribute('data-here', /show.*site-viewer.*wasm/)
})

test('the layers and the page go together', async ({ page }) => {
  await drop(page, 'Slots.fig', await fixture('slots.fig'))
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Slots.fig')
  const tree = page.getByRole('tree', { name: 'Layers' })
  await expect(tree.getByRole('treeitem').first()).toBeVisible()
  await tree.focus()
  await page.keyboard.press('ArrowDown')
  await expect(page.locator('[role=treeitem][aria-selected=true]')).toHaveCount(1)
  await expect(page.locator('.frame')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('ArrowDown')
  await expect(page.locator('[role=treeitem][aria-selected=true]')).toHaveAttribute(
    'aria-level',
    '2'
  )
  await page.keyboard.press('Escape')
  await expect(page.locator('.frame')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.locator('.viewer')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Behind' })).toBeEnabled()
})

test('goes when the visitor leaves the page', async ({ page }) => {
  await drop(page, 'Slots.fig', await fixture('slots.fig'))
  await expect(page.getByRole('treeitem').first()).toBeVisible()
  await page.evaluate(() => document.dispatchEvent(new Event('visitor-left')))
  await expect(page.locator('.viewer')).toHaveCount(0)
  await expect(page.locator('html')).not.toHaveCSS('overflow', 'hidden')
  await expect(page.locator('[inert]')).toHaveCount(0)
})

test("the bar's link to this page closes the file", async ({ page }) => {
  await page.evaluate(() => {
    document.querySelector('.bar a')?.addEventListener('click', (event) => event.preventDefault())
  })
  await drop(page, 'Slots.fig', await fixture('slots.fig'))
  await expect(page.getByRole('treeitem').first()).toBeVisible()
  await page.getByRole('link', { name: 'Pairdraw' }).click()
  await expect(page.locator('.viewer')).toHaveCount(0)
})

test('pans, zooms and selects by hand and by key', async ({ page }) => {
  await drop(page, 'gold.fig', await fixture('gold-preview.fig'))
  await expect(page.locator('.world img').first()).toBeVisible()
  const place = (): Promise<string> => page.locator('.world').evaluate((el) => el.style.transform)
  const canvas = page.getByRole('application')
  const before = await place()
  await page.mouse.move(700, 400)
  await page.mouse.wheel(0, 120)
  await expect.poll(place).not.toBe(before)
  const panned = await place()
  await canvas.focus()
  await page.keyboard.press('+')
  await expect.poll(place).not.toBe(panned)
  await page.keyboard.press('0')
  await expect.poll(place).toBe(before)
  await page.locator('.world img').first().click({ force: true })
  await expect(page.locator('.frame')).toBeVisible()
})

test.describe('refusals', () => {
  const cases: [string, string, () => Promise<Buffer>, string | RegExp][] = [
    [
      'a type it does not read',
      'poster.psd',
      async () => Buffer.from('8BPS'),
      'We do not read .psd'
    ],
    ['an empty file', 'a.fig', async () => Buffer.alloc(0), 'It is empty'],
    [
      'a file cut in the middle',
      'a.fig',
      async () => (await fixture('circle-text.fig')).subarray(0, 70_000),
      'It is torn'
    ],
    [
      'a zip of something else',
      'a.fig',
      async () => zip('letter.txt', Buffer.from('hello')),
      'It is torn'
    ],
    [
      'a wrong checksum',
      'a.fig',
      async () => zip('canvas.fig', Buffer.from('fig-kiwi'), { crc: 1 }),
      'It is torn'
    ],
    ['a bomb', 'a.fig', async () => zip('canvas.fig', Buffer.alloc(500_000_000)), 'It is torn'],
    [
      'a bomb that lies',
      'a.fig',
      async () => zip('canvas.fig', Buffer.alloc(400_000_000), { size: 100 }),
      'It is torn'
    ],
    ['a bomb inside the canvas', 'a.fig', async () => chunkBomb(), /Too big for a tab|It is torn/],
    ['noise', 'a.pen', async () => Buffer.from('{"children": [[[['), 'It is torn'],
    [
      'deep nesting',
      'a.pen',
      async () => {
        const deep = 100_000
        const open = '{"type":"frame","id":"a","width":1,"height":1,"children":['.repeat(deep)
        return Buffer.from(`{"version":"2.6","children":[${open}${']}'.repeat(deep)}]}`)
      },
      'It is torn'
    ],
    [
      'deep groups in an SVG',
      'a.svg',
      async () =>
        Buffer.from(
          `<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">${'<g>'.repeat(100_000)}<rect width="9" height="9"/>${'</g>'.repeat(100_000)}</svg>`
        ),
      'It is torn'
    ],
    ['a picture that is none', 'a.png', async () => Buffer.from('not a png'), 'It is torn']
  ]
  for (const [what, name, bytes, heading] of cases) {
    test(what, async ({ page }) => {
      await drop(page, name, await bytes())
      await expect(page.getByRole('heading', { level: 3 })).toHaveText(heading, { timeout: 30_000 })
      await expect(page.locator('body')).toHaveAttribute('data-opened', 'false')
      // The way on works: another file opens in its place.
      await drop(page, 'slots.fig', await fixture('slots.fig'))
      await expect(page.getByRole('treeitem').first()).toBeVisible()
    })
  }

  test('a file over 200 MB is refused unread', async ({ page }) => {
    await page.evaluate(() => {
      const file = new File(['x'], 'big.fig')
      Object.defineProperty(file, 'size', { value: 640_000_000 })
      const input = document.querySelector<HTMLInputElement>('#pick')
      if (!input) return
      Object.defineProperty(input, 'files', { value: [file] })
      input.dispatchEvent(new Event('change'))
    })
    await expect(page.getByRole('heading', { level: 3 })).toHaveText('Too big for a tab')
    await expect(page.getByText('640 MB').first()).toBeVisible()
    await expect(page.getByRole('link', { name: 'Get the app' })).toBeVisible()
  })
})

test('a hostile SVG runs nothing and asks for nothing', async ({ page }) => {
  await drop(page, 'warm.fig', await fixture('slots.fig'))
  await expect(page.getByRole('treeitem').first()).toBeVisible()
  const asked = watch(page)
  const problems: string[] = []
  page.on('dialog', (dialog) => {
    problems.push(dialog.message())
    void dialog.dismiss()
  })
  const evil = 'https://evil.example'
  await drop(
    page,
    'evil.svg',
    Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="200" height="100" onload="alert(1)">
      <script>alert(2)</script>
      <style>@import url(${evil}/a.css); rect { fill: url(${evil}/b.svg#c) }</style>
      <a xlink:href="javascript:alert(3)"><rect id="&lt;img src=x onerror=alert(4)&gt;" width="80" height="80" fill="#c00"/></a>
      <image xlink:href="${evil}/d.png" width="50" height="50"/>
      <use xlink:href="${evil}/e.svg#f"/>
      <foreignObject width="50" height="50"><body xmlns="http://www.w3.org/1999/xhtml"><img src="${evil}/g.png" onerror="alert(5)"/></body></foreignObject>
    </svg>`)
  )
  await expect(page.locator('.world img').first()).toBeVisible()
  const own = new URL(page.url()).origin
  expect(asked.filter((r) => !r.url().startsWith(own)).map((r) => r.url())).toEqual([])
  expect(problems).toEqual([])
  const drawn = await page
    .locator('.world img')
    .evaluateAll((images) =>
      Promise.all(
        images.map(async (image) => (await fetch((image as HTMLImageElement).src)).text())
      )
    )
  for (const text of drawn)
    expect(text).not.toMatch(/<script|onload|onerror|javascript:|evil\.example|foreignObject/i)
})

test('names are text', async ({ page }) => {
  const name = '<img src=x onerror=alert(1)>'
  const pen = {
    version: '2.6',
    children: [{ type: 'rectangle', id: 'a', name, width: 40, height: 40, fill: '#cc0000' }]
  }
  await drop(page, 'names.pen', Buffer.from(JSON.stringify(pen)))
  await expect(page.getByRole('treeitem').first()).toHaveText(name)
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

  test('the page lies between the layers and the bar', async ({ page }) => {
    await drop(page, 'gold.fig', await fixture('gold-preview.fig'))
    const picture = page.locator('.world img').first()
    await expect(picture).toBeVisible()
    const box = (what: string): Promise<{ y: number; height: number } | null> =>
      page.locator(what).first().boundingBox()
    const [side, drawn, bar] = await Promise.all([
      box('.side'),
      picture.boundingBox(),
      box('.viewer .bar')
    ])
    if (!side || !drawn || !bar) throw new Error('Something is not on the screen')
    expect(drawn.y).toBeGreaterThanOrEqual(side.y + side.height)
    expect(drawn.y + drawn.height).toBeLessThanOrEqual(bar.y)
    await page.touchscreen.tap(195, drawn.y + drawn.height / 2)
    await expect(page.getByRole('button', { name: 'Copy CSS' })).toBeVisible()
  })
})
