/**
 * Parity driver for `src/app/editor/clipboard/**` (lane U6L, milestone 4).
 *
 * One async entry `runAppClipboardScript(script)` takes a JSON script and returns a JSON result.
 * Each op calls the TS function at `003ed1ce49` with fake editor/store/clipboard seams and records
 * what it called and the toasts it showed; `rust/app-clipboard-rs/src/port.rs` implements the same
 * script over `rust/shared/app-clipboard` with the matching fake seams.
 *
 * The script is the protocol: string fields are read as strings (never coerced), numbers as
 * numbers, and the web-capture, clipboard-conflict-plan and native-clipboard dependencies are
 * seams, so a perturbed script behaves the same on both sides.
 */
// @ts-nocheck
import { plugin } from './tauri-stub.mjs'
import { takeToasts, resetToasts } from './ui-stub.mjs'
import { CodeTooLargeError } from './dom-css-stub.mjs'
import { setPlanOverride } from './core-stub.mjs'
import { setCodeBuilder } from './code-styler-stub.mjs'
import {
  realHasWebContent,
  realReadWebCaptureClipboard,
  realSanitizeWebHTML,
  realWebCaptureDesignDocument,
  setWebSeam,
} from './web-capture-stub.mjs'

if (!('window' in globalThis)) {
  globalThis.window = { __TAURI_INTERNALS__: {} }
} else if (!('__TAURI_INTERNALS__' in globalThis.window)) {
  globalThis.window.__TAURI_INTERNALS__ = {}
}

const asObject = (value) =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? value : {}
const text = (value) => (typeof value === 'string' ? value : '')
const list = (value) => (Array.isArray(value) ? value : [])
const strings = (value) => list(value).filter((item) => typeof item === 'string')
const numberOr = (value, fallback) =>
  typeof value === 'number' && Number.isFinite(value) ? value : fallback
const numberOrNaN = (value) => (typeof value === 'number' ? value : Number.NaN)
const truthy = (value) => {
  if (value === undefined || value === null || value === false || value === 0 || value === '') {
    return false
  }
  if (typeof value === 'number' && Number.isNaN(value)) return false
  return true
}
const cursorOf = (value) => {
  const object = asObject(value)
  if (typeof object.x !== 'number' || typeof object.y !== 'number') return undefined
  if (!Number.isFinite(object.x) || !Number.isFinite(object.y)) return undefined
  return { x: object.x, y: object.y }
}
const bytesOf = (value) => {
  if (!Array.isArray(value)) return []
  return value.map((item) => {
    const number = typeof item === 'number' && Number.isFinite(item) ? Math.trunc(item) : 0
    return number & 255
  })
}

const REPORT_DEFAULTS = {
  placeholders: 0,
  componentsAsFrames: 0,
  droppedProps: 0,
  approximations: 0,
  imagesAsPlaceholders: 0,
  layers: 1,
  variantsStripped: 0,
  tokensBound: 0,
  tokensAmbiguous: 0,
}
function normalizeReport(value) {
  const object = asObject(value)
  const out = {}
  for (const [key, fallback] of Object.entries(REPORT_DEFAULTS)) {
    out[key] = typeof object[key] === 'number' && Number.isFinite(object[key]) ? object[key] : fallback
  }
  return out
}

function normalizePayload(value) {
  const object = asObject(value)
  const out = { html: text(object.html), plainText: text(object.plainText) }
  if (truthy(object.snapshot)) out.snapshot = object.snapshot
  return out
}

function throwFromSpec(spec) {
  if (spec && typeof spec === 'object' && spec.isError === false) {
    throw spec.value === undefined ? null : spec.value
  }
  const message =
    typeof spec === 'string'
      ? spec
      : spec && typeof spec === 'object' && typeof spec.message === 'string'
        ? spec.message
        : String(spec)
  throw new Error(message)
}

function errorMessage(error) {
  return error instanceof Error ? error.message : String(error)
}

function flushTicks(count = 6) {
  return Promise.resolve().then(async () => {
    for (let i = 0; i < count; i++) await Promise.resolve()
  })
}

