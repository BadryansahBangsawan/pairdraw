/**
 * Records the TS MCP `image_ai` tool running the app-side image services with a scripted fetch,
 * into a JSONL file the Rust host replay test (`rust/mcp/host/tests/image_ai.rs`) replays with
 * `desktop_media::http::RecordedHttp`:
 *
 *   env -u CI TSX_TSCONFIG_PATH=$PWD/tsconfig.json node --conditions=bun \
 *     --import="$(sh rust/parity/node-tools.sh)" \
 *     --import="$PWD/rust/parity/raw/load.mjs" \
 *     --import="$PWD/rust/parity/ids/load.mjs" \
 *     --import="$PWD/rust/parity/desktop-media/mocks/hook.mjs" \
 *     rust/parity/mcp/image-ai-record.ts --out rust/mcp/host/tests/image_ai_cases.jsonl
 */
import { fromUint8Array, toUint8Array } from 'js-base64'
import { mkdir, writeFile } from 'node:fs/promises'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { openHeadlessFigma } from '../../../packages/cli/src/tool-data.ts'
import { registerImageAIService } from '../../../packages/core/src/tools/image-ai/service.ts'
import { registerImageVectorizer } from '../../../packages/core/src/tools/vector/vectorize.ts'
import {
  setActiveStockPhotoProvider,
  setPexelsAPIKey,
  setUnsplashAccessKey
} from '../../../packages/core/src/tools/stock-photo/providers.ts'
import { createAgentImageAIService } from '../../../src/app/editor/image-ai/agent.ts'
import { createAgentImageVectorizer } from '../../../src/app/editor/vectorize/agent.ts'
import { setImageAICredential } from '../../../src/app/editor/image-ai/credentials.ts'
import { setVectorizeCredential } from '../../../src/app/editor/vectorize/credentials.ts'
import {
  backgroundServiceID,
  imageAIBaseURL,
  imageAIModel,
  imageAIProviderID
} from '../../../src/app/editor/image-ai/preferences.ts'
import { vectorizeProviderID } from '../../../src/app/editor/vectorize/preferences.ts'
import { dumpGraphState } from './dump.ts'
import { InMemoryJsonRpcClient } from './generate-manifest.ts'
import { InMemoryTransport, createConsolidatedServer } from './shim.ts'

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..')
const FIXTURE = 'rust/parity/fixtures/circle-text.fig'

const TINY_PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII='
// 3x2 red, 2x2 green, 4x3 blue, 1x1 yellow, 2x1 magenta.
const PNG_A =
  'iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAIAAAASFvFNAAAAEElEQVR42mP4z8AAQQxwFgBB0gX7b/EWxwAAAABJRU5ErkJggg=='
const PNG_B =
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAD0lEQVR42mNg+M8AQhAKABvyA/3ULwSAAAAAAElFTkSuQmCC'
const PNG_C =
  'iVBORw0KGgoAAAANSUhEUgAAAAQAAAADCAIAAAA7ljmRAAAAD0lEQVR42mNgYPiPhHBxAN1JC/WOjR8IAAAAAElFTkSuQmCC'
const PNG_D =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mP4/58BAAT/Af9jgNErAAAAAElFTkSuQmCC'
const PNG_E =
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAADUlEQVR42mP4z/AfiAAN+QP9hRjvawAAAABJRU5ErkJggg=='

const FIXED_EPOCH_MS = Date.parse('2026-12-11T00:00:00.000Z')
const RealDate = Date
class FixedDate extends RealDate {
  constructor(...args: unknown[]) {
    if (args.length === 0) super(FIXED_EPOCH_MS)
    else super(...(args as [string | number]))
  }
  static override now(): number {
    return FIXED_EPOCH_MS
  }
}
globalThis.Date = FixedDate as DateConstructor
let cryptoCounter = 0
Math.random = () => 0.5
Object.defineProperty(globalThis.crypto, 'randomUUID', {
  configurable: true,
  value: () => {
    cryptoCounter += 1
    return `00000000-0000-4000-8000-${cryptoCounter.toString(16).padStart(12, '0')}`
  }
})
Object.defineProperty(globalThis.crypto, 'getRandomValues', {
  configurable: true,
  value: <T extends ArrayBufferView>(array: T): T => {
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    for (let i = 0; i < bytes.length; i++) bytes[i] = (cryptoCounter + i * 31) & 0xff
    return array
  }
})
const RESET_IDS_SYMBOL = Symbol.for('pairdraw.ids.reset')
const resetIds = (globalThis as Record<symbol, ((session?: number | string) => void) | undefined>)[
  RESET_IDS_SYMBOL
]

