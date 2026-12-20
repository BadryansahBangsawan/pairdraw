// The `@tauri-apps/plugin-clipboard-manager` fake the parity driver drives.
function makeError(spec) {
  if (spec && typeof spec === 'object' && spec.isError === false) {
    return spec.value === undefined ? null : spec.value
  }
  const message =
    typeof spec === 'string'
      ? spec
      : spec && typeof spec === 'object' && typeof spec.message === 'string'
        ? spec.message
        : String(spec)
  return new Error(message)
}

export const plugin = {
  reads: [],
  writeHtmlError: null,
  writeTextError: null,
  writeImageError: null,
  calls: [],
  reset() {
    this.reads = []
    this.writeHtmlError = null
    this.writeTextError = null
    this.writeImageError = null
    this.calls = []
  },
  configure(config = {}) {
    this.reads = Array.isArray(config.reads) ? [...config.reads] : []
    this.writeHtmlError = config.writeHtmlError ?? null
    this.writeTextError = config.writeTextError ?? null
    this.writeImageError = config.writeImageError ?? null
  },
  takeCalls() {
    const out = this.calls
    this.calls = []
    return out
  },
}

export async function readText() {
  plugin.calls.push(['readText'])
  const next = plugin.reads.shift()
  if (next && typeof next === 'object' && Object.prototype.hasOwnProperty.call(next, 'error')) {
    throw makeError(next.error)
  }
  if (!next || typeof next !== 'object') return null
  return typeof next.value === 'string' ? next.value : null
}

export async function writeHtml(html, plainText) {
  plugin.calls.push(['writeHtml', html, plainText ?? null])
  if (plugin.writeHtmlError) throw makeError(plugin.writeHtmlError)
}

export async function writeText(text) {
  plugin.calls.push(['writeText', text])
  if (plugin.writeTextError) throw makeError(plugin.writeTextError)
}

export async function writeImage(png) {
  plugin.calls.push(['writeImage', Array.from(png)])
  if (plugin.writeImageError) throw makeError(plugin.writeImageError)
}
