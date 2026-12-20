// Node loader hook for the desktop-media parity driver: redirects the three modules the app
// wires to Vue/storage/CanvasKit to the scripted fakes in this folder. Use with `--import`:
//   --import="file://$PWD/rust/parity/desktop-media/mocks/hook.mjs"
import { registerHooks } from 'node:module'

const here = new URL('./', import.meta.url)
const map = {
  '@/app/settings/credentials/app': new URL('credentials-app.ts', here).href,
  '@pairdraw/core/canvaskit': new URL('core-canvaskit.ts', here).href,
  '@pairdraw/core/vector': new URL('core-vector.ts', here).href
}

registerHooks({
  resolve(specifier, context, nextResolve) {
    const mocked = map[specifier]
    if (mocked) return { url: mocked, shortCircuit: true }
    return nextResolve(specifier, context)
  }
})
