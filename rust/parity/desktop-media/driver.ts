/**
 * Parity driver for the app-side media clients (lane U8C, milestone 4):
 * `src/app/editor/image-ai/*`, `src/app/editor/photos/*`, `src/app/editor/vectorize/*` and the
 * stock-photo providers in `packages/core/src/tools/stock-photo/providers.ts`.
 *
 * One async entry `runDesktopMediaScript(script)` takes a JSON script, runs the TS function at
 * `003ed1ce49` with the network behind a scripted `fetch`, and returns a JSON string:
 *
 *   { "outcome": { "status": "ok", "value": ... }
 *              | { "status": "error", "error": { "name", "message", "statusCode"? } },
 *     "requests": [ { "method", "url", "headers": [[name, value], ...], "body": null | {text} | {multipart} } ] }
 *
 * `rust/desktop-media-rs/src/port.rs` implements the same script on `rust/shared/desktop-media`.
 * The three modules the app wires to Vue storage, CanvasKit and the credential store are replaced
 * by `mocks/hook.mjs` (pass it with `--import`).
 */
import { validateScript } from './validate.ts'

import {
  editImage,
  generateImage,
  imageAIProviderDefinition,
  replaceBackgroundPrompt,
  validateImageAIBaseURL
} from '../../../src/app/editor/image-ai/openai.ts'
import {
  ImageAIRequestError,
  imageAIFailure,
  isRasterImage,
  redactSecret
} from '../../../src/app/editor/image-ai/http.ts'
import { removeBackgroundWithRemoveBg } from '../../../src/app/editor/image-ai/remove-bg.ts'
import { generateSVGWithService } from '../../../src/app/editor/image-ai/svg.ts'
import { imageFailureReason } from '../../../src/app/editor/image-ai/failure.ts'
import { ImageAIAuthError, ImageAITimeoutError } from '../../../src/app/editor/image-ai/types.ts'
import {
  backgroundServiceName,
  imageServiceName,
  requestBackgroundRemoval,
  requestBackgroundReplacement,
  requestImageGeneration,
  requestSVGGeneration,
  svgServiceName
} from '../../../src/app/editor/image-ai/request.ts'
import {
  backgroundServiceID,
  imageAIBaseURL,
  imageAIModel,
  imageAIProviderID,
  resolvedImageAIModel
} from '../../../src/app/editor/image-ai/preferences.ts'
import {
  applyGeneratedImageFill,
  applyGeneratedImageToFill,
  placeGeneratedImage,
  placeGeneratedSVG,
  replaceImageFill
} from '../../../src/app/editor/image-ai/apply.ts'
import { vectorizeProviderID } from '../../../src/app/editor/vectorize/preferences.ts'
import {
  extractVectorizedSVGURL,
  getVectorizeProvider,
  validateVectorizedAssetURL
} from '../../../src/app/editor/vectorize/providers.ts'
import { requestVectorSVG, selectedVectorizeProvider } from '../../../src/app/editor/vectorize/request.ts'
import { orientationFor } from '../../../packages/core/src/tools/image-ai/apply.ts'
import { createAgentImageVectorizer } from '../../../src/app/editor/vectorize/agent.ts'
import { createAgentImageAIService } from '../../../src/app/editor/image-ai/agent.ts'
import {
  IMAGE_AI_CREDENTIAL_REFS,
  imageAICredentialStatus,
  resolveImageAICredential,
  setImageAICredential
} from '../../../src/app/editor/image-ai/credentials.ts'
import {
  VECTORIZE_CREDENTIAL_REFS,
  resolveVectorizeCredential,
  setVectorizeCredential,
  vectorizeCredentialStatus
} from '../../../src/app/editor/vectorize/credentials.ts'
import {
  credentialKey,
  credentialRef,
  credentialRefFromKey,
  validateCredentialValue
} from '../../../src/app/settings/credentials/reference.ts'
import {
  checkStockPhotoKey,
  getStockPhotoProvider,
  setPexelsAPIKey,
  setUnsplashAccessKey
} from '../../../packages/core/src/tools/stock-photo/providers.ts'
import { downloadPhoto } from '../../../src/app/editor/photos/download.ts'

type Rec = Record<string, unknown>
type Json = unknown

interface CapturedRequest {
  method: string
  url: string
  headers: [string, string][]
  body: Json
}

