/**
 * Measures the built web app from outside, in a real browser window, with the documents, gestures and names of numbers
 * of `measure.py`, so that both can run one after the other on one machine. Linux only.
 *
 *   node web.mjs [<built app, dist> <output.json>] [--runs 5] [--only start,files,frames,big]
 *
 * How it stands to the desktop app 0.22.5 and to `measure.py`:
 * - The desktop app shows this web app in WebKitGTK. Chromium is faster at it, so this is the kinder comparison.
 *   A file comes in through the app's own `?file=` link, the twin of a file opened from the file manager, and the largest
 *   through Open, as links end at 64 MiB. Save and export end when the browser has written the download.
 * - A time from the start includes the start of Chromium (`the browser alone`), as one from the native app includes its
 *   own. Every run has a new profile and no service worker, which would load the app a second time.
 * - A picture counts when Chromium reports it as presented (`SubmitCompositorFrameToPresentationCompositorFrame` in a
 *   trace of the page's process), not by requestAnimationFrame, which goes on at 60 a second whether or not anything is
 *   drawn. `measure.py` sees the window change in the X server.
 * - The app shows a document once it has asked for its fonts, from the network. `did not answer` names the hosts that
 *   refused; the app asks them again for seconds, and the times of opening hold that.
 * - Memory `of its own` is the proportional share of the page's process and the GPU process, `in use` what both have in
 *   memory, pages they share counted twice. The rest of the browser and an empty page are named beside it.
 * - Mesa draws, as for the native app; SwiftShader, which Chromium takes without a graphics card, is slower.
 */
import { execFileSync } from 'node:child_process'
import { createReadStream, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:https'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, extname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { parseArgs } from 'node:util'

const { chromium } = createRequire(import.meta.url)('playwright')

const HERE = import.meta.dirname
const ROOT = resolve(HERE, '../../..')
const FILES = {
  small: join(ROOT, 'tests/fixtures/circle-text.fig'),
  'gold-preview': join(ROOT, 'rust/parity/fixtures/gold-preview.fig'),
  material3: join(ROOT, 'tests/fixtures/material3.fig')
}
const BIG = join(ROOT, 'tests/fixtures/nuxtui.fig')
const DRAWN_BY = ['--use-gl=angle', '--use-angle=gl', '--ignore-gpu-blocklist']
const PRESENTED = 'SubmitCompositorFrameToPresentationCompositorFrame'
const TYPES = {
  '.css': 'text/css',
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm'
}
/** What a wheel gives for one notch in Chromium on Linux. */
const NOTCH = 120
/** Shorter than one blink: the first page has its caret in the search field. */
const CARET = 0.45
const SAID = process.env.SAID ?? '.'
const NUMBERS = {}

class Lost extends Error {
  name = 'Lost'
}

/** The clock that the trace is written in, in milliseconds. */
const now = () => Number(process.hrtime.bigint()) / 1e6

function note(what, value) {
  ;(NUMBERS[what] ??= []).push(Math.round(value * 100) / 100)
  console.log(`${what}: ${value.toFixed(2)}`)
}

function percentile(values, part) {
  const sorted = [...values].sort((a, b) => a - b)
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * part))]
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b)
  const half = sorted.length >> 1
  return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
}

/** `scenes.py` makes the documents and finds the marked layer for both. */
function scenes(call, ...values) {
  const code = `import json, sys, scenes; print(json.dumps(${call}, default=str))`
  return JSON.parse(execFileSync('/usr/bin/python3', ['-c', code, ...values], { cwd: HERE, encoding: 'utf8' }))
}

/** Serves the built app and one document. The app takes a linked document only over https. */
class Site {
  constructor(dist, folder) {
    const [key, cert] = [join(folder, 'key.pem'), join(folder, 'cert.pem')]
    const made = ['-nodes', '-days', '2', '-subj', '/CN=localhost', '-keyout', key, '-out', cert]
    execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', ...made], { stdio: 'ignore' })
    this.server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (asked, answer) => {
      const path = decodeURIComponent(new URL(asked.url, 'https://localhost').pathname)
      let file = path.startsWith('/document/') ? this.document : join(dist, path)
      if (!statSync(file, { throwIfNoEntry: false })?.isFile()) file = join(dist, 'index.html')
      const head = { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' }
      answer.writeHead(200, { ...head, 'Content-Length': statSync(file).size })
      createReadStream(file).pipe(answer)
    })
  }