interface ScriptedResponse {
  kind?: 'response' | 'network' | 'timeout'
  status?: number
  headers?: Record<string, string>
  bodyB64?: string
}

interface CaseSpec {
  case: string
  calls: { tool: string; args: Record<string, unknown> }[]
  http?: ScriptedResponse[]
  credentials?: Record<string, string>
  preferences?: Record<string, string>
  stock?: { pexels?: string; unsplash?: string }
  prepare?: { width: number; height: number; encodedB64?: string }
  unorderedRequests?: boolean
  vectorPreprocessNull?: boolean
}

type Rec = Record<string, unknown>

function normalizeHeaders(input: unknown): [string, string][] {
  const headers = new Headers()
  if (input instanceof Headers) input.forEach((value, name) => headers.append(name, value))
  else if (Array.isArray(input)) {
    for (const [name, value] of input as [string, string][]) headers.append(name, String(value))
  } else if (input && typeof input === 'object') {
    for (const [name, value] of Object.entries(input)) {
      if (value !== undefined) headers.append(name, String(value))
    }
  }
  return [...headers.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
}

async function encodeBody(body: unknown): Promise<unknown> {
  if (body === undefined || body === null) return null
  if (typeof body === 'string') return { text: body }
  if (body instanceof FormData) {
    const parts: unknown[] = []
    for (const [name, value] of body.entries()) {
      if (typeof value === 'string') {
        parts.push({ name, text: value })
      } else {
        const file = value as File
        const bytes = new Uint8Array(await file.arrayBuffer())
        parts.push({
          name,
          filename: file.name,
          type: file.type,
          bytesB64: fromUint8Array(bytes)
        })
      }
    }
    return { multipart: parts }
  }
  if (body instanceof URLSearchParams) return { text: body.toString() }
  if (body instanceof ArrayBuffer) return { bytesB64: fromUint8Array(new Uint8Array(body)) }
  if (ArrayBuffer.isView(body)) {
    return { bytesB64: fromUint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength)) }
  }
  return { text: String(body) }
}

class HttpHarness {
  requests: Rec[] = []
  outcomes: ScriptedResponse[]
  private savedFetch = globalThis.fetch
  constructor(outcomes: ScriptedResponse[]) {
    this.outcomes = [...outcomes]
  }
  install(): void {
    globalThis.fetch = (async (input: unknown, init: RequestInit = {}) => {
      const url =
        typeof input === 'string'
          ? input
          : ((input as { url?: string } | null)?.url?.toString?.() ?? String(input))
      this.requests.push({
        method: (init.method ?? 'GET').toUpperCase(),
        url,
        headers: normalizeHeaders(init.headers),
        body: await encodeBody(init.body)
      })
      const scripted = this.outcomes.shift()
      if (!scripted) throw new TypeError('fetch failed')
      const kind = scripted.kind ?? 'response'
      if (kind === 'network') throw new TypeError('fetch failed')
      if (kind === 'timeout') {
        throw new DOMException('The operation was aborted.', 'AbortError')
      }
      const status = scripted.status ?? 200
      const bytes = scripted.bodyB64 ? toUint8Array(scripted.bodyB64) : new Uint8Array(0)
      const response = new Response(status === 204 ? null : (bytes as unknown as BodyInit), {
        status,
        headers: scripted.headers ?? {}
      })
      Object.defineProperty(response, 'url', { value: url, configurable: true })
      return response
    }) as typeof fetch
  }
  restore(): void {
    globalThis.fetch = this.savedFetch
  }
}

