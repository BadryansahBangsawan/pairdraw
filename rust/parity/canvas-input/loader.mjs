// Node loader hooks for the canvas-input parity driver: `?raw` imports of Vite assets become the
// file's text as a default export, as the app's bundler does.
import { registerHooks } from 'node:module'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

registerHooks({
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
