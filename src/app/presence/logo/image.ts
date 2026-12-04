import type { ProviderLogoID } from '@/app/ai/models/provider-logo'
import { createDeferred } from '@/app/runtime/deferred'

type SVGLoader = () => Promise<string>

const raw =
  (load: () => Promise<{ default: string }>): SVGLoader =>
  () =>
    load().then((module) => module.default)

/**
 * Canvas cursor labels draw with Skia, which cannot mount a Vue icon. The app rasterizes the
 * provider's own SVG (the same LobeHub files ProviderLogoMark resolves) once, and the renderer
 * draws those bytes in the label, so the canvas shows the real mark too. The raw files load on
 * the first label a provider needs; a document with no agent cursor carries none of them.
 */
const SVG_LOADERS: Readonly<Partial<Record<ProviderLogoID, SVGLoader>>> = {
  anthropic: raw(() => import('@lobehub/icons-static-svg/icons/claude-color.svg?raw')),
  openai: raw(() => import('@lobehub/icons-static-svg/icons/openai.svg?raw')),
  google: raw(() => import('@lobehub/icons-static-svg/icons/gemini-color.svg?raw')),
  openrouter: raw(() => import('@lobehub/icons-static-svg/icons/openrouter.svg?raw')),
  deepseek: raw(() => import('@lobehub/icons-static-svg/icons/deepseek-color.svg?raw')),
  zai: raw(() => import('@lobehub/icons-static-svg/icons/zai.svg?raw')),
  minimax: raw(() => import('@lobehub/icons-static-svg/icons/minimax-color.svg?raw')),
  xai: raw(() => import('@lobehub/icons-static-svg/icons/xai.svg?raw')),
  meta: raw(() => import('@lobehub/icons-static-svg/icons/meta-color.svg?raw')),
  kimi: raw(() => import('@lobehub/icons-static-svg/icons/kimi.svg?raw')),
  moonshot: raw(() => import('@lobehub/icons-static-svg/icons/moonshot.svg?raw')),
  mistral: raw(() => import('@lobehub/icons-static-svg/icons/mistral-color.svg?raw')),
  qwen: raw(() => import('@lobehub/icons-static-svg/icons/qwen-color.svg?raw')),
  together: raw(() => import('@lobehub/icons-static-svg/icons/together-color.svg?raw')),
  fireworks: raw(() => import('@lobehub/icons-static-svg/icons/fireworks-color.svg?raw')),
  opencode: raw(() => import('@lobehub/icons-static-svg/icons/opencode.svg?raw')),
  'amazon-bedrock': raw(() => import('@lobehub/icons-static-svg/icons/bedrock-color.svg?raw')),
  'google-vertex': raw(() => import('@lobehub/icons-static-svg/icons/vertexai-color.svg?raw')),
  ollama: raw(() => import('@lobehub/icons-static-svg/icons/ollama.svg?raw')),
  lmstudio: raw(() => import('@lobehub/icons-static-svg/icons/lmstudio.svg?raw')),
  'claude-code': raw(() => import('@lobehub/icons-static-svg/icons/claudecode-color.svg?raw')),
  codex: raw(() => import('@lobehub/icons-static-svg/icons/codex-color.svg?raw')),
  'gemini-cli': raw(() => import('@lobehub/icons-static-svg/icons/geminicli-color.svg?raw')),
  antigravity: raw(() => import('@lobehub/icons-static-svg/icons/antigravity-color.svg?raw')),
  pi: raw(() => import('@lobehub/icons-static-svg/icons/pi.svg?raw'))
}

const pngs = new Map<ProviderLogoID, Uint8Array>()
const loading = new Map<ProviderLogoID, Promise<Uint8Array | null>>()
const failed = new Set<ProviderLogoID>()

/** A logo already rasterized for the canvas, or undefined while it loads. */
export function agentLogoBytes(logo: ProviderLogoID): Uint8Array | undefined {
  return pngs.get(logo)
}

/** Rasterizes a provider's SVG to PNG bytes once; a missing or unreadable mark stays absent. */
export function loadAgentLogoBytes(logo: ProviderLogoID): Promise<Uint8Array | null> {
  const ready = pngs.get(logo)
  if (ready) return Promise.resolve(ready)
  const pending = loading.get(logo)
  if (pending) return pending
  if (failed.has(logo)) return Promise.resolve(null)
  const load = SVG_LOADERS[logo]
  if (!load || typeof document === 'undefined') {
    failed.add(logo)
    return Promise.resolve(null)
  }
  const task = load()
    .then((svg) => rasterize(svg))
    .catch(() => null)
    .then((bytes) => {
      loading.delete(logo)
      if (bytes) pngs.set(logo, bytes)
      else failed.add(logo)
      return bytes
    })
  loading.set(logo, task)
  return task
}

function rasterize(svg: string): Promise<Uint8Array | null> {
  const deferred = createDeferred<Uint8Array | null>()
  const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }))
  let settled = false
  const finish = (bytes: Uint8Array | null) => {
    if (settled) return
    settled = true
    URL.revokeObjectURL(url)
    deferred.resolve(bytes)
  }
  const image = new Image()
  image.onload = () => {
    const canvas = document.createElement('canvas')
    canvas.width = 32
    canvas.height = 32
    const context = canvas.getContext('2d')
    if (!context) {
      finish(null)
      return
    }
    context.drawImage(image, 0, 0, 32, 32)
    canvas.toBlob((blob) => {
      if (!blob) {
        finish(null)
        return
      }
      void blob
        .arrayBuffer()
        .then((buffer) => finish(new Uint8Array(buffer)))
        .catch(() => finish(null))
    }, 'image/png')
  }
  image.onerror = () => finish(null)
  image.src = url
  return deferred.promise
}