  async listen() {
    await new Promise((done) => this.server.listen(0, '127.0.0.1', done))
    this.address = `https://127.0.0.1:${this.server.address().port}/`
  }

  /** The app's address, with a link to the document if there is one. */
  link(document) {
    this.document = document
    const file = document && `${this.address}document/${encodeURIComponent(basename(document))}`
    return file ? `${this.address}?file=${encodeURIComponent(file)}` : this.address
  }
}

/** One run of the browser with a profile of its own. */
class Web {
  sent = []

  static async start(channel) {
    const web = new Web()
    web.started = now()
    web.browser = await chromium.launch({ headless: false, channel, args: DRAWN_BY })
    const shown = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }
    const context = await web.browser.newContext({ ...shown, ignoreHTTPSErrors: true, serviceWorkers: 'block' })
    web.page = await context.newPage()
    web.first = now()
    web.page.setDefaultTimeout(180_000)
    web.page.on('requestfailed', (asked) => {
      const { hostname } = new URL(asked.url())
      if (hostname !== '127.0.0.1') (NUMBERS['did not answer'] ??= {})[hostname] ??= asked.failure()?.errorText
    })
    web.gone = new Promise((_, lose) => {
      web.page.on('crash', () => lose(new Lost('the page crashed')))
      web.browser.on('disconnected', () => lose(new Lost(web.killed ?? 'the browser ended')))
    })
    web.gone.catch(() => {})
    web.system = await web.browser.newBrowserCDPSession()
    await web.processes()
    return web
  }

  async open(address) {
    await this.trace()
    // The app answers `load` before it has read the document.
    await this.page.goto(address)
    await this.processes()
  }

  /** Waits for the document to be there, and says what the app said if it does not come. */
  async holds(name, limit = 180) {
    const end = now() + 1000 * limit
    const holds = (asked) => globalThis.pairdraw?.getStore?.().state.documentName === asked
    while (!(await this.alive(this.page.evaluate(holds, name).catch(() => false)))) {
      if (now() > end) {
        const said = await this.alive(this.page.evaluate(() => document.body.innerText.slice(-300)))
        throw new Lost(`${name} was not opened within ${limit} s: ${said}`)
      }
      await sleep(100)
    }
  }

  /** The answer, or the reason why none will come. */
  alive(answer) {
    return Promise.race([answer, this.gone])
  }

  // -- what it costs
  async processes() {
    const { processInfo } = await this.system.send('SystemInfo.getProcessInfo')
    const pages = processInfo.filter(({ type }) => type === 'renderer').sort((a, b) => b.cpuTime - a.cpuTime)
    this.all = processInfo.map(({ id }) => id)
    this.own = { page: pages[0]?.id, gpu: processInfo.find(({ type }) => type === 'GPU')?.id }
    this.main = processInfo.find(({ type }) => type === 'browser').id
  }

  /** Seconds of processor time of the whole browser. A process that ended counts no more. */
  used() {
    let ticks = 0
    for (const id of this.all) {
      const said = read(`/proc/${id}/stat`)
      const fields = said.slice(said.lastIndexOf(')') + 2).split(' ')
      if (said) ticks += Number(fields[11]) + Number(fields[12])
    }
    return ticks / 100
  }

  memory() {
    const share = (id) => (Number(/^Pss:\s+(\d+)/m.exec(read(`/proc/${id}/smaps_rollup`))?.[1] ?? 0) * 1024) / 1e6
    const [page, gpu] = [share(this.own.page), share(this.own.gpu)]
    if (!page || !gpu) throw new Lost('the system does not say how much memory the page or the GPU process has')
    return { page, gpu, own: page + gpu, all: this.all.reduce((sum, id) => sum + share(id), 0) }
  }

  memoryInUse() {
    const pages = (id) => Number(read(`/proc/${id}/statm`).split(' ')[1] ?? 0)
    return ((pages(this.own.page) + pages(this.own.gpu)) * 4096) / 1e6
  }

  /** Notes the most memory in use from now on, and ends the browser at the limit. */
  guard(limit = Infinity) {
    this.most = 0
    this.watcher = setInterval(() => {
      this.most = Math.max(this.most, this.memoryInUse())
      if (this.most <= limit || this.killed) return
      this.killed = `at the limit of ${limit} MB`
      process.kill(this.main, 'SIGKILL')
    }, 50)
  }

  // -- pictures
  trace() {
    const categories = ['disabled-by-default-devtools.timeline.frame', 'loading']
    return this.browser.startTracing(this.page, { categories })
  }

  /** Waits until the browser has rested for that long. */
  async rest(still = 0.4, limit = 60) {
    const began = now()
    const samples = [[began, this.used()]]
    while (now() - began < 1000 * limit) {
      await this.alive(sleep(20))
      const at = now()
      samples.push([at, this.used()])
      while (samples.length > 2 && at - samples[1][0] >= 1000 * still) samples.shift()
      const [from, before] = samples[0]
      if (at - from >= 1000 * still && samples.at(-1)[1] - before < (0.3 * (at - from)) / 1000) return at
    }
    throw new Lost(`the browser was busy for ${limit} s`)
  }

  /**
   * Ends the trace once the browser rests and no picture came for that long either. With a caret that `blinks`, only the
   * rest counts. Gives the moments of all pictures and of the last that belongs to the work before.
   */
  async pictures({ still = 0.4, limit = 60, blinks = false } = {}) {
    let end = await this.rest(still, limit)
    await this.alive(sleep(1000 * (still + 1)))
    const over = now()
    const { traceEvents } = JSON.parse(await this.alive(this.browser.stopTracing()))
    const ends = traceEvents.filter(({ name, ph, pid }) => name === PRESENTED && ph === 'e' && pid === this.own.page)
    const seen = [...new Set(ends.map(({ ts }) => ts / 1000))].sort((a, b) => a - b)
    const until = (limit) => seen.findLast((at) => at <= limit)
    let last = until(end)
    while (!blinks && last !== undefined && end - last < 1000 * still) {
      end = last + 1000 * still
      if (end > over) throw new Lost('pictures went on while the browser rested')
      last = until(end)
    }
    const paint = traceEvents.find(({ name, pid }) => name === 'firstContentfulPaint' && pid === this.own.page)
    return { seen, last, paint: paint && paint.ts / 1000 }
  }

  /** Where the marked layer is in the window. */
  async mark(folder) {
    const picture = join(folder, 'screen.png')
    await this.page.screenshot({ path: picture })
    const box = scenes('scenes.mark_on_screen(sys.argv[1])', picture)
    if (!box) throw new Lost('the marked layer is not on the screen')
    return box
  }

  /** Shows, beside the numbers, that the document was there and not the wait for it. */
  shot(name) {
    return this.alive(this.page.screenshot({ path: join(SAID, `web-${name}.png`) }))
  }

  // -- input
  async click(x, y) {
    await this.page.mouse.move(x, y)
    await sleep(50)
    await this.page.mouse.down()
    await sleep(30)
    await this.page.mouse.up()
    await sleep(50)
  }

  /** Input goes out at its own pace, not at the page's; `arrived` waits for all of it. */
  send(act) {
    const sent = Promise.resolve(act)
    sent.catch(() => {})
    this.sent.push(sent)
  }

  arrived() {
    return this.alive(Promise.all(this.sent.splice(0)))
  }

  key(combo) {
    return this.page.keyboard.press(combo)
  }

  wheel(notches) {
    return this.page.mouse.wheel(0, -notches * NOTCH)
  }

  /** The time until the file that this gives is written. */
  async download(act) {
    // Without the picker for a place the app downloads, as in browsers that have none.
    await this.page.evaluate(() => (window.showSaveFilePicker = undefined))
    const comes = this.page.waitForEvent('download')
    comes.catch(() => {})
    const at = now()
    await this.alive(act())
    const file = await this.alive(comes)
    if (!statSync(await this.alive(file.path())).size) throw new Lost(`${file.suggestedFilename()} is empty`)
    return now() - at
  }

  async close() {
    clearInterval(this.watcher)
    if (this.browser.isConnected()) await this.browser.close()
  }
}

