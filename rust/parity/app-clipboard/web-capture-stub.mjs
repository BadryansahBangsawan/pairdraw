// The `@pairdraw/web-capture` seam for the parity driver: scripted seam answers for the app
// clipboard functions, plus the real TS functions for the driver's seam builder.
import {
  encodeWebCaptureClipboard,
  hasWebCaptureClipboardMarker as realMarker,
  readWebCaptureClipboard as realRead,
} from '../../../packages/web-capture/src/clipboard.ts'
import { webCaptureDesignDocument as realDesignDocument } from '../../../packages/web-capture/src/design-document.ts'
import {
  hasWebContent as realHasContent,
  sanitizeWebHTML as realSanitize,
} from '../../../packages/web-capture/src/sanitize.ts'

export const realReadWebCaptureClipboard = realRead
export const realSanitizeWebHTML = realSanitize
export const realHasWebContent = realHasContent
export const realWebCaptureDesignDocument = realDesignDocument
export { encodeWebCaptureClipboard }

let seam = { read: { kind: 'none' }, style: { kind: 'none' } }

export function setWebSeam(value) {
  seam = value && typeof value === 'object' && !Array.isArray(value)
    ? value
    : { read: { kind: 'none' }, style: { kind: 'none' } }
}

function text(value) {
  return typeof value === 'string' ? value : ''
}

function truthy(value) {
  if (value === undefined || value === null || value === false || value === 0 || value === '') return false
  if (typeof value === 'number' && Number.isNaN(value)) return false
  return true
}

function throwThrown(spec) {
  if (spec && typeof spec === 'object' && spec.isError === false) throw spec.value
  const message =
    typeof spec === 'string'
      ? spec
      : spec && typeof spec === 'object' && typeof spec.message === 'string'
        ? spec.message
        : String(spec)
  throw new Error(message)
}

export function hasWebCaptureClipboardMarker(html) {
  return realMarker(typeof html === 'string' ? html : '')
}

export function readWebCaptureClipboard(_html) {
  const read = seam.read && typeof seam.read === 'object' ? seam.read : {}
  const kind = typeof read.kind === 'string' ? read.kind : ''
  if (kind === 'invalid') return { ok: false, error: 'invalid' }
  if (kind === 'tooLarge') return { ok: false, error: 'too-large' }
  if (kind === 'unsupportedVersion') return { ok: false, error: 'unsupported-version' }
  if (kind === 'error') throwThrown(read.error === undefined ? null : read.error)
  if (kind !== 'capture') return null
  return {
    ok: true,
    capture: {
      source: { title: text(read.title), url: '' },
      truncated: truthy(read.truncated),
      __designDocument: read.document === undefined ? null : read.document,
    },
  }
}

export function webCaptureDesignDocument(capture) {
  return capture && typeof capture === 'object' ? capture.__designDocument ?? null : null
}

export function sanitizeWebHTML(_html) {
  const style = seam.style && typeof seam.style === 'object' ? seam.style : {}
  const kind = typeof style.kind === 'string' ? style.kind : ''
  if (kind === 'document' || kind === 'error') return '<p>Hello</p>'
  return ''
}

export function hasWebContent(sanitized) {
  return typeof sanitized === 'string' && sanitized.length > 0
}
