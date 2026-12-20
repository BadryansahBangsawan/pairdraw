import { registerHooks } from 'node:module'

const here = new URL('./', import.meta.url)
const stub = (name) => new URL(name, here).href

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier === '@pairdraw/core') return { url: stub('core-stub.ts'), shortCircuit: true }
    if (specifier === '@/app/integrations/storage') return { url: stub('storage-stub.mjs'), shortCircuit: true }
    if (specifier === '@/app/integrations/storage/preferences')
      return { url: stub('storage-prefs-stub.mjs'), shortCircuit: true }
    if (specifier === '@vueuse/core') return { url: stub('vueuse-stub.mjs'), shortCircuit: true }
    if (/\.vue(\?.*)?$/.test(specifier) || specifier.startsWith('~icons/'))
      return { url: stub('vue-stub.mjs'), shortCircuit: true }
    return nextResolve(specifier, context)
  }
})
