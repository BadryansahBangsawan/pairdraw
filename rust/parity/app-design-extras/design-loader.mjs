import { registerHooks } from 'node:module'

const stubs = new URL('./design-stubs.mjs', import.meta.url).href
const STUBBED = [
  '@/app/shell/ui',
  '@/app/document/export/files',
  '@/app/document/io/browser',
  '@/app/document/io/watch/watcher',
  '@/app/editor/clipboard/text',
  '@/app/tabs',
  '@/app/storage/idb',
  '@pairdraw/core/io/formats/fig',
]

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (STUBBED.includes(specifier)) {
      return { url: stubs, shortCircuit: true }
    }
    return nextResolve(specifier, context)
  },
})
