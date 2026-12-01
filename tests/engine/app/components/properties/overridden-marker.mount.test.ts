import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { h, nextTick, type Component } from 'vue'
// The compiler is loaded from the bun store at runtime (its version is discovered there), so the
// module can only be typed statically via vue's re-export.
import type * as CompilerSfc from 'vue/compiler-sfc'

import { repoPath } from '#tests/helpers/paths'
import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

/**
 * The marker is a `<script setup>` SFC, and this suite mounts it the way an app does: compiled with
 * the compiler Vite uses, against stub store and i18n modules. That is the only gate that executes
 * the component's setup, so a name that shadows a prop inside a computed shows up here.
 */
// Bundled between the store entries as the Vue plugin's dependency; the repo has no top-level copy.
// The entry is named for the compiler version, so take the one matching the `vue` the suite runs.
const vueVersion = /"version":\s*"([^"]+)"/.exec(
  readFileSync(repoPath('node_modules/vue/package.json'), 'utf8')
)?.[1]
if (!vueVersion) throw new Error('vue has no version')
const entries = readdirSync(repoPath('node_modules/.bun'))
const compilerEntry =
  entries.find((entry) => entry === `@vue+compiler-sfc@${vueVersion}`) ??
  entries.find((entry) => entry.startsWith('@vue+compiler-sfc@'))
if (!compilerEntry) throw new Error('@vue/compiler-sfc is not in the bun store')
const SFC_PATH = join(
  repoPath('node_modules/.bun'),
  compilerEntry,
  'node_modules/@vue/compiler-sfc/dist/compiler-sfc.cjs.js'
)

const STORE_STUB = `
export const useEditorStore = () => ({
  state: { selectedIds: new Set(['layer']) },
  canOverrideFields: () => Boolean((globalThis as never as { markerState: { canOverride: boolean } }).markerState?.canOverride),
  overriddenFields: () =>
    (globalThis as never as { markerState: { overridden: ReadonlySet<string> } }).markerState?.overridden ??
    new Set<string>(),
  resetLayerOverrideFields: () => undefined
})
`

const I18N_STUB = `
export const useI18n = () => ({
  panels: new Proxy({} as Record<string, string>, { get: () => 'Reset override' })
})
`

const ICON_BUTTON_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  props: { label: String },
  setup(props) {
    return () => h('button', { 'data-label': props.label })
  }
})
`

async function markerComponent() {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const source = readFileSync(repoPath('src/components/properties/OverriddenMarker.vue'), 'utf8')
  const { descriptor, errors } = sfc.parse(source, { filename: 'OverriddenMarker.vue' })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, { id: 'marker', inlineTemplate: true })
  const rewritten = compiled.content
    .replaceAll("'@/app/editor/active-store'", "'./ed-store.ts'")
    .replaceAll("'@pairdraw/vue/i18n'", "'./i18n.ts'")
    .replaceAll("'@/components/ui/button/IconButton.vue'", "'./icon-button.ts'")

  const dir = mkdtempSync(join(repoPath('.'), '.marker-mount-'))
  writeFileSync(join(dir, 'ed-store.ts'), STORE_STUB)
  writeFileSync(join(dir, 'i18n.ts'), I18N_STUB)
  writeFileSync(join(dir, 'icon-button.ts'), ICON_BUTTON_STUB)
  writeFileSync(
    join(dir, 'override-marker.ts'),
    readFileSync(repoPath('src/app/editor/overrides/marker-visibility.ts'), 'utf8')
  )
  const markerPath = join(dir, 'marker.ts')
  writeFileSync(markerPath, rewritten)
  const module = (await import(`${pathToFileURL(markerPath).href}?v=${Date.now()}`)) as {
    default: Component
  }
  return { component: module.default, dir }
}

function mountErrors(component: Component, props: Record<string, unknown>) {
  const renderer = createTestRenderer()
  const root = hostNode()
  const errors: string[] = []
  const original = console.error
  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(' '))
  }
  try {
    // The custom renderer's app, not runtime-dom's: no document is needed to mount a marker.
    const app = renderer.createApp({ render: () => h(component, props) })
    app.mount(root)
    return errors
  } finally {
    console.error = original
  }
}

test('renders the reset marker for an overridden layer without throwing', async () => {
  const { component, dir } = await markerComponent()
  try {
    ;(globalThis as never as { markerState: unknown }).markerState = {
      canOverride: true,
      overridden: new Set(['fills'])
    }
    const errors = mountErrors(component, { nodeId: 'layer', fields: ['fills'] })
    await nextTick()
    expect(errors.join('\n')).not.toContain('fields.some is not a function')
    expect(errors).toEqual([])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('renders nothing for a layer with no override', async () => {
  const { component, dir } = await markerComponent()
  try {
    ;(globalThis as never as { markerState: unknown }).markerState = {
      canOverride: true,
      overridden: new Set<string>()
    }
    const errors = mountErrors(component, { nodeId: 'layer', fields: ['fills'] })
    await nextTick()
    expect(errors).toEqual([])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