type ScriptedResponse = {
  kind?: 'response' | 'network' | 'timeout'
  status?: number
  url?: string
  statusText?: string
  headers?: Record<string, string>
  bodyB64?: string
}

function fromB64(text: string): Uint8Array {
  return new Uint8Array(Buffer.from(text, 'base64'))
}

function toB64(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString('base64')
}

function normalizeHeaders(input: unknown): [string, string][] {
  if (!input) return []
  const headers = new Headers()
  if (input instanceof Headers) {
    input.forEach((value, name) => headers.append(name, value))
  } else if (Array.isArray(input)) {
    for (const [name, value] of input as [string, string][]) headers.append(name, String(value))
  } else if (typeof input === 'object') {
    for (const [name, value] of Object.entries(input)) {
      if (value !== undefined) headers.append(name, String(value))
    }
  }
  return [...headers.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
}

async function encodeBody(body: unknown): Promise<Json> {
  if (body === undefined || body === null) return null
  if (typeof body === 'string') return { text: body }
  if (body instanceof FormData) {
    const parts: Json[] = []
    for (const [name, value] of body.entries()) {
      if (typeof value === 'string') {
        parts.push({ name, text: value })
      } else {
        const file = value as File
        const bytes = new Uint8Array(await file.arrayBuffer())
        parts.push({ name, filename: file.name, type: file.type, bytesB64: toB64(bytes) })
      }
    }
    return { multipart: parts }
  }
  if (body instanceof URLSearchParams) return { text: body.toString() }
  if (body instanceof ArrayBuffer) return { bytesB64: toB64(new Uint8Array(body)) }
  if (ArrayBuffer.isView(body)) {
    return { bytesB64: toB64(new Uint8Array(body.buffer, body.byteOffset, body.byteLength)) }
  }
  return { text: String(body) }
}

class HttpHarness {
  requests: CapturedRequest[] = []
  outcomes: ScriptedResponse[]
  private timers = new Map<number, () => void>()
  private nextTimerId = 1
  private savedFetch = globalThis.fetch
  private savedSetTimeout = globalThis.setTimeout
  private savedClearTimeout = globalThis.clearTimeout

  constructor(outcomes: ScriptedResponse[]) {
    this.outcomes = [...outcomes]
  }

  install(): void {
    globalThis.setTimeout = ((fn: (...args: unknown[]) => void, _ms?: number, ...args: unknown[]) => {
      const id = this.nextTimerId++
      this.timers.set(id, () => fn(...args))
      return id as unknown as ReturnType<typeof setTimeout>
    }) as typeof setTimeout
    globalThis.clearTimeout = ((id: unknown) => {
      this.timers.delete(Number(id))
    }) as typeof clearTimeout
    globalThis.fetch = (async (input: unknown, init: RequestInit = {}) => {
      const url =
        typeof input === 'string'
          ? input
          : ((input as { url?: string } | null)?.url?.toString?.() ?? String(input))
      const method = String((init.method ?? 'GET') as string).toUpperCase()
      const headers = normalizeHeaders(init.headers)
      const body = await encodeBody(init.body)
      this.requests.push({ method, url, headers, body })
      const scripted = this.outcomes.shift()
      if (!scripted) throw new TypeError('fetch failed')
      const kind = scripted.kind ?? 'response'
      if (kind === 'network') throw new TypeError('fetch failed')
      if (kind === 'timeout') {
        const pending = [...this.timers.values()]
        this.timers.clear()
        for (const fn of pending) fn()
        throw new DOMException('The operation was aborted.', 'AbortError')
      }
      const status = scripted.status ?? 200
      const bytes = scripted.bodyB64 !== undefined ? fromB64(scripted.bodyB64) : new Uint8Array(0)
      const noBody = status === 204 || status === 205 || status === 304
      const response = new Response(noBody ? null : (bytes as unknown as BodyInit), {
        status,
        statusText: scripted.statusText,
        headers: scripted.headers ?? {}
      })
      Object.defineProperty(response, 'url', {
        value: scripted.url !== undefined ? scripted.url : url,
        configurable: true
      })
      return response
    }) as typeof fetch
  }

  restore(): void {
    globalThis.fetch = this.savedFetch
    globalThis.setTimeout = this.savedSetTimeout
    globalThis.clearTimeout = this.savedClearTimeout
  }
}

function installCredentialMocks(credentials: Rec): void {
  const holder = globalThis as unknown as {
    __desktopMedia?: { credentials: Map<string, string> }
  }
  if (!holder.__desktopMedia) holder.__desktopMedia = { credentials: new Map() }
  const map = holder.__desktopMedia.credentials
  map.clear()
  for (const [key, value] of Object.entries(credentials)) {
    if (typeof value === 'string') map.set(key, value)
  }
}

/** Resets the module preferences to defaults and applies the fields in `preferences`. */
function applyPreferences(preferences: Rec): void {
  imageAIProviderID.value = 'openai'
  imageAIBaseURL.value = ''
  imageAIModel.value = ''
  backgroundServiceID.value = 'image-ai'
  vectorizeProviderID.value = 'recraft'
  if (typeof preferences.provider === 'string') {
    imageAIProviderID.value = preferences.provider as never
  }
  if (typeof preferences.baseUrl === 'string') imageAIBaseURL.value = preferences.baseUrl
  if (typeof preferences.model === 'string') imageAIModel.value = preferences.model
  if (typeof preferences.backgroundService === 'string') {
    backgroundServiceID.value = preferences.backgroundService as never
  }
  if (typeof preferences.vectorizeProvider === 'string') {
    vectorizeProviderID.value = preferences.vectorizeProvider as never
  }
}

function makeCanvasKit(prepare: Rec): Json {
  const decoded = {
    width: () => prepare.width as number,
    height: () => prepare.height as number,
    delete() {}
  }
  return {
    MakeImageFromEncoded: () => (prepare.decode === 'null' ? null : decoded),
    MakeSurface: () => {
      if (prepare.surfaceNull) return null
      return {
        getCanvas: () => ({
          clear() {},
          drawImageRectOptions() {}
        }),
        flush() {},
        makeImageSnapshot: () => ({
          encodeToBytes: () => {
            if (prepare.encoded === 'bytes') return fromB64(prepare.encodedB64 as string)
            if (prepare.encoded === 'empty') return new Uint8Array(0)
            return null
          },
          delete() {}
        }),
        delete() {}
      }
    },
    TRANSPARENT: 0,
    LTRBRect: (x0: number, y0: number, x1: number, y1: number) => [x0, y0, x1, y1],
    FilterMode: { Linear: 1 },
    MipmapMode: { None: 0 },
    ImageFormat: { PNG: 1 }
  }
}

function errorJson(error: unknown): Rec {
  const name =
    error instanceof Error && typeof error.name === 'string' && error.name ? error.name : 'Error'
  const message = error instanceof Error ? error.message : String(error)
  // Valibot messages spell out the exact malformed key/shape; callers only read the error class.
  const out: Rec = { name, message: name === 'ValiError' ? 'Invalid response shape' : message }
  const statusCode = (error as { statusCode?: unknown } | null)?.statusCode
  if (typeof statusCode === 'number') out.statusCode = statusCode
  return out
}

type Outcome = { status: 'ok'; value: Json } | { status: 'error'; error: Rec }

async function runPlain(run: () => Promise<Json>): Promise<{
  outcome: Outcome
  requests: CapturedRequest[]
}> {
  try {
    return { outcome: { status: 'ok', value: await run() }, requests: [] }
  } catch (error) {
    return { outcome: { status: 'error', error: errorJson(error) }, requests: [] }
  }
}

async function runWithHttp(
  responses: ScriptedResponse[],
  run: (started: () => number) => Promise<Json>
): Promise<{ outcome: Outcome; requests: CapturedRequest[] }> {
  const harness = new HttpHarness(responses)
  let startedCount = 0
  harness.install()
  try {
    const value = await run(() => {
      startedCount++
      return startedCount
    })
    return {
      outcome: { status: 'ok', value },
      requests: harness.requests
    }
  } catch (error) {
    return {
      outcome: { status: 'error', error: errorJson(error) },
      requests: harness.requests
    }
  } finally {
    harness.restore()
  }
}

function connectionFrom(script: Rec) {
  return {
    provider: imageAIProviderDefinition(script.provider as never),
    baseURL: script.baseUrl as string,
    model: script.model as string,
    apiKey: script.apiKey as string
  }
}

function canonicalFill(fill: Rec): Rec {
  const out: Rec = { type: fill.type, visible: fill.visible }
  if (fill.imageHash !== undefined) out.imageHash = fill.imageHash
  if (fill.imageScaleMode !== undefined) out.imageScaleMode = fill.imageScaleMode
  if (fill.color !== undefined) {
    const color = fill.color as Rec
    out.color = { r: color.r, g: color.g, b: color.b, a: color.a }
  }
  if (fill.opacity !== undefined) out.opacity = fill.opacity
  return out
}

async function runApply(script: Rec): Promise<Json> {
  const action = script.action as string
  const bytes = fromB64(script.bytesB64 as string)
  const label = script.label as string
  const nodeId = script.nodeId as string
  const calls: string[] = []
  let node: { id: string; type: string; fills: Rec[]; width: number; height: number } = {
    id: nodeId,
    type: script.nodeType as string,
    fills: (script.fills as Rec[]).map((fill) => ({
      ...fill,
      ...(fill.color !== undefined ? { color: { ...(fill.color as Rec) } } : {})
    })),
    width: 0,
    height: 0
  }
  const state = { selectedIds: new Set<string>(script.selectedIds as string[]) }
  let storedImages = 0
  const store = {
    graph: {
      getNode(id: string) {
        return id === node.id ? node : undefined
      }
    },
    state,
    storeImage(_bytes: Uint8Array) {
      calls.push(`storeImage:${_bytes.length}`)
      storedImages++
      return `stored-${storedImages}`
    },
    recordEdit(options: { label?: string; ownStep?: boolean }, edit: () => void) {
      calls.push(`recordEdit:${options.label}:${options.ownStep === true}`)
      edit()
    },
    updateNode(_id: string, changes: { fills?: Rec[] }) {
      calls.push(`updateNode:${_id}`)
      node = { ...node, ...changes }
    },
    requestRender() {
      calls.push('requestRender')
    },
    viewportCanvasCenter() {
      return { x: 100, y: 200 }
    },
    screenToCanvas(x: number, y: number) {
      return { x: x / 2, y: y / 2 }
    },
    async placeFiles(files: File[], x: number, y: number) {
      for (const file of files) {
        calls.push(`placeFiles:${file.name}:${file.type}:${file.size}:${x}:${y}`)
      }
      state.selectedIds = new Set<string>(script.nextSelection as string[])
    },
    async pasteSVG(svg: string, x: number, y: number) {
      calls.push(`pasteSVG:${svg}:${x}:${y}`)
      return Boolean(script.pasteResult)
    }
  }
  let result: boolean
  if (action === 'generated') {
    result = applyGeneratedImageFill(store as never, nodeId, bytes, label)
  } else if (action === 'replace') {
    result = replaceImageFill(store as never, nodeId, script.previousHash as never, bytes, label)
  } else if (action === 'toFill') {
    const previous = script.previousHash === null ? undefined : (script.previousHash as string)
    result = applyGeneratedImageToFill(
      store as never,
      nodeId,
      script.fillIndex as number,
      previous,
      bytes,
      label
    )
  } else if (action === 'placeImage') {
    result = await placeGeneratedImage(store as never, bytes, script.name as string)
  } else {
    result = await placeGeneratedSVG(store as never, script.svg as string)
  }
  return {
    result,
    fills: node.fills.map(canonicalFill),
    calls,
    selectedIds: [...state.selectedIds]
  }
}

async function runScript(script: Rec): Promise<{ outcome: Outcome; requests: CapturedRequest[] }> {
  const op = script.op as string
  const responses = (script.responses ?? []) as ScriptedResponse[]

  switch (op) {
    case 'imageAiGenerate':
      return runWithHttp(responses, async () => {
        const bytes = await generateImage(connectionFrom(script), {
          prompt: script.prompt as string,
          orientation: script.orientation as never,
          transparent: script.transparent as boolean
        })
        return { bytesB64: toB64(bytes) }
      })
    case 'imageAiEdit':
      return runWithHttp(responses, async () => {
        const bytes = await editImage(connectionFrom(script), {
          image: fromB64(script.imageB64 as string),
          prompt: script.prompt as string,
          transparent: script.transparent as boolean
        })
        return { bytesB64: toB64(bytes) }
      })
    case 'imageAiRemoveBg':
      return runWithHttp(responses, async () => {
        const bytes = await removeBackgroundWithRemoveBg(
          fromB64(script.imageB64 as string),
          script.apiKey as string
        )
        return { bytesB64: toB64(bytes) }
      })
    case 'imageAiSvg':
      return runWithHttp(responses, async () => {
        return generateSVGWithService(
          script.providerID as never,
          script.service as string,
          script.prompt as string,
          script.apiKey as string
        )
      })
    case 'imageAiHelpers':
      return runPlain(async () => {
        const failure = script.failure as Rec
        const error = imageAIFailure(
          failure.service as string,
          {
            ok: false,
            status: failure.status as number,
            url: '',
            contentType: 'text/plain',
            bytes: new TextEncoder().encode(failure.text as string)
          },
          failure.secret as string,
          failure.authStatuses as number[]
        )
        const base = validateImageAIBaseURL(script.validateBase as string)
        return {
          redacted: redactSecret(script.redactText as string, script.secret as string),
          isRaster: isRasterImage(fromB64(script.rasterB64 as string)),
          baseURL: base.href,
          providerName: imageAIProviderDefinition(script.providerId as never).name,
          replacePrompt: replaceBackgroundPrompt(script.description as string),
          failure: errorJson(error)
        }
      })
    case 'imageAiFailureReason':
      return runPlain(async () => {
        let error: Error
        const kind = script.kind as string
        if (kind === 'auth') {
          error = new ImageAIAuthError(script.service as string)
        } else if (kind === 'timeout') {
          error = new ImageAITimeoutError()
        } else if (kind === 'request') {
          error = new ImageAIRequestError(
            script.message as string,
            script.statusCode as number
          )
        } else if (kind === 'type') {
          error = new TypeError(script.message as string)
        } else if (kind === 'syntax') {
          error = new SyntaxError(script.message as string)
        } else {
          error = new Error(script.message as string)
        }
        if (kind !== 'auth' && kind !== 'timeout' && kind !== 'request') {
          if (typeof script.statusCode === 'number') {
            ;(error as Error & { statusCode?: number }).statusCode = script.statusCode
          }
        }
        return { reason: imageFailureReason(error) }
      })
    case 'vectorizeProvider':
      return runWithHttp(responses, async () => {
        const provider = getVectorizeProvider(script.providerID as never)
        return provider.vectorize(fromB64(script.pngB64 as string), script.apiKey as string)
      })
    case 'vectorizeHelpers':
      return runPlain(async () => {
        const payload = JSON.parse(script.extractJson as string)
        const extracted = extractVectorizedSVGURL(payload)
        const url = validateVectorizedAssetURL(
          script.validateProvider as never,
          script.validateURL as string
        )
        const provider = getVectorizeProvider(script.validateProvider as never)
        return { extracted, validatedURL: url.href, providerName: provider.name }
      })
    case 'vectorizeRequest':
      return runWithHttp(responses, async (started) => {
        const providerID = script.providerID as string
        const provider = getVectorizeProvider(providerID as never)
        installCredentialMocks(
          script.key === null
            ? {}
            : { [`v1:vectorize-${providerID}:default:api-key`]: script.key as string }
        )
        const holder = globalThis as unknown as {
          __desktopMediaVector?: unknown
          __desktopMediaCanvas?: unknown
        }
        holder.__desktopMediaVector = {
          preprocessNull: script.preprocess === 'null',
          preprocessBytes: fromB64(script.preprocessPngB64 as string)
        }
        const fakeCk = {}
        let store: { renderer?: { ck: unknown } }
        if (script.storeCk) {
          holder.__desktopMediaCanvas = undefined
          store = { renderer: { ck: fakeCk } }
        } else {
          holder.__desktopMediaCanvas = { canvasKit: fakeCk }
          store = {}
        }
        try {
          let count = 0
          const result = await requestVectorSVG(
            store as never,
            provider,
            fromB64(script.pngB64 as string),
            () => {
              count = started()
            }
          )
          if (result.status === 'missing-key') {
            return { status: 'missing-key', requestStarted: count > 0 }
          }
          return { status: 'svg', svg: result.svg, requestStarted: count > 0 }
        } finally {
          holder.__desktopMediaVector = undefined
          holder.__desktopMediaCanvas = undefined
        }
      })
    case 'imageAiRequest':
      return runWithHttp(responses, async (started) => {
        // Module preferences keep state between scripts in one process; start from defaults.
        const preferences = script.preferences as Rec
        applyPreferences(preferences)
        installCredentialMocks(script.credentials as Rec)
        const holder = globalThis as unknown as { __desktopMediaCanvas?: unknown }
        const ck = makeCanvasKit(script.prepare as Rec)
        holder.__desktopMediaCanvas = { canvasKit: ck }
        const action = script.action as string
        try {
          if (action === 'names') {
            return {
              imageService: imageServiceName(),
              backgroundService: backgroundServiceName(),
              svgService: svgServiceName(),
              resolvedModel: resolvedImageAIModel()
            }
          }
          let count = 0
          const onRequest = () => {
            count = started()
          }
          const request = script.request as Rec
          const bytes = fromB64(request.bytesB64 as string)
          const outcome =
            action === 'generate'
              ? await requestImageGeneration(
                  {
                    prompt: request.prompt as string,
                    orientation: request.orientation as never,
                    transparent: request.transparent as boolean
                  },
                  onRequest
                )
              : action === 'remove-background'
                ? await requestBackgroundRemoval(ck as never, bytes, onRequest)
                : action === 'replace-background'
                  ? await requestBackgroundReplacement(
                      ck as never,
                      bytes,
                      request.description as string,
                      onRequest
                    )
                  : await requestSVGGeneration(request.prompt as string, onRequest)
          if (outcome.status !== 'ok') {
            return { status: outcome.status, service: outcome.service, requestStarted: count > 0 }
          }
          if (action === 'svg') {
            return {
              status: 'ok',
              service: outcome.service,
              value: outcome.value,
              requestStarted: count > 0
            }
          }
          return {
            status: 'ok',
            service: outcome.service,
            valueB64: toB64(outcome.value as Uint8Array),
            requestStarted: count > 0
          }
        } finally {
          holder.__desktopMediaCanvas = undefined
        }
      })
    case 'stockSearch':
      return runWithHttp(responses, async () => {
        setPexelsAPIKey(null)
        setUnsplashAccessKey(null)
        const service = script.service as 'pexels' | 'unsplash'
        if (service === 'pexels') setPexelsAPIKey(script.key as string)
        else setUnsplashAccessKey(script.key as string)
        const provider = getStockPhotoProvider(service)
        const options = script.options as Rec
        const searchOptions = {
          perPage: options.perPage as number,
          ...(options.page !== undefined ? { page: options.page as number } : {}),
          ...(options.orientation !== undefined
            ? { orientation: options.orientation as never }
            : {}),
          targetDim: options.targetDim as number
        }
        const mode = script.mode as string
        const found =
          mode === 'browse'
            ? await provider!.browse!(searchOptions)
            : await provider!.search(script.query as string, searchOptions)
        return found
      })
    case 'stockCheckKey':
      return runWithHttp(responses, async () => {
        return checkStockPhotoKey(script.service as 'pexels' | 'unsplash', script.key as string)
      })
    case 'stockReportUse':
      return runWithHttp(responses, async () => {
        setPexelsAPIKey(null)
        setUnsplashAccessKey(null)
        const service = script.service as 'pexels' | 'unsplash'
        if (service === 'pexels') setPexelsAPIKey(script.key as string)
        else setUnsplashAccessKey(script.key as string)
        const provider = getStockPhotoProvider(service)!
        const photos = await provider.search(script.query as string, {
          perPage: 24,
          targetDim: 1080
        })
        const first = photos[0]
        const target =
          script.reportMissing || !first
            ? {
                url: '',
                thumbnailURL: '',
                width: 0,
                height: 0,
                photographer: '',
                photographerURL: '',
                pageURL: '',
                sourceId: '__missing__'
              }
            : first
        await provider.reportUse?.(target)
        return null
      })
    case 'photoDownload':
      return runWithHttp(responses, async () => {
        setPexelsAPIKey(null)
        setUnsplashAccessKey(null)
        const service = script.service as 'pexels' | 'unsplash'
        if (service === 'pexels') setPexelsAPIKey(script.key as string)
        else setUnsplashAccessKey(script.key as string)
        const provider = getStockPhotoProvider(service)
        if (script.seedQuery !== null && provider) {
          await provider.search(script.seedQuery as string, { perPage: 24, targetDim: 1080 })
        }
        const photo = script.photo as Rec
        const downloaded = await downloadPhoto(service, {
          url: photo.url as string,
          thumbnailURL: photo.thumbnailURL as string,
          width: photo.width as number,
          height: photo.height as number,
          photographer: photo.photographer as string,
          photographerURL: photo.photographerURL as string,
          pageURL: photo.pageURL as string,
          sourceId: photo.sourceId as string
        })
        // downloadPhoto fires reportUse without awaiting it; let its fetch settle.
        for (let i = 0; i < 100; i++) await Promise.resolve()
        return { bytesB64: toB64(downloaded.bytes), type: downloaded.type }
      })
    case 'imageAiApply':
      return runPlain(() => runApply(script))
    case 'orientationFor':
      return runPlain(async () => orientationFor(script.width as number, script.height as number))
    case 'credentials':
      return runPlain(async () => {
        installCredentialMocks((script.credentials ?? {}) as Rec)
        const action = script.action as string
        if (action === 'image-status') return imageAICredentialStatus(script.id as never)
        if (action === 'image-set') {
          await setImageAICredential(script.id as never, script.value as string)
          return null
        }
        if (action === 'image-resolve') return resolveImageAICredential(script.id as never)
        if (action === 'vectorize-status') {
          return vectorizeCredentialStatus(script.provider as never)
        }
        if (action === 'vectorize-set') {
          await setVectorizeCredential(script.provider as never, script.value as string)
          return null
        }
        if (action === 'vectorize-resolve') {
          return resolveVectorizeCredential(script.provider as never)
        }
        if (action === 'refs') {
          return { image: IMAGE_AI_CREDENTIAL_REFS, vectorize: VECTORIZE_CREDENTIAL_REFS }
        }
        if (action === 'key') {
          return credentialKey({
            integrationId: script.integrationId as string,
            profileId: (script.profileId ?? 'default') as string,
            field: script.field as string
          })
        }
        if (action === 'from-key') return credentialRefFromKey(script.key as string)
        if (action === 'ref') {
          return credentialRef(
            script.integrationId as string,
            script.field as string,
            script.profileId as string | undefined
          )
        }
        if (action === 'validate') {
          validateCredentialValue(script.value as string)
          return null
        }
        throw new Error(`unknown action: ${action}`)
      })
    case 'preferences':
      return runPlain(async () => {
        applyPreferences(script.preferences as Rec)
        const selected = selectedVectorizeProvider()
        return {
          provider: imageAIProviderID.value,
          baseUrl: imageAIBaseURL.value,
          model: imageAIModel.value,
          backgroundService: backgroundServiceID.value,
          resolvedModel: resolvedImageAIModel(),
          imageService: imageServiceName(),
          backgroundServiceName: backgroundServiceName(),
          svgService: svgServiceName(),
          vectorizeProvider: vectorizeProviderID.value,
          selectedVectorize: { id: selected.id, name: selected.name }
        }
      })
    case 'mediaAgent':
      return runWithHttp(responses, async () => {
        applyPreferences(script.preferences as Rec)
        installCredentialMocks(script.credentials as Rec)
        const holder = globalThis as unknown as {
          __desktopMediaCanvas?: unknown
          __desktopMediaVector?: unknown
        }
        const ck = makeCanvasKit(script.prepare as Rec)
        holder.__desktopMediaCanvas = { canvasKit: ck }
        const store = { renderer: { ck } }
        const request = script.request as Rec
        const bytes = fromB64(request.bytesB64 as string)
        const kind = script.kind as string
        const action = script.action as string
        try {
          if (kind === 'vectorize') {
            holder.__desktopMediaVector = { preprocessNull: false, preprocessBytes: bytes }
            try {
              const svg = await createAgentImageVectorizer(store as never).vectorize({ bytes })
              return { svg }
            } finally {
              holder.__desktopMediaVector = undefined
            }
          }
          const service = createAgentImageAIService(store as never)
          if (action === 'generateImage') {
            const out = await service.generateImage({
              prompt: request.prompt as string,
              orientation: request.orientation as never,
              transparent: request.transparent as boolean
            })
            return { bytesB64: toB64(out) }
          }
          if (action === 'removeBackground') {
            const out = await service.removeBackground({ imageHash: 'image-hash', bytes })
            return { bytesB64: toB64(out) }
          }
          if (action === 'replaceBackground') {
            const out = await service.replaceBackground({
              imageHash: 'image-hash',
              bytes,
              prompt: request.description as string
            })
            return { bytesB64: toB64(out) }
          }
          const svg = await service.generateSVG({ prompt: request.prompt as string })
          return { svg }
        } finally {
          holder.__desktopMediaCanvas = undefined
        }
      })
    default:
      throw new Error(`unknown op: ${op}`)
  }
}

export async function runDesktopMediaScript(script: string): Promise<string> {
  const parsed = JSON.parse(script) as Json
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error('invalid script')
  }
  validateScript(parsed as Rec)
  const result = await runScript(parsed as Rec)
  return JSON.stringify(result)
}
