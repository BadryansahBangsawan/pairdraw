import { registerHooks } from 'node:module'

const stub = new URL('./vue-stub.mjs', import.meta.url).href
const iconStub = new URL('./vue-stub.mjs', import.meta.url).href

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (/\.vue(\?.*)?$/.test(specifier) || specifier.startsWith('~icons/')) {
      return { url: stub, shortCircuit: true }
    }
    return nextResolve(specifier, context)
  }
})
