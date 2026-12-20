// Node loader hooks for the app-clipboard parity driver: stubs UI/browser/native modules the
// driver cannot load in Node, points type-barrel imports at the real TS leaf modules, and resolves
// extensionless relative, `@/` and `@pairdraw/*` imports the way the app's bundler does.
import { existsSync, statSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = (name) => new URL(`./${name}`, import.meta.url).href
const root = new URL('../../../', import.meta.url).href
const rootPath = fileURLToPath(root)

const targets = [
  [/\/app\/shell\/ui(\.ts)?$/, here('ui-stub.mjs')],
  [/\/app\/code\/code-styler(\.ts)?$/, here('code-styler-stub.mjs')],
  [/\/app\/code\/html-styler(\.ts)?$/, here('html-styler-stub.mjs')],
  [/plugin-clipboard-manager$/, here('tauri-stub.mjs')],
  [/^@pairdraw\/dom-css$|\/packages\/dom-css\/src(\/index\.ts)?$/, here('dom-css-stub.mjs')],
  [
    /^@pairdraw\/core\/io\/formats\/code$|\/packages\/core\/src\/io\/formats\/code(\/index\.ts)?$/,
    `${root}packages/core/src/io/formats/code/detect.ts`,
  ],
  [
    /^@pairdraw\/core\/io\/formats\/svg$|\/packages\/core\/src\/io\/formats\/svg(\/index\.ts)?$/,
    `${root}packages/core/src/io/formats/svg/metadata.ts`,
  ],
  [
    /^@pairdraw\/mermaid$|\/packages\/mermaid\/src(\/index\.ts)?$/,
    `${root}packages/mermaid/src/detect.ts`,
  ],
  [
    /^@pairdraw\/fig\/clipboard$|\/packages\/fig\/src\/clipboard(\/index\.ts)?$/,
    `${root}packages/fig/src/clipboard/import.ts`,
  ],
  [/^@pairdraw\/core$|\/packages\/core\/src\/index\.ts$/, here('core-stub.mjs')],
  [/^@pairdraw\/web-capture$|\/packages\/web-capture\/src\/index\.ts$/, here('web-capture-stub.mjs')],
]

const suffixes = ['.ts', '.tsx', '.mts', '.mjs', '.js', '/index.ts', '/index.mjs', '/index.js']
const isFile = (path) => existsSync(path) && statSync(path).isFile()

function resolveFile(base) {
  if (isFile(base)) return base
  for (const suffix of suffixes) {
    if (isFile(base + suffix)) return base + suffix
  }
  return null
}

function candidates(specifier, context) {
  if (specifier.startsWith('@/')) {
    return [resolveFile(`${rootPath}src/${specifier.slice(2)}`)]
  }
  if (specifier.startsWith('./') || specifier.startsWith('../')) {
    if (!context.parentURL?.startsWith('file:')) return []
    return [resolveFile(fileURLToPath(new URL(specifier, context.parentURL)))]
  }
  if (specifier.startsWith('@pairdraw/')) {
    const rest = specifier.slice('@pairdraw/'.length)
    const slash = rest.indexOf('/')
    const pkg = slash === -1 ? rest : rest.slice(0, slash)
    const sub = slash === -1 ? '' : rest.slice(slash + 1)
    return [
      resolveFile(`${rootPath}packages/${pkg}/src/${sub}`),
      resolveFile(`${rootPath}packages/${pkg}/src`),
    ]
  }
  return []
}

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (/\.vue(\?.*)?$/.test(specifier) || specifier.startsWith('~icons/')) {
      return { url: here('vue-stub.mjs'), shortCircuit: true }
    }
    const decoded = specifier.startsWith('file:') ? fileURLToPath(specifier) : specifier
    for (const [pattern, url] of targets) {
      if (pattern.test(specifier) || pattern.test(decoded)) return { url, shortCircuit: true }
    }
    try {
      return nextResolve(specifier, context)
    } catch (error) {
      const missing =
        error?.code === 'ERR_MODULE_NOT_FOUND' || error?.code === 'ERR_UNSUPPORTED_DIR_IMPORT'
      if (!missing) throw error
      for (const candidate of candidates(specifier, context)) {
        if (candidate) return { url: pathToFileURL(candidate).href, shortCircuit: true }
      }
      throw error
    }
  },
})
