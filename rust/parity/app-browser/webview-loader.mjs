import { registerHooks } from 'node:module'

const fake = (name) => new URL(`./${name}`, import.meta.url).href

const fakes = {
  '@tauri-apps/api/core': fake('fake-core.mjs'),
  '@tauri-apps/api/event': fake('fake-event.mjs'),
  '@/app/editor/clipboard/paste/web': fake('fake-paste.mjs'),
}

registerHooks({
  resolve(specifier, context, nextResolve) {
    const target = fakes[specifier]
    if (target) return { url: target, shortCircuit: true }
    return nextResolve(specifier, context)
  },
  load(url, context, nextLoad) {
    if (url.endsWith('/src/app/browser/bridge.ts')) {
      // Vite replaces `import.meta.env.DEV`; Node has no import.meta.env, so the harness
      // supplies the development build's value to exercise the bridge's dev-only guards.
      const result = nextLoad(url, context)
      if (result && typeof result.source === 'string') {
        return {
          ...result,
          source: result.source.replaceAll('import.meta.env.DEV', 'true'),
        }
      }
      if (result && result.source) {
        const text = Buffer.from(result.source).toString('utf8')
        return { ...result, source: text.replaceAll('import.meta.env.DEV', 'true') }
      }
    }
    return nextLoad(url, context)
  },
})