function read(path) {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return '' // The process ended.
  }
}

async function using(channel, act) {
  const web = await Web.start(channel)
  try {
    await act(web)
  } finally {
    await web.close()
  }
}

/** What the browser takes with nothing in it, and what draws. */
const empty = (channel) =>
  using(channel, async (web) => {
    await sleep(3000)
    await web.processes()
    const { own, all } = web.memory()
    note('an empty page: memory of its own, MB', own)
    note('an empty page: all of the browser, MB', all)
    NUMBERS['drawn by'] = await web.page.evaluate(() => {
      const drawing = document.createElement('canvas').getContext('webgl2')
      const asked = drawing?.getExtension('WEBGL_debug_renderer_info')
      return asked ? drawing.getParameter(asked.UNMASKED_RENDERER_WEBGL) : 'nothing: no WebGL'
    })
    NUMBERS.browser = web.browser.version()
    console.log(`Chromium ${NUMBERS.browser}, drawn by ${NUMBERS['drawn by']}`)
  })

function noteMemory(web, what, when) {
  const { page, gpu, own, all } = web.memory()
  note(`${what}: memory of its own${when}, MB`, own)
  note(`${what}: the page's process alone, MB`, page)
  note(`${what}: the GPU process alone, MB`, gpu)
  note(`${what}: all of the browser, MB`, all)
  note(`${what}: above an empty page, MB`, all - median(NUMBERS['an empty page: all of the browser, MB']))
}