function installCredentialMocks(): Map<string, string> {
  const holder = globalThis as unknown as { __desktopMedia?: { credentials: Map<string, string> } }
  if (!holder.__desktopMedia) holder.__desktopMedia = { credentials: new Map() }
  holder.__desktopMedia.credentials.clear()
  return holder.__desktopMedia.credentials
}

function makeCanvasKit(prepare: { width: number; height: number; encodedB64?: string }): unknown {
  const decoded = {
    width: () => prepare.width,
    height: () => prepare.height,
    delete() {}
  }
  const encodedBytes = toUint8Array(prepare.encodedB64 ?? TINY_PNG)
  return {
    MakeImageFromEncoded: () => decoded,
    MakeSurface: () => ({
      getCanvas: () => ({ clear() {}, drawImageRectOptions() {} }),
      flush() {},
      makeImageSnapshot: () => ({
        encodeToBytes: () => encodedBytes,
        delete() {}
      }),
      delete() {}
    }),
    TRANSPARENT: 0,
    LTRBRect: (x0: number, y0: number, x1: number, y1: number) => [x0, y0, x1, y1],
    FilterMode: { Linear: 1 },
    MipmapMode: { None: 0 },
    ImageFormat: { PNG: 1 }
  }
}

function b64(text: string): string {
  return fromUint8Array(new TextEncoder().encode(text))
}

function jsonResponse(payload: unknown, status = 200): ScriptedResponse {
  return {
    status,
    headers: { 'content-type': 'application/json' },
    bodyB64: b64(JSON.stringify(payload))
  }
}

function binaryResponse(bytesB64: string, contentType = 'image/png'): ScriptedResponse {
  return { status: 200, headers: { 'content-type': contentType }, bodyB64: bytesB64 }
}

function openAiImage(bytesB64: string): ScriptedResponse {
  return jsonResponse({ data: [{ b64_json: bytesB64 }] })
}

const QUIVER_SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M4 4h16v16H4z" fill="#112233"/></svg>'

const PEXELS_SEARCH = {
  photos: [
    {
      id: 101,
      width: 1200,
      height: 800,
      url: 'https://www.pexels.com/photo/101/',
      photographer: 'Ada Peaks',
      photographer_url: 'https://www.pexels.com/@ada',
      src: {
        original: 'https://images.pexels.test/101-original.png',
        large2x: 'https://images.pexels.test/101-large2x.png',
        large: 'https://images.pexels.test/101-large.png',
        medium: 'https://images.pexels.test/101-medium.png',
        small: 'https://images.pexels.test/101-small.png'
      }
    },
    {
      id: 102,
      width: 1000,
      height: 1000,
      url: 'https://www.pexels.com/photo/102/',
      photographer: 'Bo Valley',
      photographer_url: 'https://www.pexels.com/@bo',
      src: {
        original: 'https://images.pexels.test/102-original.png',
        large2x: 'https://images.pexels.test/102-large2x.png',
        large: 'https://images.pexels.test/102-large.png',
        medium: 'https://images.pexels.test/102-medium.png',
        small: 'https://images.pexels.test/102-small.png'
      }
    }
  ]
}

const UNSPLASH_SEARCH = {
  results: [
    {
      id: 'u-1',
      width: 1600,
      height: 900,
      urls: {
        raw: 'https://images.unsplash.test/u-1-raw.png',
        full: 'https://images.unsplash.test/u-1-full.png',
        regular: 'https://images.unsplash.test/u-1-regular.png',
        small: 'https://images.unsplash.test/u-1-small.png',
        thumb: 'https://images.unsplash.test/u-1-thumb.png'
      },
      user: { name: 'Grace Ridge', links: { html: 'https://unsplash.com/@grace' } },
      links: {
        html: 'https://unsplash.com/photos/u-1',
        download_location: 'https://api.unsplash.com/photos/u-1/download'
      }
    }
  ]
}

