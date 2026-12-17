// The E10 recorder's offline preload (ADR-043): provider metadata, font catalogs and Iconify
// collections are served from the committed recorded responses in `rust/parity/fonts/responses/
// catalog/`, never the network. It imports no core module, so the driver's own hooks (ids reset,
// `?raw`) still register before the driver loads them.
import { readFileSync } from 'node:fs'

const ROOT = new URL('../../fonts/responses/', import.meta.url)
const manifest = JSON.parse(readFileSync(new URL('manifest.json', ROOT), 'utf8'))

function recorded(url) {
  const entry = manifest.exact[url]
  if (!entry) return null
  return new Response(readFileSync(new URL(entry.file, ROOT)), {
    status: entry.status,
    headers: { 'content-type': entry.contentType }
  })
}

const LOOPBACK = /^(localhost|127\.0\.0\.1|\[::1\]|::1)$/
const isLocal = (url) => {
  if (/^(file|data|blob):/i.test(url)) return true
  try {
    return LOOPBACK.test(new URL(url).hostname)
  } catch {
    return true
  }
}
const networkFetch = globalThis.fetch
globalThis.fetch = ((input, init) => {
  const url = typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url
  if (isLocal(url)) return networkFetch(input, init)
  const body = recorded(url)
  if (body) return Promise.resolve(body)
  if (process.env.PAIRDRAW_RECORD_LOG_BLOCKED === '1') console.error(`[stub 404] ${url}`)
  return Promise.resolve(new Response(null, { status: 404, statusText: 'Not Found' }))
})
