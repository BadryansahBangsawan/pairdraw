// Node loader hooks for Vite's `?raw` imports (the TS original imports `fig.kiwi?raw`), used only
// when recording and gating the original under node.
import { existsSync, readFileSync, statSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { dirname, resolve as resolvePath } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

export async function load(url, context, next) {
  if (url.startsWith('file:') && url.endsWith('?raw')) {
    const text = await readFile(fileURLToPath(url.slice(0, -4)), 'utf8')
    return { format: 'module', source: `export default ${JSON.stringify(text)}`, shortCircuit: true }
  }
  return next(url, context)
}

const isFile = (path) => existsSync(path) && statSync(path).isFile()
const packages = new Map()

/** The `imports` field of the package that holds `url`, or null. */
function importsOf(url) {
  const file = fileURLToPath(url)
  for (let dir = dirname(file); ; dir = dirname(dir)) {
    if (packages.has(dir)) return packages.get(dir)
    const manifest = resolvePath(dir, 'package.json')
    if (isFile(manifest)) {
      const imports = JSON.parse(readFileSync(manifest, 'utf8')).imports ?? null
      packages.set(dir, { dir, imports })
      return packages.get(dir)
    }
    if (dirname(dir) === dir) return null
  }
}

/**
 * `#name/sub` through the importing package's `imports`, then a directory index: node maps
 * `#core/*` to `./src/*.ts` and stops at an exact file, while bun (the app's own runner) also
 * resolves `src/geometry/index.ts` for `#core/geometry`.
 */
export async function resolve(specifier, context, next) {
  try {
    return await next(specifier, context)
  } catch (error) {
    const missing = error?.code === 'ERR_MODULE_NOT_FOUND' || error?.code === 'ERR_UNSUPPORTED_DIR_IMPORT'
    if (!missing || !specifier.startsWith('#') || !context.parentURL?.startsWith('file:')) throw error
    const pkg = importsOf(context.parentURL)
    for (const [pattern, target] of Object.entries(pkg?.imports ?? {})) {
      if (typeof target !== 'string') continue
      const [prefix, suffix = ''] = pattern.split('*')
      const exact = !pattern.includes('*')
      if (exact ? specifier !== prefix : !specifier.startsWith(prefix) || !specifier.endsWith(suffix)) continue
      const star = exact ? '' : specifier.slice(prefix.length, specifier.length - suffix.length)
      for (const file of [target, target.replace(/\.ts$/, '/index.ts')]) {
        const path = resolvePath(pkg.dir, file.replace('*', star))
        if (isFile(path)) return next(pathToFileURL(path).href, context)
      }
    }
    throw error
  }
}