const start = (site, channel) =>
  using(channel, async (web) => {
    await web.open(site.link())
    const { last, paint } = await web.pictures({ still: CARET })
    note('start: the browser alone, ms', web.first - web.started)
    note('start: first picture, ms', paint - web.started)
    note('start: ready, ms', last - web.started)
    await sleep(10_000)
    await web.processes()
    const [before, at] = [web.used(), now()]
    await sleep(10_000)
    note('idle: processor, % of a core', (100_000 * (web.used() - before)) / (now() - at))
    noteMemory(web, 'idle', '')
    note('idle: memory in use, MB', web.memoryInUse())
  })

const files = (site, channel, name) =>
  using(channel, async (web) => {
    web.guard()
    await web.open(site.link(FILES[name]))
    await web.holds(basename(FILES[name], '.fig'))
    const { last } = await web.pictures({ still: 1, limit: 180 })
    note(`${name}: first page visible after a start with it, ms`, last - web.started)
    await web.processes()
    noteMemory(web, name, ' when open')
    note(`${name}: most memory in use, MB`, web.most)
    await sleep(5000)
    noteMemory(web, name, ' 5 s later')
    await web.shot(name)
    await web.key('r')
    await web.page.mouse.move(580, 360)
    await sleep(50)
    await web.page.mouse.down()
    for (let step = 1; step <= 20; step++) {
      await web.page.mouse.move(580 + 6 * step, 360 + 4 * step)
      await sleep(10)
    }
    await web.page.mouse.up()
    await web.rest(0.7)
    note(`${name}: saved, ms`, await web.download(() => web.key('Control+s')))
    // The web app has no server to ask, so the app's own export is called.
    for (const kind of ['PNG', 'SVG', 'PDF']) {
      const act = (format) => {
        const store = globalThis.pairdraw.getStore()
        const [nodeId] = store.graph.getNode(store.state.currentPageId).childIds
        return store.exportTarget({ scope: 'node', nodeId }, format, { scale: 1 })
      }
      const took = await web.download(() => web.page.evaluate(act, kind.toLowerCase()))
      note(`${name}: first layer as ${kind}, ms`, took)
    }
  })

/** Input at the pace of a mouse, and the time from one picture to the next. */
async function during(web, what, act, seconds = 3, every = 8) {
  await web.rest()
  await web.trace()
  const begin = now()
  for (let step = 0; now() - begin < 1000 * seconds; ) {
    web.send(act(step))
    step++
    await sleep(Math.max(0, begin + step * every - now()))
  }
  const end = now()
  await web.arrived()
  const { seen, last } = await web.pictures({ limit: 120 })
  const shown = [begin, ...seen.filter((at) => at >= begin && at <= Math.max(end, last))]
  const gaps = shown.slice(1).map((at, index) => at - shown[index])
  if (!gaps.length) throw new Lost(`${what}: no picture`)
  note(`${what}: pictures a second`, shown.slice(1).filter((at) => at <= end).length / seconds)
  for (const part of [50, 95, 99]) note(`${what}: p${part}, ms`, percentile(gaps, part / 100))
  note(`${what}: longest, ms`, Math.max(...gaps))
}

