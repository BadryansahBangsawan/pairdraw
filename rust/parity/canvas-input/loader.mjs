// Node loader hooks for the canvas-input parity driver: `?raw` imports of Vite assets become the
// file's text as a default export, as the app's bundler does.
import { registerHooks } from 'node:module'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const ALIASES = [
  ['@/', 'src/'],
  ['#vue/', 'packages/vue/src/'],
  ['#core/', 'packages/core/src/'],
  ['#fig/', 'packages/fig/src/'],
  ['#cli/', 'packages/cli/src/'],
  ['#mcp/', 'packages/mcp/src/'],
  ['#cloud/', 'packages/cloud/src/'],
  ['#dom-css/', 'packages/dom-css/src/'],
  ['#tests/', 'tests/'],
  ['#vite-config/', 'vite/'],
  ['@pairdraw/cloud/', 'packages/cloud/src/']
]

registerHooks({
  resolve(specifier, context, nextResolve) {
    // The tsconfig aliases reach package sources that `package.json` `imports` only partly maps,
    // and a directory module (`raster`, `canvas`) has no `*.ts` file beside it; resolve the
    // file, `.vue`, or directory index the way tsconfig does.
    const queryAt = specifier.indexOf('?')
    const bare = queryAt < 0 ? specifier : specifier.slice(0, queryAt)
    const query = queryAt < 0 ? '' : specifier.slice(queryAt)
    for (const [alias, dir] of ALIASES) {
      if (!bare.startsWith(alias)) continue
      const base = `${root}${dir}${bare.slice(alias.length)}`
      for (const candidate of [base, `${base}.ts`, `${base}.vue`, `${base}/index.ts`]) {
        if (existsSync(candidate) && statSync(candidate).isFile()) {
          return { url: `${pathToFileURL(candidate).href}${query}`, shortCircuit: true }
        }
      }
      break
    }
    return nextResolve(specifier, context)
  },
  load(url, context, nextLoad) {
    if (url.endsWith('?raw')) {
      const path = fileURLToPath(url.slice(0, -4))
      const text = readFileSync(path, 'utf8')
      return {
        format: 'module',
        source: `export default ${JSON.stringify(text)}`,
        shortCircuit: true
      }
    }
    return nextLoad(url, context)
  }
})
