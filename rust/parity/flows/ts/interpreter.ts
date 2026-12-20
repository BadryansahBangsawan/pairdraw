import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import type { Page } from '@playwright/test'
import { canonicalDump, type NodeDetail, type RawDocument, type TreeEntry } from './dump'
import { playwrightModifier, tinykeysToPlaywright, toPlaywrightKey } from './keys'
import type { Checkpoint, Flow, Modifier, PointerAction, Step, Viewport } from './schema'

const BOOT_WAIT_MS = 60_000

/**
 * The app's test API and store surface the interpreter reads. `src/global.d.ts` owns the app's
 * typing; the flow harness lives outside the app's tsconfig project, so it names what it uses.
 */
interface FlowStore {
  state: {
    panX: number
    panY: number
    zoom: number
    pageColor: { r: number; g: number; b: number; a: number }
    selectedIds: Set<string>
    currentPageId: string
    documentName?: string
    preparation: unknown
  }
  graph: {
    nodes: { size: number }
    getPages(): Array<{ childIds: string[] }>
    getNode?: (id: string) => { styleRuns?: unknown } | undefined
  }
  renderer?: { ck: unknown } | null
  setPageColor(color: { r: number; g: number; b: number; a: number }): void
  markDocumentSaved(): void
  requestRepaint(): void
  saveFigFileAs(): Promise<unknown>
  exportSelection(scale: number, format: string): Promise<unknown>
}

interface FlowWindow {
  pairdraw?: {
    getStore?: () => FlowStore
    test?: { navigation?: { waitForSettlement?: () => Promise<void> } }
  }
  showSaveFilePicker?: unknown
}

type AriaRole = Parameters<Page['getByRole']>[0]

/** Waits for the editor to be ready, as `CanvasHelper.waitForInit` does with the panel closed. */
export async function waitForEditor(page: Page): Promise<void> {
  await page
    .getByTestId('canvas-element')
    .and(page.locator('[data-ready="1"]'))
    .waitFor({ timeout: BOOT_WAIT_MS })
  await page.getByTestId('canvas-loading').waitFor({ state: 'hidden', timeout: BOOT_WAIT_MS })
  await page.locator('#loader').waitFor({ state: 'detached', timeout: BOOT_WAIT_MS })
  await useLightPage(page)
}

/**
 * Canvas specs draw on Figma's light page (`tests/helpers/canvas.ts` `useLightPage`): the app runs
 * in its dark theme, where a fresh document starts on Figma's dark page, so a fresh document is
 * switched back and marked saved.
 */
async function useLightPage(page: Page): Promise<void> {
  await page.evaluate(() => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) return
    const pages = store.graph.getPages()
    const [first] = pages
    const darkDefault = 0x1e / 255
    const { r, g, b } = store.state.pageColor
    const fresh =
      pages.length === 1 &&
      first.childIds.length === 0 &&
      [r, g, b].every((c) => c === darkDefault)
    if (!fresh) return
    store.setPageColor({ r: 0.96, g: 0.96, b: 0.96, a: 1 })
    store.markDocumentSaved()
  })
}

/**
 * Pins the id session (`packages/scene-graph/src/ids.ts`) to the flow's session. The module is
 * loaded by its Vite URL, the same module instance the app imported, so every id the app mints
 * after this carries the fixed session. A static import cannot work: the module must load inside
 * the page's own module graph.
 */
async function fixIdSession(page: Page, sessionId: number): Promise<void> {
  const applied = await page.evaluate(async (id) => {
    const moduleUrl = '/packages/scene-graph/src/ids.ts'
    const ids = (await import(/* @vite-ignore */ moduleUrl)) as {
      setIdSession?: (session: number) => number
    }
    if (typeof ids.setIdSession !== 'function') return false
    ids.setIdSession(id)
    return true
  }, sessionId)
  if (!applied) throw new Error('setIdSession is not reachable at /packages/scene-graph/src/ids.ts')
}

async function setViewport(page: Page, viewport: Viewport): Promise<void> {
  await page.evaluate(
    ({ pan, zoom }) => {
      const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
      const store = api.pairdraw?.getStore?.()
      if (!store) throw new Error('Pairdraw store not initialized')
      store.state.panX = pan[0]
      store.state.panY = pan[1]
      store.state.zoom = zoom
      store.requestRepaint()
    },
    { pan: viewport.pan, zoom: viewport.zoom }
  )
}

/** Two animation frames; the canvas has drawn the last step's state. */
async function settle(page: Page): Promise<void> {
  await page.evaluate(() => new Promise(requestAnimationFrame))
  await page.evaluate(() => new Promise(requestAnimationFrame))
}