let modsCache = null
async function loadMods() {
  if (!modsCache) {
    const [
      html, memory, figmaImages, read, textMod, png, properties, replace, notice, notifications,
      code, content, importPrompt, point, web, systemIndex, tauri, browser, sceneImages, locale,
    ] = await Promise.all([
      import('../../../src/app/editor/clipboard/html'),
      import('../../../src/app/editor/clipboard/memory'),
      import('../../../src/app/editor/clipboard/figma-images'),
      import('../../../src/app/editor/clipboard/read'),
      import('../../../src/app/editor/clipboard/text'),
      import('../../../src/app/editor/clipboard/png'),
      import('../../../src/app/editor/clipboard/properties'),
      import('../../../src/app/editor/clipboard/paste/replace'),
      import('../../../src/app/editor/clipboard/notice'),
      import('../../../src/app/editor/clipboard/notifications'),
      import('../../../src/app/editor/clipboard/paste/code'),
      import('../../../src/app/editor/clipboard/paste/content'),
      import('../../../src/app/editor/clipboard/paste/import-prompt'),
      import('../../../src/app/editor/clipboard/paste/point'),
      import('../../../src/app/editor/clipboard/paste/web'),
      import('../../../src/app/editor/clipboard/system/index'),
      import('../../../src/app/editor/clipboard/system/tauri'),
      import('../../../src/app/editor/clipboard/system/browser'),
      import('../../../packages/scene-graph/src/images'),
      import('../../../packages/vue/src/i18n/locale'),
    ])
    locale.setLocale('en')
    modsCache = {
      html, memory, figmaImages, read, text: textMod, png, properties, replace, notice,
      notifications, code, content, importPrompt, point, web, systemIndex, tauri, browser,
      sceneImages, locale,
    }
  }
  return modsCache
}

/** The web-capture seam a Rust `WebClipboardSupport` supplies for `html` and the style config. */
export async function webSeamFor(html, style) {
  const readHtml = text(html)
  const captured = realReadWebCaptureClipboard(readHtml)
  if (captured) {
    if (!captured.ok) {
      const kind =
        captured.error === 'unsupported-version'
          ? 'unsupportedVersion'
          : captured.error === 'too-large'
            ? 'tooLarge'
            : 'invalid'
      return { read: { kind } }
    }
    const capture = captured.capture
    return {
      read: {
        kind: 'capture',
        title: text(capture.source?.title),
        truncated: truthy(capture.truncated),
        document: realWebCaptureDesignDocument(capture) ?? null,
      },
    }
  }
  const sanitized = realSanitizeWebHTML(readHtml)
  if (!sanitized || !realHasWebContent(sanitized)) {
    return { read: { kind: 'none' }, style: { kind: 'none' } }
  }
  if (style?.error) {
    return { read: { kind: 'none' }, style: { kind: 'error', error: style.error } }
  }
  return {
    read: { kind: 'none' },
    style: { kind: 'document', document: style?.document ?? { type: 'document', children: [] } },
  }
}

function makeHost(cfg, calls) {
  const hostCfg = asObject(cfg)
  const state = {
    selectedIds: new Set(strings(hostCfg.selectedIds)),
    panX: numberOr(hostCfg.panX, 0),
    panY: numberOr(hostCfg.panY, 0),
    zoom: numberOr(hostCfg.zoom, 1),
  }
  const center = asObject(hostCfg.center)
  const centerPoint = { x: numberOr(center.x, 0), y: numberOr(center.y, 0) }
  const errors = asObject(hostCfg.errors)
  const maybeThrow = (name) => {
    if (truthy(errors[name])) throwFromSpec(errors[name])
  }
  return {
    graph: {},
    state,
    viewportCanvasCenter: () => ({ x: centerPoint.x, y: centerPoint.y }),
    async pasteFromHTML(html, cursorPos, options) {
      calls.push(['pasteFromHTML', html, cursorPos ?? null, options ?? null])
      maybeThrow('pasteFromHTML')
    },
    async pasteSnapshot(snapshot, cursorPos, options) {
      calls.push(['pasteSnapshot', snapshot, cursorPos ?? null, options ?? null])
      maybeThrow('pasteSnapshot')
    },
    async pastePlainText(value, cx, cy) {
      calls.push(['pastePlainText', value, cx ?? null, cy ?? null])
      maybeThrow('pastePlainText')
      return truthy(hostCfg.pastePlainText)
    },
    async pasteSVG(markup, x, y) {
      calls.push(['pasteSVG', markup, x, y])
      maybeThrow('pasteSVG')
      return truthy(hostCfg.pasteSVG)
    },
    async pasteMermaid(value, x, y) {
      calls.push(['pasteMermaid', value, x, y])
      maybeThrow('pasteMermaid')
      return truthy(hostCfg.pasteMermaid)
    },
    async pasteCode(graph, report, at) {
      calls.push(['pasteCode', graph, report, at])
      maybeThrow('pasteCode')
      const config = asObject(hostCfg.pasteCode)
      const returnedReport =
        config.report !== undefined && config.report !== null
          ? normalizeReport(config.report)
          : report
      return { ids: strings(config.ids), report: returnedReport }
    },
    async pasteStyledDocument(styled, cursorPos, options) {
      calls.push(['pasteStyledDocument', styled, cursorPos ?? null, options ?? null])
      maybeThrow('pasteStyledDocument')
      return strings(asObject(hostCfg.pasteStyled).ids)
    },
    async pastePropertiesFromSnapshot(snapshot) {
      calls.push(['pastePropertiesFromSnapshot', snapshot])
      maybeThrow('pastePropertiesFromSnapshot')
    },
    async pastePropertiesFromHTML(html) {
      calls.push(['pastePropertiesFromHTML', html])
      maybeThrow('pastePropertiesFromHTML')
    },
    async prepareCopy(options) {
      calls.push(['prepareCopy', options ?? null])
      maybeThrow('prepareCopy')
      return normalizePayload(hostCfg.prepareCopy)
    },
    async renderExportImage(ids, scale, format) {
      calls.push(['renderExportImage', ids, scale, format])
      maybeThrow('renderExportImage')
      const config = hostCfg.renderExportImage
      if (!config) return null
      if (typeof config === 'object' && config.kind === 'bytes') {
        return new Uint8Array(bytesOf(config.bytes))
      }
      return null
    },
    deleteSelected() {
      calls.push(['deleteSelected'])
      state.selectedIds = new Set(strings(hostCfg.afterDeleteSelection))
    },
    replaceableInstanceLayers(ids) {
      calls.push(['replaceableInstanceLayers', [...ids]])
      return strings(hostCfg.replaceable)
    },
  }
}