const frames = (site, channel, count, folder) =>
  using(channel, async (web) => {
    const source = scenes('scenes.many_layers(sys.argv[1], int(sys.argv[2]))', join(folder, `${count}.pen`), `${count}`)
    const { mouse, keyboard } = web.page
    const name = `${count} layers`
    const notch = (step) => web.wheel(Math.floor(step / 60) % 2 ? 1 : -1)
    await web.open(site.link(source))
    await web.holds(`${count}`, 120)
    await web.pictures({ still: 1, limit: 120 })
    await web.key('Shift+1')
    await web.rest(0.6)
    let box = await web.mark(folder)
    let [x, y] = [(box[0] + box[2]) >> 1, (box[1] + box[3]) >> 1]
    await mouse.move(x, y)
    await during(web, `${name}, pan`, (step) => step % 4 || notch(step))
    await web.key('Shift+1')
    await web.rest(0.5)
    await mouse.move(x, y)
    await keyboard.down('Control')
    await during(web, `${name}, zoom`, (step) => step % 6 || notch(step))
    await keyboard.up('Control')
    await web.key('Shift+1')
    await web.rest(0.5)
    await web.click(x, y)
    await web.key('Shift+2')
    await web.rest(0.6)
    // A selected layer shows its colour in the panels too.
    await web.key('Escape')
    await web.rest(0.6)
    box = await web.mark(folder)
    ;[x, y] = [(box[0] + box[2]) >> 1, (box[1] + box[3]) >> 1]
    await web.click(x, y)
    await web.rest(0.6)
    const before = await marked(web)
    await mouse.move(x, y)
    await mouse.down()
    await during(web, `${name}, drag`, (step) => mouse.move(x + (step % 160), y + (step % 90)))
    await mouse.up()
    const dragged = await marked(web)
    if (dragged.x === before.x || dragged.width !== before.width) throw new Lost('the drag did not move the layer')
    await web.key('Control+z')
    await web.rest(0.5, 120)
    await mouse.move(box[2], box[3])
    await mouse.down()
    await during(web, `${name}, resize`, (step) => mouse.move(box[2] + (step % 160), box[3] + (step % 90)))
    await mouse.up()
    if ((await marked(web)).width === before.width) throw new Lost('the layer kept its size')
    await web.key('Control+z')
    await web.rest(0.5, 120)
    await typing(web, name, x, y)
  })

function marked(web) {
  const find = () => {
    const { graph, state } = globalThis.pairdraw.getStore()
    const node = graph.getChildren(state.currentPageId).find(({ name }) => name === 'Mark')
    return { x: node.x, width: node.width }
  }
  return web.page.evaluate(find)
}

/** From the press of a key until the letter stands on the screen. */
async function typing(web, name, x, y) {
  await web.key('Escape')
  await web.key('Escape')
  await web.key('t')
  await web.click(x, y)
  await web.rest(0.5)
  await web.trace()
  const pressed = []
  for (const letter of 'the quick brown fox jumps over the lazy dog and runs'.repeat(2)) {
    pressed.push(now())
    web.send(web.key(letter === ' ' ? 'Space' : letter))
    await sleep(Math.max(0, pressed.at(-1) + 120 - now()))
  }
  await web.arrived()
  const { seen, last } = await web.pictures({ limit: 120, blinks: true })
  const waits = pressed.map((press) => (seen.find((at) => at > press) ?? last) - press)
  for (const part of [50, 95, 99]) note(`${name}, typing: p${part}, ms`, percentile(waits, part / 100))
  note(`${name}, typing: longest, ms`, Math.max(...waits))
  const written = () => {
    const { graph, state } = globalThis.pairdraw.getStore()
    return graph.getChildren(state.currentPageId).some(({ text }) => text?.includes('the quick brown fox jumps'))
  }
  if (!(await web.page.evaluate(written))) throw new Lost('the typed text is not in the document')
}