/** Maps a scene point to page pixels through the app's current viewport, as `screenPositionOf` does. */
async function sceneToScreen(page: Page, point: [number, number]): Promise<{ x: number; y: number }> {
  return page.evaluate(([sx, sy]) => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const canvas = document.querySelector('[data-test-id="scene-canvas-element"]')
    if (!canvas) throw new Error('scene canvas not found')
    const box = canvas.getBoundingClientRect()
    const { panX, panY, zoom } = store.state
    return {
      x: Math.round(box.x + panX + sx * zoom),
      y: Math.round(box.y + panY + sy * zoom)
    }
  }, point)
}

async function withModifiers(page: Page, mods: Modifier[] | undefined, run: () => Promise<void>): Promise<void> {
  const held = (mods ?? []).map(playwrightModifier)
  for (const modifier of held) await page.keyboard.down(modifier)
  try {
    await run()
  } finally {
    for (const modifier of [...held].reverse()) await page.keyboard.up(modifier)
  }
}

async function runPointer(page: Page, action: PointerAction): Promise<void> {
  if ('click' in action) {
    const point = await sceneToScreen(page, action.click)
    const button = action.button ?? 'left'
    await withModifiers(page, action.mods, async () => {
      await page.mouse.move(point.x, point.y)
      await page.mouse.down({ button })
      await page.mouse.up({ button })
    })
    return
  }
  if ('doubleClick' in action) {
    const point = await sceneToScreen(page, action.doubleClick)
    await withModifiers(page, action.mods, async () => {
      await page.mouse.dblclick(point.x, point.y)
    })
    return
  }
  if ('drag' in action) {
    const from = await sceneToScreen(page, action.drag[0])
    const to = await sceneToScreen(page, action.drag[1])
    await withModifiers(page, action.mods, async () => {
      await page.mouse.move(from.x, from.y)
      await page.mouse.down()
      await page.mouse.move(to.x, to.y, { steps: action.steps ?? 10 })
      await page.mouse.up()
    })
    return
  }
  if ('move' in action) {
    const point = await sceneToScreen(page, action.move)
    await page.mouse.move(point.x, point.y)
    return
  }
  const point = await sceneToScreen(page, action.wheel.at)
  await withModifiers(page, action.wheel.mods, async () => {
    await page.mouse.move(point.x, point.y)
    await page.mouse.wheel(action.wheel.dx, action.wheel.dy)
  })
}

/**
 * Runs an `EditorCommandId` the way the keyboard does: through its registered keybinding. The
 * metadata module is loaded by its Vite URL inside the page, which a static import cannot reach.
 */
async function runCommand(page: Page, command: string): Promise<void> {
  const keybinding = await page.evaluate(async (id) => {
    const moduleUrl = '/packages/vue/src/editor/commands/registry.ts'
    const registry = (await import(/* @vite-ignore */ moduleUrl)) as {
      EDITOR_COMMAND_METADATA: Record<string, { keybinding?: string | string[] }>
    }
    const entry = registry.EDITOR_COMMAND_METADATA[id]
    if (!entry) throw new Error(`Unknown editor command "${id}"`)
    const binding = entry.keybinding
    return Array.isArray(binding) ? binding[0] : binding
  }, command)
  if (!keybinding) {
    throw new Error(`Editor command "${command}" has no keybinding; use a menu step instead`)
  }
  await page.keyboard.press(tinykeysToPlaywright(keybinding))
}

async function runMenu(page: Page, path: string[]): Promise<void> {
  const [top, ...rest] = path
  await page.getByTestId('app-main-menu').click()
  await page.getByRole('menuitem', { name: top, exact: true }).click()
  await page.getByRole('menu', { name: top, exact: true }).waitFor({ state: 'visible' })
  for (const label of rest) {
    await page.getByRole('menuitem', { name: label, exact: true }).click()
  }
}

async function runField(page: Page, field: { region: string; label: string; value: string | number }): Promise<void> {
  const region = page.getByRole('region', { name: field.region, exact: true })
  const control = region.getByLabel(field.label, { exact: true }).first()
  if (await control.evaluate((element) => element.matches('input, textarea, [contenteditable="true"]'))) {
    await control.fill(String(field.value))
    await control.press('Enter')
    await control.blur()
    return
  }
  // A composite number field exposes a role=spinbutton root and turns into an input when clicked.
  await control.click()
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.type(String(field.value))
  await page.keyboard.press('Enter')
  await control.blur()
}

/** Runs a store download (save or export) and returns its bytes. */
async function captureDownload(page: Page, trigger: () => Promise<void>): Promise<Buffer> {
  const downloadPromise = page.waitForEvent('download')
  await trigger()
  const download = await downloadPromise
  const path = await download.path()
  if (!path) throw new Error(`download ${download.suggestedFilename()} has no file path`)
  return readFile(path)
}