function cases(): CaseSpec[] {
  const generate = (caseName: string, args: Record<string, unknown>, extra: Partial<CaseSpec> = {}) => ({
    case: caseName,
    calls: [{ tool: 'image_ai', args: { action: 'generate', ...args } }],
    http: [openAiImage(PNG_A)],
    credentials: { openai: 'sk-test' },
    preferences: { provider: 'openai' },
    ...extra
  })
  const svg = (caseName: string, args: Record<string, unknown>, extra: Partial<CaseSpec> = {}) => ({
    case: caseName,
    calls: [{ tool: 'image_ai', args: { action: 'generate_svg', ...args } }],
    http: [jsonResponse({ data: [{ svg: QUIVER_SVG }] })],
    credentials: { quiver: 'qk-test' },
    preferences: { vectorizeProvider: 'quiver' },
    ...extra
  })
  const seeded = (seedPng: string) => ({
    tool: 'set_image_fill',
    args: { id: '0:3', image_data: seedPng, scale_mode: 'FILL' }
  })
  return [
    generate('generate_new_layer', { prompt: 'a sunset over the sea' }),
    generate('generate_with_arguments', {
      prompt: 'a square icon',
      orientation: 'portrait',
      transparent: true,
      width: 120,
      name: 'Icon',
      x: 50,
      y: 60
    }),
    generate('generate_fill_target', { prompt: 'texture', id: '0:3' }),
    {
      case: 'generate_replace_target',
      calls: [
        seeded(TINY_PNG),
        { tool: 'image_ai', args: { action: 'generate', prompt: 'texture', id: '0:3' } }
      ],
      http: [openAiImage(PNG_B)],
      credentials: { openai: 'sk-test' },
      preferences: { provider: 'openai' }
    },
    generate(
      'generate_openai_compatible',
      { prompt: 'a red apple' },
      {
        credentials: { 'openai-compatible': 'ck-test' },
        preferences: {
          provider: 'openai-compatible',
          baseUrl: 'https://img.example.test/v1/',
          model: 'custom-model'
        }
      }
    ),
    generate('generate_missing_key', { prompt: 'x' }, { credentials: {}, http: [] }),
    generate('generate_missing_base_url', { prompt: 'x' }, {
      credentials: { 'openai-compatible': 'ck-test' },
      preferences: { provider: 'openai-compatible', baseUrl: '' },
      http: []
    }),
    generate('generate_http_error', { prompt: 'x' }, {
      http: [jsonResponse({ error: { message: 'boom' } }, 500)]
    }),
    generate('generate_auth_error', { prompt: 'x' }, {
      http: [jsonResponse({ error: { message: 'bad key' } }, 401)]
    }),
    generate('generate_bad_response', { prompt: 'x' }, {
      http: [jsonResponse({ nope: true })]
    }),
    generate('generate_bad_image', { prompt: 'x' }, {
      http: [openAiImage(b64('not a png'))]
    }),
    generate('generate_network_error', { prompt: 'x' }, {
      http: [{ kind: 'network' }]
    }),
    generate('generate_target_not_found', { prompt: 'x', id: '9:9' }, { http: [] }),
    generate('generate_target_wrong_type', { prompt: 'x', id: '0:7' }, { http: [] }),
    svg('generate_svg_new', { prompt: 'a star icon' }),
    svg('generate_svg_with_xy_name', {
      prompt: 'a box',
      name: 'Box layer',
      x: 40,
      y: 30
    }),
    svg('generate_svg_missing_key', { prompt: 'x' }, { credentials: {}, http: [] }),
    svg('generate_svg_http_error', { prompt: 'x' }, {
      http: [jsonResponse({ error: 'bad' }, 500)]
    }),
    {
      case: 'generate_svg_bad_response',
      calls: [{ tool: 'image_ai', args: { action: 'generate_svg', prompt: 'x' } }],
      http: [jsonResponse({ data: [{ svg: '' }] })],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'remove_background_openai',
      calls: [
        seeded(TINY_PNG),
        { tool: 'image_ai', args: { action: 'remove_background', id: '0:3' } }
      ],
      http: [openAiImage(PNG_C)],
      credentials: { openai: 'sk-test' },
      preferences: { provider: 'openai' },
      prepare: { width: 1, height: 1 }
    },
    {
      case: 'remove_background_remove_bg',
      calls: [
        seeded(TINY_PNG),
        { tool: 'image_ai', args: { action: 'remove_background', id: '0:3' } }
      ],
      http: [binaryResponse(PNG_D)],
      credentials: { 'remove-bg': 'rb-key' },
      preferences: { provider: 'openai', backgroundService: 'remove-bg' },
      prepare: { width: 2, height: 2 }
    },
    {
      case: 'replace_background',
      calls: [
        seeded(TINY_PNG),
        {
          tool: 'image_ai',
          args: { action: 'replace_background', id: '0:3', prompt: 'studio backdrop' }
        }
      ],
      http: [openAiImage(PNG_E)],
      credentials: { openai: 'sk-test' },
      preferences: { provider: 'openai' },
      prepare: { width: 1, height: 1 }
    },
    {
      case: 'remove_background_missing_key',
      calls: [
        seeded(TINY_PNG),
        { tool: 'image_ai', args: { action: 'remove_background', id: '0:3' } }
      ],
      http: [],
      credentials: {}
    },
    {
      case: 'replace_background_http_error',
      calls: [
        seeded(TINY_PNG),
        { tool: 'image_ai', args: { action: 'replace_background', id: '0:3', prompt: 'x' } }
      ],
      http: [jsonResponse({ error: { message: 'boom' } }, 502)],
      credentials: { openai: 'sk-test' }
    },
    {
      case: 'remove_background_node_missing',
      calls: [{ tool: 'image_ai', args: { action: 'remove_background', id: '9:9' } }],
      http: [],
      credentials: { openai: 'sk-test' }
    },
    {
      case: 'remove_background_no_image_fill',
      calls: [{ tool: 'image_ai', args: { action: 'remove_background', id: '0:3' } }],
      http: [],
      credentials: { openai: 'sk-test' }
    },
    {
      case: 'stock_photo_pexels',
      calls: [
        {
          tool: 'image_ai',
          args: {
            action: 'stock_photo',
            requests: JSON.stringify([
              { id: '0:4', query: 'mountains', orientation: 'landscape' }
            ])
          }
        }
      ],
      http: [jsonResponse(PEXELS_SEARCH), binaryResponse(PNG_A)],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_two_requests',
      unorderedRequests: true,
      calls: [
        {
          tool: 'image_ai',
          args: {
            action: 'stock_photo',
            requests: JSON.stringify([
              { id: '0:4', query: 'mountain' },
              { id: '0:6', query: 'valley', orientation: 'square', index: 1 }
            ])
          }
        }
      ],
      http: [
        jsonResponse(PEXELS_SEARCH),
        jsonResponse(PEXELS_SEARCH),
        binaryResponse(PNG_A),
        binaryResponse(PNG_B)
      ],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_unsplash',
      calls: [
        {
          tool: 'image_ai',
          args: {
            action: 'stock_photo',
            requests: JSON.stringify([{ id: '0:4', query: 'ocean', index: 0 }])
          }
        }
      ],
      http: [
        jsonResponse(UNSPLASH_SEARCH),
        binaryResponse(PNG_B),
        jsonResponse({})
      ],
      stock: { unsplash: 'uk-test' }
    },
    {
      case: 'stock_photo_missing_key',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: JSON.stringify([{ id: '0:4', query: 'x' }]) }
        }
      ],
      http: [],
      stock: {}
    },
    {
      case: 'stock_photo_search_error',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: JSON.stringify([{ id: '0:4', query: 'x' }]) }
        }
      ],
      http: [jsonResponse({ error: 'no' }, 401)],
      stock: { pexels: 'pk-bad' }
    },
    {
      case: 'stock_photo_download_error',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: JSON.stringify([{ id: '0:4', query: 'x' }]) }
        }
      ],
      http: [jsonResponse(PEXELS_SEARCH), jsonResponse({}, 404)],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_no_photos',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: JSON.stringify([{ id: '0:4', query: 'x' }]) }
        }
      ],
      http: [jsonResponse({ photos: [] })],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_target_errors',
      calls: [
        {
          tool: 'image_ai',
          args: {
            action: 'stock_photo',
            requests: JSON.stringify([
              { id: '0:7', query: 'birds' },
              { id: '9:9', query: 'birds' },
              { id: '0:6', query: 'birds' }
            ])
          }
        }
      ],
      http: [jsonResponse({ error: 'no' }, 401)],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_bad_requests',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: '[]' }
        }
      ],
      http: [],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'stock_photo_invalid_requests',
      calls: [
        {
          tool: 'image_ai',
          args: { action: 'stock_photo', requests: 'not json' }
        }
      ],
      http: [],
      stock: { pexels: 'pk-test' }
    },
    {
      case: 'generate_locked_instance_parent',
      calls: [
        { tool: 'component', args: { action: 'create', ids: ['0:3'] } },
        { tool: 'component', args: { action: 'instance', component_id: '2:1' } },
        {
          tool: 'image_ai',
          args: { action: 'generate', prompt: 'a locked layer', parent_id: '2:2' }
        }
      ],
      http: [],
      credentials: { openai: 'sk-test' },
      preferences: { provider: 'openai' }
    },
    {
      case: 'generate_svg_locked_instance_parent',
      calls: [
        { tool: 'component', args: { action: 'create', ids: ['0:3'] } },
        { tool: 'component', args: { action: 'instance', component_id: '2:1' } },
        {
          tool: 'image_ai',
          args: { action: 'generate_svg', prompt: 'a locked icon', parent_id: '2:2' }
        }
      ],
      http: [],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_quiver',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [jsonResponse({ data: [{ svg: QUIVER_SVG }] })],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_recraft',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [
        jsonResponse({ image: { url: 'https://cdn.recraft.ai/v1/svg/test.svg' } }),
        binaryResponse(b64(QUIVER_SVG), 'image/svg+xml')
      ],
      credentials: { recraft: 'rc-test' },
      preferences: { vectorizeProvider: 'recraft' }
    },
    {
      case: 'vectorize_fal',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [
        jsonResponse({ images: [{ url: 'https://fal.media/files/test.svg' }] }),
        binaryResponse(b64(QUIVER_SVG), 'image/svg+xml')
      ],
      credentials: { fal: 'fk-test' },
      preferences: { vectorizeProvider: 'fal' }
    },
    {
      case: 'vectorize_missing_key',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [],
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_auth_error',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [jsonResponse({ error: 'bad key' }, 401)],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_provider_error',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [jsonResponse({ error: 'boom' }, 500)],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_bad_response',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [jsonResponse({})],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_prepare_failure',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' },
      vectorPreprocessNull: true
    },
    {
      case: 'vectorize_no_paths',
      calls: [seeded(TINY_PNG), { tool: 'image_ai', args: { action: 'vectorize', id: '0:3' } }],
      http: [
        jsonResponse({
          data: [
            {
              svg: '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"></svg>'
            }
          ]
        })
      ],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_no_image_fill',
      calls: [{ tool: 'image_ai', args: { action: 'vectorize', id: '0:6' } }],
      http: [],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    },
    {
      case: 'vectorize_node_missing',
      calls: [{ tool: 'image_ai', args: { action: 'vectorize', id: '9:9' } }],
      http: [],
      credentials: { quiver: 'qk-test' },
      preferences: { vectorizeProvider: 'quiver' }
    }
  ]
}