function makeBuilder(buildCfg, builds) {
  const cfg = asObject(buildCfg)
  return async (code, _tokens, kind) => {
    builds.push([code, kind])
    if (truthy(cfg.tooLarge)) throw new CodeTooLargeError('too many layers')
    if (truthy(cfg.error)) throwFromSpec(cfg.error)
    const graphTag = typeof cfg.graphTag === 'string' ? cfg.graphTag : 'built'
    const graph = {
      tag: graphTag,
      getPages: () => {
        if (truthy(cfg.noPages)) return []
        const childIds = Object.prototype.hasOwnProperty.call(cfg, 'firstPageChildren')
          ? strings(cfg.firstPageChildren)
          : ['layer']
        return [{ childIds }]
      },
    }
    return { graph, report: normalizeReport(cfg.report) }
  }
}

export async function runAppClipboardScript(script: string): Promise<string> {
  let parsed
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return JSON.stringify({ error: 'invalid script' })
  }
  const mods = await loadMods()
  mods.memory.clearInMemoryClipboardHTML()
  mods.importPrompt.answerClipboardImport(null)
  resetToasts()
  plugin.reset()
  let promptIdBase = null
  const pending = []
  const promptIdOf = (id) => {
    if (promptIdBase === null) promptIdBase = id - 1
    return id - promptIdBase
  }
  const promptSnapshot = () => {
    const current = mods.importPrompt.clipboardImportPrompt.value
    return current ? { id: promptIdOf(current.id), plan: current.plan } : null
  }
  const promptState = () => ({
    prompt: promptSnapshot(),
    pending: pending.map((entry) =>
      entry.settled
        ? { index: entry.index, answer: entry.answer ?? null }
        : { index: entry.index, pending: true }
    ),
  })

  async function drivePromise(promise, op) {
    let settled = false
    let failure
    let value
    promise.then(
      (v) => {
        settled = true
        value = v
      },
      (e) => {
        settled = true
        failure = e
      }
    )
    await flushTicks()
    const current = mods.importPrompt.clipboardImportPrompt.value
    const asked = current ? { id: promptIdOf(current.id), plan: current.plan } : null
    if (current && !settled) {
      if (!Object.prototype.hasOwnProperty.call(op, 'promptAnswer')) {
        return { paused: true, asked, value: undefined }
      }
      mods.importPrompt.answerClipboardImport(op.promptAnswer)
      for (let i = 0; i < 30 && !settled; i++) await Promise.resolve()
      await flushTicks()
    }
    if (!settled) {
      for (let i = 0; i < 30 && !settled; i++) await Promise.resolve()
    }
    if (failure) throw failure
    return { paused: false, asked, value }
  }

  async function runCall(op) {
    resetToasts()
    plugin.reset()
    plugin.configure(asObject(op.plugin))
    const hostCfg = asObject(op.host)
    setPlanOverride(hostCfg.plan === undefined ? { collections: [], styles: [] } : hostCfg.plan)
    setWebSeam(op.webSeam)
    const calls = []
    const builds = []
    const host = makeHost(hostCfg, calls)
    const builder = makeBuilder(op.build, builds)
    setCodeBuilder(builder)
    const method = text(op.method)
    let result = null
    let prompt = null
    let paused = false

    switch (method) {
      case 'reportNothingToCopy': {
        mods.notice.reportNothingToCopy()
        break
      }
      case 'notifyClipboardImageResolution': {
        mods.notifications.notifyClipboardImageResolution({
          total: numberOrNaN(op.total),
          missing: numberOrNaN(op.missing),
          fetchAttempted: op.fetchAttempted,
        })
        break
      }
      case 'bindClipboardNotifications': {
        const handlers = {}
        const subscribed = []
        const stop = mods.notifications.bindClipboardNotifications({
          onEditorEvent(event, handler) {
            subscribed.push(event)
            handlers[event] = handler
            return () => {
              delete handlers[event]
            }
          },
        })
        for (const item of list(op.events)) {
          const event = asObject(item)
          const name = text(event.event)
          const payload = asObject(event.payload)
          const normalized = {
            total: numberOrNaN(payload.total),
            missing: numberOrNaN(payload.missing),
            fetchAttempted: payload.fetchAttempted,
          }
          handlers[name]?.(normalized)
        }
        stop()
        result = subscribed
        break
      }
      case 'readClipboardHTML': {
        result = await mods.read.readClipboardHTML()
        break
      }
      case 'readClipboardText': {
        result = await mods.read.readClipboardText()
        break
      }
      case 'pasteClipboardHTML': {
        const options = Object.prototype.hasOwnProperty.call(op, 'options') ? op.options : undefined
        const html = text(op.html)
        const cursorPos = cursorOf(op.cursorPos)
        const promise = mods.content.pasteClipboardHTML(host, html, cursorPos, options)
        const driven = await drivePromise(promise, op)
        prompt = driven.asked
        paused = driven.paused
        result = null
        break
      }
      case 'pasteLayerText':
      case 'pasteTextOrLayer':
      case 'pasteCodeText': {
        const force = truthy(op.force)
        const options = { force, build: builder }
        const value = text(op.text)
        const cursorPos = cursorOf(op.cursorPos)
        result =
          method === 'pasteLayerText'
            ? await mods.content.pasteLayerText(host, value, cursorPos, options)
            : method === 'pasteTextOrLayer'
              ? await mods.content.pasteTextOrLayer(host, value, cursorPos, options)
              : await mods.code.pasteCodeText(host, value, cursorPos, options)
        break
      }
      case 'pastePoint': {
        const p = mods.point.pastePoint(host, cursorOf(op.cursorPos))
        result = { x: p.x, y: p.y }
        break
      }
      case 'pasteWebClipboardHTML': {
        const seam = asObject(op.webSeam)
        const styleSeam = asObject(seam.style)
        const style = async () => {
          if (styleSeam.kind === 'error') {
            throwFromSpec(styleSeam.error === undefined ? null : styleSeam.error)
          }
          return styleSeam.document === undefined ? null : styleSeam.document
        }
        result = await mods.web.pasteWebClipboardHTML(
          host,
          text(op.html),
          cursorOf(op.cursorPos),
          style
        )
        break
      }
      case 'copyLayersAsPNG': {
        await mods.png.copyLayersAsPNG(host, strings(op.ids))
        break
      }
      case 'copySelectionAsPNG': {
        mods.png.copySelectionAsPNG(host)
        await new Promise((resolve) => setTimeout(resolve, 0))
        break
      }
      case 'copyText': {
        const copyText = mods.text.createTextClipboard()
        await copyText(text(op.text), text(op.label))
        break
      }
      case 'copyPendingText': {
        const rawSpec = op.textResult
        const spec = asObject(rawSpec)
        let textPromise
        if (truthy(spec.ok)) {
          textPromise = Promise.resolve(text(spec.value))
        } else if (spec.isError === false) {
          textPromise = Promise.reject(spec.value === undefined ? null : spec.value)
        } else {
          const message =
            typeof spec.message === 'string'
              ? spec.message
              : rawSpec === undefined || rawSpec === null
                ? 'rejected'
                : String(rawSpec)
          textPromise = Promise.reject(new Error(message))
        }
        await mods.text.copyPendingText(textPromise, text(op.label))
        break
      }
      case 'tauriClipboardCopy': {
        result = await mods.tauri.tauriSystemClipboard.copy(host, op.options)
        break
      }
      case 'tauriClipboardPaste': {
        const promise = mods.tauri.tauriSystemClipboard.paste(host, cursorOf(op.cursorPos))
        const driven = await drivePromise(promise, op)
        prompt = driven.asked
        paused = driven.paused
        result = driven.value === undefined ? null : driven.value
        break
      }
      case 'copySelectionProperties': {
        await mods.properties.copySelectionProperties(host)
        break
      }
      case 'pasteClipboardProperties': {
        await mods.properties.pasteClipboardProperties(host)
        break
      }
      case 'pasteClipboardToReplace': {
        const promise = mods.replace.pasteClipboardToReplace(host)
        const driven = await drivePromise(promise, op)
        prompt = driven.asked
        paused = driven.paused
        result = null
        break
      }
      case 'pasteClipboardToReplaceInInstance': {
        const promise = mods.replace.pasteClipboardToReplaceInInstance(host)
        const driven = await drivePromise(promise, op)
        prompt = driven.asked
        paused = driven.paused
        result = null
        break
      }
      case 'executeClipboardCommand': {
        const clipCfg = asObject(op.clipboard)
        const cursorPos = cursorOf(op.cursorPos)
        const clipboard = {
          async copy() {
            calls.push(['copy', null])
            if (truthy(clipCfg.copyError)) throwFromSpec(clipCfg.copyError)
            if (clipCfg.afterCopySelection !== undefined) {
              host.state.selectedIds = new Set(strings(clipCfg.afterCopySelection))
            }
            return truthy(clipCfg.copy)
          },
          async paste() {
            calls.push(['paste', cursorPos ?? null])
            if (truthy(clipCfg.pasteError)) throwFromSpec(clipCfg.pasteError)
            return truthy(clipCfg.paste)
          },
        }
        result = await mods.systemIndex.executeClipboardCommand(
          host,
          text(op.command),
          cursorPos,
          clipboard
        )
        break
      }
      case 'resolveSystemClipboard': {
        const previous = globalThis.window
        if (op.tauri) globalThis.window = { __TAURI_INTERNALS__: {} }
        else delete globalThis.window
        try {
          const resolved = mods.systemIndex.resolveSystemClipboard()
          result =
            resolved === mods.tauri.tauriSystemClipboard
              ? 'tauri'
              : resolved === mods.browser.browserSystemClipboard
                ? 'browser'
                : 'other'
        } finally {
          globalThis.window = previous
        }
        break
      }
      default:
        throw new Error(`unknown method ${method}`)
    }
    return {
      result: paused ? 'paused' : result,
      prompt,
      calls,
      notices: takeToasts(),
      builds,
      pluginCalls: plugin.takeCalls(),
    }
  }

  async function runFigmaImages(op) {
    const responses = list(op.responses)
    const calls = []
    const fetcher = async (input, init) => {
      calls.push({
        url: String(input),
        method: init?.method ?? null,
        headers: init?.headers ?? null,
        body: init?.body ?? null,
        hasSignal: Boolean(init?.signal),
      })
      const next = responses.shift()
      if (!next) throw new Error('unexpected fetch')
      const response = asObject(next)
      if (response.throws !== undefined && response.throws !== null) throwFromSpec(response.throws)
      if (response.error !== undefined && response.error !== null) throwFromSpec(response.error)
      const status =
        typeof response.status === 'number' &&
        Number.isInteger(response.status) &&
        response.status >= 0 &&
        response.status <= 65535
          ? response.status
          : 200
      const ok =
        typeof response.ok === 'boolean' ? response.ok : status >= 200 && status < 300
      return {
        ok,
        status,
        async json() {
          if (response.jsonError !== undefined && response.jsonError !== null) {
            throw new Error(typeof response.jsonError === 'string' ? response.jsonError : String(response.jsonError))
          }
          return response.json === undefined ? null : response.json
        },
        async arrayBuffer() {
          return new Uint8Array(bytesOf(response.bytes)).buffer
        },
      }
    }
    const hashes = strings(op.hashes)
    const timeout =
      typeof op.timeoutMs === 'number' && Number.isFinite(op.timeoutMs) && op.timeoutMs >= 0
        ? op.timeoutMs
        : undefined
    const args =
      timeout === undefined
        ? [text(op.fileKey), hashes, fetcher]
        : [text(op.fileKey), hashes, fetcher, timeout]
    const images = await mods.figmaImages.resolveFigmaClipboardImages(...args)
    return JSON.stringify({
      images: [...images.entries()].map(([hash, bytes]) => [hash, Array.from(bytes)]),
      calls,
    })
  }

  async function runScript(obj) {
    const results = []
    for (const step of list(obj.ops)) {
      const op = asObject(step)
      const kind = text(op.op)
      if (kind === 'isLayerClipboardHTML') {
        results.push(mods.html.isLayerClipboardHTML(text(op.html)))
      } else if (kind === 'isDesignClipboardHTML') {
        results.push(mods.html.isDesignClipboardHTML(text(op.html)))
      } else if (kind === 'isCodeText') {
        results.push(mods.code.isCodeText(text(op.text)))
      } else if (kind === 'isCodePasteText') {
        results.push(mods.code.isCodePasteText(text(op.text)))
      } else if (kind === 'isLayerText') {
        results.push(mods.content.isLayerText(text(op.text)))
      } else if (kind === 'memorySetPayload') {
        mods.memory.setInMemoryClipboardPayload(normalizePayload(op.payload))
        results.push(null)
      } else if (kind === 'memorySetHTML') {
        mods.memory.setInMemoryClipboardHTML(text(op.html), text(op.plainText))
        results.push(null)
      } else if (kind === 'memoryClear') {
        mods.memory.clearInMemoryClipboardHTML()
        results.push(null)
      } else if (kind === 'memoryMatchingSnapshot') {
        results.push(mods.memory.matchingClipboardSnapshot(text(op.html)) ?? null)
      } else if (kind === 'memoryGetHTML') {
        results.push(
          Object.prototype.hasOwnProperty.call(op, 'matchingPlainText')
            ? mods.memory.getInMemoryClipboardHTML(text(op.matchingPlainText))
            : mods.memory.getInMemoryClipboardHTML()
        )
      } else if (kind === 'memoryHasHTML') {
        results.push(mods.memory.hasInMemoryClipboardHTML())
      } else if (kind === 'promptRequest') {
        const plan = op.plan === undefined ? null : op.plan
        const promise = mods.importPrompt.requestClipboardImport(plan)
        const entry = { index: pending.length, settled: false, answer: undefined }
        pending.push(entry)
        promise.then((value) => {
          entry.settled = true
          entry.answer = value === undefined ? null : value
        })
        await flushTicks()
        results.push(promptState())
      } else if (kind === 'promptAnswer') {
        const choice = Object.prototype.hasOwnProperty.call(op, 'choice') ? op.choice : null
        mods.importPrompt.answerClipboardImport(choice)
        await flushTicks()
        results.push(promptState())
      } else if (kind === 'promptState') {
        await flushTicks()
        results.push(promptState())
      } else if (kind === 'chooseImport') {
        resetToasts()
        setPlanOverride(op.plan === undefined ? { collections: [], styles: [] } : op.plan)
        const promise = mods.importPrompt.chooseClipboardImport({}, {})
        let settled = false
        let failure
        let value
        promise.then(
          (v) => {
            settled = true
            value = v
          },
          (e) => {
            settled = true
            failure = e
          }
        )
        await flushTicks()
        const current = mods.importPrompt.clipboardImportPrompt.value
        const asked = current ? { id: promptIdOf(current.id), plan: current.plan } : null
        if (!asked) {
          if (failure) throw failure
          results.push({ prompt: null, resolved: true, result: null })
        } else if (Object.prototype.hasOwnProperty.call(op, 'answer')) {
          mods.importPrompt.answerClipboardImport(op.answer)
          for (let i = 0; i < 30 && !settled; i++) await Promise.resolve()
          await flushTicks()
          if (failure) throw failure
          results.push({ prompt: asked, resolved: true, result: value === undefined ? null : value })
        } else {
          results.push({ prompt: asked, resolved: false, result: null })
        }
      } else if (kind === 'figmaImages') {
        results.push(JSON.parse(await runFigmaImages(op)))
      } else if (kind === 'call') {
        results.push(await runCall(op))
      } else {
        results.push({ error: `unknown op ${kind}` })
      }
    }
    return { results }
  }

  try {
    return JSON.stringify(await runScript(parsed))
  } catch (error) {
    return JSON.stringify({ error: errorMessage(error) })
  }
}