async function reopenFile(page: Page, name: string, bytes: Buffer): Promise<void> {
  const base64 = bytes.toString('base64')
  await page.evaluate(
    async ({ fileName, data }) => {
      const binary = atob(data)
      const content = new Uint8Array(binary.length)
      for (let i = 0; i < binary.length; i++) content[i] = binary.charCodeAt(i)
      const tabsUrl = '/src/app/tabs/index.ts'
      const tabs = (await import(/* @vite-ignore */ tabsUrl)) as {
        openFileInNewTab: (file: File) => Promise<unknown>
      }
      await tabs.openFileInNewTab(new File([content], fileName))
    },
    { fileName: name, data: base64 }
  )
  await page.waitForFunction(
    (expected) => {
      const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
      const store = api.pairdraw?.getStore?.()
      if (!store) return false
      const base = expected.replace(/\.[^.]+$/, '')
      return store.state.documentName === base && store.graph.nodes.size > 0 && !store.state.preparation
    },
    name,
    { timeout: 30_000 }
  )
}

/**
 * Reads `tree --json` and `node --json` from the live app through the same RPC commands the CLI
 * runs (`executeRPCCommand`), loaded in the page by its Vite URL.
 */
async function documentSnapshot(page: Page): Promise<RawDocument> {
  return page.evaluate(async () => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const rpcUrl = '/packages/core/src/rpc/index.ts'
    const rpc = (await import(/* @vite-ignore */ rpcUrl)) as {
      executeRPCCommand: (graph: unknown, name: string, args: unknown) => unknown
    }
    const result = rpc.executeRPCCommand(store.graph, 'tree', {}) as {
      page: { id: string; name: string; type: string }
      children: TreeEntry[]
    }
    const nodes: NodeDetail[] = []
    const walk = (entries: TreeEntry[]): void => {
      for (const entry of entries) {
        const detail = rpc.executeRPCCommand(store.graph, 'node', { id: entry.id }) as NodeDetail
        // `node --json` omits character style runs; the flow dump compares them for range edits.
        const source = store.graph.getNode?.(entry.id)
        if (Array.isArray(source?.styleRuns) && source.styleRuns.length > 0) {
          detail.styleRuns = source.styleRuns
        }
        nodes.push(detail)
        if (entry.children) walk(entry.children)
      }
    }
    walk(result.children)
    return {
      page: result.page,
      tree: result.children,
      nodes,
      selection: [...store.state.selectedIds]
    }
  })
}

/**
 * The renderer's CPU raster of the visible canvas (`renderRegionToImage`), not a browser
 * screenshot: the same CPU path ADR-061 compares with the native renderer. The visible scene
 * bounds come from the canvas element's CSS size, the view's pan and zoom, and the flow's device
 * scale factor; the image omits DOM chrome and overlays.
 */
async function captureCanvas(page: Page, deviceScale: number): Promise<Buffer> {
  await settle(page)
  const base64 = await page.evaluate(async (scale) => {
    const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
    const store = api.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    if (!store.renderer) throw new Error('Pairdraw renderer not initialized')
    const canvas = document.querySelector('[data-test-id="scene-canvas-element"]')
    if (!canvas) throw new Error('scene canvas not found')
    const box = canvas.getBoundingClientRect()
    const { panX, panY, zoom, pageColor, currentPageId } = store.state
    const bounds = {
      minX: -panX / zoom,
      minY: -panY / zoom,
      maxX: (box.width - panX) / zoom,
      maxY: (box.height - panY) / zoom
    }
    // Loaded by its Vite URL: a static import would resolve in Node, not the page's module graph.
    const raster = (await import(/* @vite-ignore */ '/packages/core/src/io/formats/raster/index.ts')) as {
      renderRegionToImage: (
        ck: unknown,
        graph: unknown,
        pageId: string,
        bounds: { minX: number; minY: number; maxX: number; maxY: number },
        scale: number,
        options: { pageColor: unknown }
      ) => Promise<Uint8Array | null>
    }
    const bytes = await raster.renderRegionToImage(
      store.renderer.ck,
      store.graph,
      currentPageId,
      bounds,
      scale * zoom,
      { pageColor }
    )
    if (!bytes) throw new Error('renderRegionToImage produced no image')
    let binary = ''
    for (const byte of bytes) binary += String.fromCharCode(byte)
    return btoa(binary)
  }, deviceScale)
  return Buffer.from(base64, 'base64')
}

interface StepContext {
  page: Page
  outDir: string
  scale: number
  counts: Record<Checkpoint, number>
  written: Set<string>
}

