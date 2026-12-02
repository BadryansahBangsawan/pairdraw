import bedrock from '@lobehub/icons-static-svg/icons/bedrock-color.svg?raw'
import claude from '@lobehub/icons-static-svg/icons/claude-color.svg?raw'
import claudeCode from '@lobehub/icons-static-svg/icons/claudecode-color.svg?raw'
import codex from '@lobehub/icons-static-svg/icons/codex-color.svg?raw'
import deepseek from '@lobehub/icons-static-svg/icons/deepseek-color.svg?raw'
import fireworks from '@lobehub/icons-static-svg/icons/fireworks-color.svg?raw'
import gemini from '@lobehub/icons-static-svg/icons/gemini-color.svg?raw'
import geminiCLI from '@lobehub/icons-static-svg/icons/geminicli-color.svg?raw'
import kimi from '@lobehub/icons-static-svg/icons/kimi.svg?raw'
import lmstudio from '@lobehub/icons-static-svg/icons/lmstudio.svg?raw'
import meta from '@lobehub/icons-static-svg/icons/meta-color.svg?raw'
import minimax from '@lobehub/icons-static-svg/icons/minimax-color.svg?raw'
import mistral from '@lobehub/icons-static-svg/icons/mistral-color.svg?raw'
import moonshot from '@lobehub/icons-static-svg/icons/moonshot.svg?raw'
import ollama from '@lobehub/icons-static-svg/icons/ollama.svg?raw'
import openai from '@lobehub/icons-static-svg/icons/openai.svg?raw'
import opencode from '@lobehub/icons-static-svg/icons/opencode.svg?raw'
import openrouter from '@lobehub/icons-static-svg/icons/openrouter.svg?raw'
import pi from '@lobehub/icons-static-svg/icons/pi.svg?raw'
import qwen from '@lobehub/icons-static-svg/icons/qwen-color.svg?raw'
import together from '@lobehub/icons-static-svg/icons/together-color.svg?raw'
import vertexAI from '@lobehub/icons-static-svg/icons/vertexai-color.svg?raw'
import xai from '@lobehub/icons-static-svg/icons/xai.svg?raw'
import zai from '@lobehub/icons-static-svg/icons/zai.svg?raw'

import type { ProviderLogoID } from '@/app/ai/models/provider-logo'
import { createDeferred } from '@/app/runtime/deferred'

/**
 * Canvas cursor labels draw with Skia, which cannot mount a Vue icon. The app rasterizes the
 * provider's own SVG (the same LobeHub files ProviderLogoMark resolves) once, and the renderer
 * draws those bytes in the label, so the canvas shows the real mark too.
 */
const SVG: Readonly<Partial<Record<ProviderLogoID, string>>> = {
  anthropic: claude,
  openai,
  google: gemini,
  openrouter,
  deepseek,
  zai,
  minimax,
  xai,
  meta,
  kimi,
  moonshot,
  mistral,
  qwen,
  together,
  fireworks,
  opencode,
  'amazon-bedrock': bedrock,
  'google-vertex': vertexAI,
  ollama,
  lmstudio,
  'claude-code': claudeCode,
  codex,
  'gemini-cli': geminiCLI,
  pi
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
  const svg = SVG[logo]
  if (!svg || typeof document === 'undefined') {
    failed.add(logo)
    return Promise.resolve(null)
  }
  const task = rasterize(svg).then((bytes) => {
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
