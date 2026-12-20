/**
 * Parity driver for the app editor extras (lane U2L, milestone 4).
 *
 * One async entry `runAppEditorExtrasScript(script)` takes a JSON script and returns a JSON
 * result. Each op calls the TS function at 003ed1ce49; `rust/app-editor-extras-rs/src/port.rs`
 * executes the same script on `rust/shared/app-editor-extras`.
 */
import {
  FRAME_PRESET_CATEGORIES,
  FRAME_RESIZE_PRESET_CATEGORIES,
  FRAME_RESIZE_PRESETS,
  findFrameResizePreset
} from '../../../src/app/editor/frame-presets.ts'
import {
  IMAGE_FILL_MODES,
  imageFillMode,
  withImageFillMode,
  type ImageFillMode
} from '../../../src/app/editor/images/scale-mode.ts'
import { parseImageURL, downloadImageURL } from '../../../src/app/editor/images/url.ts'
import { PLACE_IMAGE_ACCEPT, placeImageFile } from '../../../src/app/editor/place/files.ts'
import {
  registerDocumentFonts,
  documentFontsOf,
  documentFontData,
  isDocumentFontFileName,
  mergeArchiveFonts
} from '../../../packages/core/src/text/font/document.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'

type JsonObject = Record<string, unknown>

/** A preset as the result spells it, and a script field as its type. */
const presetJson = (p: { id: string; name: string; width: number; height: number }) => ({
  id: p.id,
  name: p.name,
  width: p.width,
  height: p.height
})
const text = (value: unknown, fallback = ''): string =>
  typeof value === 'string' ? value : fallback
const num = (value: unknown, fallback = NaN): number =>
  typeof value === 'number' ? value : fallback

function fillFromScript(script: JsonObject) {
  const { keyOrder: _keyOrder, ...fill } = (script.fill ?? {}) as Record<string, unknown>
  return fill
}

/** Script bytes as the ArrayBuffer data fields take; anything else passes through to fail validation. */
function bytesOf(value: unknown): ArrayBuffer {
  if (!Array.isArray(value)) return value as ArrayBuffer
  return new Uint8Array(value.map((b) => Number(b) & 0xff)).buffer
}

async function runScript(script: JsonObject): Promise<unknown> {
  switch (text(script.op)) {
    case 'framePresetCategories':
      return FRAME_PRESET_CATEGORIES.map((c) => ({
        id: c.id,
        labelKey: c.labelKey,
        presets: c.presets.map(presetJson)
      }))
    case 'frameResizePresetCategories':
      return FRAME_RESIZE_PRESET_CATEGORIES.map((c) => ({
        id: c.id,
        labelKey: c.labelKey,
        presets: c.presets.map(presetJson)
      }))
    case 'frameResizePresets':
      return FRAME_RESIZE_PRESETS.map(presetJson)
    case 'findFrameResizePreset': {
      const found = findFrameResizePreset(
        num(script.width),
        num(script.height),
        typeof script.preferredName === 'string' ? script.preferredName : undefined
      )
      return found ? presetJson(found) : null
    }
    case 'imageFillMode':
      return imageFillMode(
        fillFromScript(script) as never,
        (script.picked ?? null) as ImageFillMode | null
      )
    case 'withImageFillMode': {
      const mode = script.mode as ImageFillMode
      if (!IMAGE_FILL_MODES.includes(mode)) return { error: 'invalid mode' }
      const cropStart = script.cropStart ?? undefined
      const next = withImageFillMode(
        fillFromScript(script) as never,
        mode,
        () => cropStart as never
      )
      const { keyOrder: _keyOrder, ...rest } = next as unknown as Record<string, unknown>
      return rest
    }
    case 'imageFillModes':
      return [...IMAGE_FILL_MODES]
    case 'placeImageAccept':
      return PLACE_IMAGE_ACCEPT
    case 'placeImageFile': {
      const bytes = new Uint8Array((script.bytes as number[]).map((b) => b & 0xff))
      const file = placeImageFile(text(script.path), bytes as Uint8Array<ArrayBuffer>)
      return { name: file.name, type: file.type, size: file.size }
    }
    case 'parseImageURL': {
      const url = parseImageURL(text(script.text))
      return url ? { href: url.href, protocol: url.protocol } : null
    }
    case 'downloadImageURL': {
      const responses = (script.responses ?? {}) as Record<
        string,
        { ok?: boolean; status?: number; contentLength?: number; bytes?: number[] } | 'throw'
      >
      const fetcher = async (input: RequestInfo | URL) => {
        const url = String(input)
        const answer = responses[url]
        if (answer === undefined || answer === 'throw') throw new TypeError('fetch failed')
        const body = new Uint8Array((answer.bytes ?? []).map((b) => b & 0xff))
        const headers = new Headers()
        if (answer.contentLength !== undefined) headers.set('content-length', String(answer.contentLength))
        return new Response(body, { status: answer.status ?? 200, headers })
      }
      const result = await downloadImageURL(text(script.text), fetcher as never)
      if (result.ok) return { ok: true, bytes: [...result.bytes] }
      return result.reason === 'status'
        ? { ok: false, reason: result.reason, status: result.status }
        : { ok: false, reason: result.reason }
    }
    case 'numberToString':
      return String(num(script.value, 0))
    case 'registerDocumentFonts': {
      // A fresh graph per call: the document's fonts live beside it in a WeakMap.
      const graph = new SceneGraph()
      const inputs = (script.inputs as Array<Record<string, unknown>>).map((input) => {
        const next: Record<string, unknown> = { data: bytesOf(input.data) }
        if (input.family !== undefined) next.family = input.family
        if (input.style !== undefined) next.style = input.style
        return next
      })
      const out = await registerDocumentFonts(graph, inputs as never)
      const data: Record<string, number | null> = {}
      for (const [family, style] of (script.data ?? []) as Array<[string, string]>) {
        data[`${family}|${style}`] = documentFontData(family, style)?.byteLength ?? null
      }
      return {
        registered: out.registered.map((entry) => ({
          family: entry.family,
          style: entry.style,
          byteLength: entry.data.byteLength
        })),
        skipped: out.skipped,
        fonts: documentFontsOf(graph).map((entry) => ({
          family: entry.family,
          style: entry.style,
          byteLength: entry.data.byteLength
        })),
        data
      }
    }
    case 'isDocumentFontFileName':
      return isDocumentFontFileName(text(script.name))
    case 'mergeArchiveFonts': {
      const graph = new SceneGraph()
      await registerDocumentFonts(
        graph,
        ((script.inputs as Array<Record<string, unknown>>) ?? []).map((input) => ({
          data: bytesOf(input.data),
          ...(input.family !== undefined ? { family: input.family } : {}),
          ...(input.style !== undefined ? { style: input.style } : {})
        })) as never
      )
      const merged = mergeArchiveFonts(graph, new Uint8Array(script.archive as number[]))
      return merged
        ? merged.map((entry) => ({
            family: entry.family,
            style: entry.style,
            byteLength: entry.data.byteLength
          }))
        : null
    }

    default:
      return { error: 'unknown op' }
  }
}

export async function runAppEditorExtrasScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const out = JSON.stringify(await runScript(parsed as JsonObject))
    return out === undefined ? 'null' : out
  } catch (error) {
    return JSON.stringify({ error: error instanceof Error ? error.message : String(error) })
  }
}