/** The largest file, with an end to the memory it may take. */
const big = (site, channel, limit) =>
  using(channel, async (web) => {
    await web.open(site.link())
    await web.pictures({ still: CARET })
    await web.processes()
    await web.page.evaluate(() => (window.showOpenFilePicker = undefined))
    const asks = web.page.waitForEvent('filechooser')
    await web.key('Control+o')
    const chooser = await asks
    await web.trace()
    web.guard(limit)
    const at = now()
    let how = 'opened'
    try {
      await web.alive(chooser.setFiles(BIG))
      await web.holds(basename(BIG, '.fig'), 300)
      const { last } = await web.pictures({ still: 1, limit: 300 })
      note('nuxtui: first page visible, ms', last - at)
      noteMemory(web, 'nuxtui', ' when open')
      await web.shot('nuxtui')
    } catch (error) {
      how = `stopped after ${((now() - at) / 1000).toFixed(0)} s: ${error.message}`
    }
    note('nuxtui: most memory in use, MB', web.most)
    NUMBERS['nuxtui: how it ended'] = how
    console.log(how)
  })

async function main() {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      runs: { type: 'string', default: '5' },
      only: { type: 'string', default: 'start,files,frames,big' },
      layers: { type: 'string', default: '100,1000,10000' },
      files: { type: 'string', default: Object.keys(FILES).join() },
      'limit-mb': { type: 'string', default: '8000' },
      /** `chrome` takes the installed Chrome in place of Playwright's Chromium. */
      channel: { type: 'string', default: process.env.CHANNEL }
    }
  })
  const [dist = process.env.WEB, output = join(SAID, 'measured-web.json')] = positionals
  const { channel } = values
  const parts = values.only.split(',')
  const shared = mkdtempSync(join(tmpdir(), 'pdweb-'))
  const site = new Site(resolve(dist), shared)
  await site.listen()
  const jobs = [['an empty page', () => empty(channel)]]
  for (let run = 0; run < Number(values.runs); run++) {
    if (parts.includes('start')) jobs.push(['start', () => start(site, channel)])
    if (parts.includes('files'))
      for (const name of values.files.split(',')) jobs.push([name, () => files(site, channel, name)])
    if (parts.includes('frames'))
      for (const count of values.layers.split(',').map(Number))
        jobs.push([`${count} layers`, (folder) => frames(site, channel, count, folder)])
  }
  if (parts.includes('big')) jobs.push(['nuxtui', () => big(site, channel, Number(values['limit-mb']))])
  const failed = []
  for (const [name, job] of jobs) {
    const folder = mkdtempSync(join(tmpdir(), 'pdmeasure-'))
    try {
      await job(folder)
    } catch (error) {
      failed.push(`${name}: ${error.name}: ${error.message}`)
      console.log('FAILED', failed.at(-1))
    }
    rmSync(folder, { recursive: true, force: true })
  }
  site.server.close()
  rmSync(shared, { recursive: true, force: true })
  const summary = {}
  for (const [what, value] of Object.entries(NUMBERS)) {
    const worst = what.includes('a second') ? Math.min : Math.max
    summary[what] = Array.isArray(value)
      ? { median: median(value), worst: worst(...value), runs: value.length }
      : typeof value === 'object'
        ? Object.entries(value).join(' ')
        : value
  }
  writeFileSync(output, JSON.stringify({ summary, values: NUMBERS, failed }, null, 1))
  console.log(`\n${''.padEnd(58)}${'median'.padStart(10)}${'worst'.padStart(10)}${'runs'.padStart(6)}`)
  for (const [what, value] of Object.entries(summary)) {
    const row = typeof value === 'object' && [value.median.toFixed(1), value.worst.toFixed(1)]
    if (row) console.log(what.padEnd(58) + row.map((one) => one.padStart(10)).join('') + `${value.runs}`.padStart(6))
    else console.log(`${what.padEnd(58)} ${value}`)
  }
  process.exit(failed.length ? 1 : 0)
}

await main()
