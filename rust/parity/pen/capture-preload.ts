/**
 * Bun preload that turns the `.pen` reader calls the pen package tests make into documents for
 * the `graph.ts` driver: every text `parsePenFile` or `parsePenDocument` reads is appended to
 * `PEN_CAPTURE` as one JSON line `{"text": ..., "options": {...}}`, where `options` keeps the
 * plain-value read options (`images` as base64, `fonts`); options holding functions (`layout`,
 * `icons`, the warning callbacks) are noted as `"functions": [...]` and dropped.
 *
 * `record --from-tests` captures only calls to the driver's own exports, which the package tests
 * never make, so the documents reach `inputs.jsonl` through this preload and `build-inputs.ts`:
 *
 *     PEN_CAPTURE=<file> bun test --preload ./rust/parity/pen/capture-preload.ts packages/pen/tests
 *
 * Wrapping happens with `mock.module`, which re-exports the original functions; the tests run the
 * TS reader unchanged.
 */
import { appendFileSync } from 'node:fs'
import { join } from 'node:path'

import { mock } from 'bun:test'
import { fromUint8Array } from 'js-base64'

const root = join(import.meta.dir, '..', '..', '..')
const out = process.env.PEN_CAPTURE ?? '/dev/null'

const pen = await import(join(root, 'packages/pen/src/index.ts'))
// Taken before `mock.module` replaces the module these came from.
const { parsePenFile, parsePenDocument } = pen

function captured(text: unknown, options: unknown): void {
  if (typeof text !== 'string') return
  const plain: Record<string, unknown> = {}
  const functions: string[] = []
  if (typeof options === 'object' && options !== null) {
    for (const [key, value] of Object.entries(options)) {
      if (typeof value === 'function' || (typeof value === 'object' && value !== null && 'draw' in value)) {
        functions.push(key)
      } else if (key === 'images' && value instanceof Map) {
        plain.images = Object.fromEntries(
          [...value].map(([url, data]: [string, Uint8Array]) => [url, fromUint8Array(data)])
        )
      } else if (key === 'fonts' && value instanceof Map) {
        plain.fonts = Object.fromEntries(value)
      } else if (value instanceof Map) {
        functions.push(key)
      }
    }
  }
  appendFileSync(out, JSON.stringify({ text, options: plain, functions }) + '\n')
}

mock.module('@pairdraw/pen', () => ({
  ...pen,
  parsePenFile(text: string, options?: unknown) {
    captured(text, options)
    return parsePenFile(text, options)
  },
  parsePenDocument(text: string) {
    captured(text, undefined)
    return parsePenDocument(text)
  }
}))