async function runCase(spec: CaseSpec): Promise<Rec> {
  cryptoCounter = 0
  resetIds?.(2)
  const doc = await openHeadlessFigma(resolve(REPO_ROOT, FIXTURE))
  installCredentialMocks()
  imageAIProviderID.value = 'openai'
  imageAIBaseURL.value = ''
  imageAIModel.value = ''
  backgroundServiceID.value = 'image-ai'
  vectorizeProviderID.value = 'recraft'
  const p = spec.preferences ?? {}
  if (typeof p.provider === 'string') imageAIProviderID.value = p.provider as never
  if (typeof p.baseUrl === 'string') imageAIBaseURL.value = p.baseUrl
  if (typeof p.model === 'string') imageAIModel.value = p.model
  if (typeof p.backgroundService === 'string') {
    backgroundServiceID.value = p.backgroundService as never
  }
  if (typeof p.vectorizeProvider === 'string') {
    vectorizeProviderID.value = p.vectorizeProvider as never
  }
  const c = spec.credentials ?? {}
  if (typeof c.openai === 'string') await setImageAICredential('openai', c.openai)
  if (typeof c['openai-compatible'] === 'string') {
    await setImageAICredential('openai-compatible', c['openai-compatible'])
  }
  if (typeof c['remove-bg'] === 'string') await setImageAICredential('remove-bg', c['remove-bg'])
  if (typeof c.recraft === 'string') await setVectorizeCredential('recraft', c.recraft)
  if (typeof c.fal === 'string') await setVectorizeCredential('fal', c.fal)
  if (typeof c.quiver === 'string') await setVectorizeCredential('quiver', c.quiver)
  setPexelsAPIKey(spec.stock?.pexels ?? null)
  setUnsplashAccessKey(spec.stock?.unsplash ?? null)
  setActiveStockPhotoProvider(spec.stock?.pexels ? 'pexels' : spec.stock?.unsplash ? 'unsplash' : null)

  const store = {
    renderer: { ck: makeCanvasKit(spec.prepare ?? { width: 1, height: 1 }) }
  } as never
  ;(globalThis as unknown as { __desktopMediaVector?: unknown }).__desktopMediaVector =
    spec.vectorPreprocessNull
      ? { preprocessNull: true, preprocessBytes: null }
      : {
          preprocessNull: false,
          preprocessBytes: toUint8Array(spec.prepare?.encodedB64 ?? TINY_PNG)
        }
  const unregisterA = registerImageAIService(doc.graph, createAgentImageAIService(store))
  const unregisterV = registerImageVectorizer(doc.graph, createAgentImageVectorizer(store))

  const harness = new HttpHarness(spec.http ?? [])
  harness.install()
  const replies: unknown[] = []
  try {
    const server = createConsolidatedServer({
      filesystemEnabled: true,
      scope: 'document',
      runtime: { headless: doc, designMemory: 'refuse' }
    })
    const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair() as [never, never]
    const client = new InMemoryJsonRpcClient(clientTransport)
    await server.connect(serverTransport)
    await client.start()
    await client.request('initialize', {
      protocolVersion: '2025-11-25',
      capabilities: {},
      clientInfo: { name: 'pairdraw-oracle', version: '1.0.0' }
    })
    await client.notify('notifications/initialized')
    for (const call of spec.calls) {
      const resp = await client.request('tools/call', { name: call.tool, arguments: call.args })
      replies.push(resp.error !== undefined ? { jsonrpcError: resp.error } : resp.result)
    }
    await client.close()
    await server.close()
  } finally {
    harness.restore()
    unregisterA()
    unregisterV()
  }
  return {
    case: spec.case,
    file: FIXTURE,
    calls: spec.calls,
    http: spec.http ?? [],
    credentials: spec.credentials ?? {},
    preferences: spec.preferences ?? {},
    stock: spec.stock ?? {},
    prepare: spec.prepare ?? { width: 1, height: 1 },
    replies,
    requests: harness.requests,
    unorderedRequests: spec.unorderedRequests ?? false,
    vectorPreprocessNull: spec.vectorPreprocessNull ?? false,
    finalDump: dumpGraphState(doc.graph, doc.figma)
  }
}

async function main(): Promise<void> {
  const args = process.argv.slice(2)
  const at = args.indexOf('--out')
  const out = resolve(REPO_ROOT, at >= 0 ? (args[at + 1] ?? '') : 'rust/mcp/host/tests/image_ai_cases.jsonl')
  const lines: string[] = []
  const only = args.includes('--only') ? args[args.indexOf('--only') + 1] : undefined
  for (const spec of cases()) {
    if (only && spec.case !== only) continue
    const record = await runCase(spec)
    lines.push(JSON.stringify(record))
    process.stderr.write(`recorded ${spec.case}\n`)
  }
  await mkdir(dirname(out), { recursive: true })
  await writeFile(out, `${lines.join('\n')}\n`)
}

await main()