async function expectCheckpoints(context: StepContext, checkpoints: Checkpoint[]): Promise<void> {
  const { page, outDir, scale, counts, written } = context
  for (const checkpoint of checkpoints) {
    if (checkpoint === 'doc') {
      await settle(page)
      const raw = await documentSnapshot(page)
      const index = ++counts.doc
      await writeFile(join(outDir, `doc-${index}.json`), canonicalDump(raw))
    } else if (checkpoint === 'canvas') {
      const index = ++counts.canvas
      await writeFile(join(outDir, `canvas-${index}.png`), await captureCanvas(page, scale))
    } else {
      counts.file++
      if (written.size === 0) throw new Error('expect: file before any save or export wrote a file')
    }
  }
}

async function executeStep(context: StepContext, step: Step): Promise<void> {
  const { page, outDir } = context
  if ('key' in step) {
    await page.keyboard.press(toPlaywrightKey(step.key))
  } else if ('pointer' in step) {
    await runPointer(page, step.pointer)
  } else if ('command' in step) {
    await runCommand(page, step.command)
  } else if ('menu' in step) {
    await runMenu(page, step.menu)
  } else if ('field' in step) {
    await runField(page, step.field)
  } else if ('click' in step) {
    const control = page.getByRole(step.click.role as AriaRole, {
      name: step.click.label,
      exact: true
    })
    await (step.click.nth === undefined ? control.first() : control.nth(step.click.nth)).click()
  } else if ('type' in step) {
    await page.keyboard.type(step.type)
  } else if ('save' in step) {
    const bytes = await captureDownload(page, async () => {
      await page.evaluate(async (fileName) => {
        const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
        // No native picker in the browser test: the prompt names the file, and the app downloads it.
        api.showSaveFilePicker = undefined
        window.prompt = () => fileName
        const store = api.pairdraw?.getStore?.()
        if (!store) throw new Error('Pairdraw store not initialized')
        await store.saveFigFileAs()
      }, step.save.as)
    })
    await mkdir(join(outDir, 'files'), { recursive: true })
    await writeFile(join(outDir, 'files', step.save.as), bytes)
    context.written.add(step.save.as)
  } else if ('reopen' in step) {
    const bytes = await readFile(join(outDir, 'files', step.reopen))
    await reopenFile(page, step.reopen, bytes)
  } else if ('export' in step) {
    const bytes = await captureDownload(page, async () => {
      await page.evaluate(
        async ({ format, scale }) => {
          const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
          const store = api.pairdraw?.getStore?.()
          if (!store) throw new Error('Pairdraw store not initialized')
          await store.exportSelection(scale, format)
        },
        { format: step.export.format, scale: step.export.scale ?? 1 }
      )
    })
    const name = step.export.as ?? `export.${step.export.format}`
    await mkdir(join(outDir, 'files'), { recursive: true })
    await writeFile(join(outDir, 'files', name), bytes)
    context.written.add(name)
  } else if ('wait' in step) {
    if (step.wait === 'render') {
      await settle(page)
    } else if (step.wait === 'autosave') {
      await page.waitForTimeout(3500)
      await settle(page)
    } else if (step.wait === 'settle') {
      const settled = await page.evaluate(async () => {
        const api = window as unknown as FlowWindow // the app's test API, outside this project's src typings
        const navigation = api.pairdraw?.test?.navigation
        if (typeof navigation?.waitForSettlement !== 'function') return false
        await navigation.waitForSettlement()
        return true
      })
      if (!settled) await settle(page)
    } else {
      await page.waitForTimeout(step.wait)
    }
  } else {
    const checkpoints = Array.isArray(step.expect) ? step.expect : [step.expect]
    await expectCheckpoints(context, checkpoints)
  }
}

/** Boots the flow's page, runs its steps and writes its checkpoints into `outDir`. */
export async function runFlow(page: Page, flow: Flow, outDir: string): Promise<void> {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })

  const url = flow.chrome ? '/?test&no-rulers' : '/?test&no-chrome&no-rulers'
  await page.goto(url, { waitUntil: 'domcontentloaded' })
  await waitForEditor(page)

  if (flow.fixture !== 'empty') {
    const fixturePath = resolve(import.meta.dirname, '../../fixtures', flow.fixture)
    const bytes = await readFile(fixturePath)
    await reopenFile(page, flow.fixture.split('/').at(-1) ?? flow.fixture, bytes)
  }

  await fixIdSession(page, flow.id_session)
  await setViewport(page, flow.viewport)

  await mkdir(outDir, { recursive: true })
  const context: StepContext = {
    page,
    outDir,
    scale: flow.viewport.scale,
    counts: { doc: 0, canvas: 0, file: 0 },
    written: new Set<string>()
  }

  for (const [index, step] of flow.steps.entries()) {
    try {
      await executeStep(context, step)
      await settle(page)
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error)
      throw new Error(`${flow.id} step ${index + 1} (${JSON.stringify(step)}): ${detail}`, { cause: error })
    }
  }

  if (errors.length > 0) {
    throw new Error(`${flow.id}: browser errors:\n${errors.join('\n')}`)
  }
}

