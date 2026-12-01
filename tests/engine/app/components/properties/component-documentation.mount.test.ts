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
 * Mounts `ComponentDocumentationSection.vue` the way the app does (the Vue compiler's SFC output),
 * against stub store, i18n and field modules, so the panel's edit rules execute: only a component
 * or component set is editable, and each commit is one undoable graph write.
 */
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

interface DocsState {
  selected: string[]
  nodes: Record<string, Record<string, unknown>>
  calls: { id: string; changes: Record<string, unknown>; action: string }[]
}

interface FieldsState {
  props: Record<string, unknown>
  emit: (event: string, ...args: unknown[]) => void
}

const STORE_STUB = `
const config = () => (globalThis as never as { docsState: {
  selected: string[]
  nodes: Record<string, unknown>
  calls: { id: string; changes: Record<string, unknown>; action: string }[]
} }).docsState
export const useEditorStore = () => ({
  state: { selectedIds: new Set(config().selected) },
  graph: { getNode: (id: string) => config().nodes[id] ?? null },
  updateNodeWithUndo: (id: string, changes: Record<string, unknown>, action: string) => {
    config().calls.push({ id, changes, action })
  }
})
`

const I18N_STUB = `
export const useI18n = () => ({
  panels: new Proxy({} as Record<string, string>, { get: (_target, key) => String(key) })
})
`

const PANEL_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  props: { label: String },
  setup(props, { slots }) {
    return () => h('section', { 'data-panel': props.label ?? '' }, slots.default?.())
  }
})
`

const FIELDS_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  props: ['description', 'link', 'readOnly', 'invalid'],
  emits: ['update:description', 'update:link', 'commitDescription', 'commitLink'],
  setup(props, { emit }) {
    ;(globalThis as never as { docsFields: unknown }).docsFields = { props, emit }
    return () => h('div', {
      'data-stub': 'fields',
      'data-readonly': String(props.readOnly),
      'data-invalid': String(props.invalid)
    })
  }
})
`

async function sectionComponent() {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const source = readFileSync(
    repoPath('src/components/properties/component-properties/ComponentDocumentationSection.vue'),
    'utf8'
  )
  const { descriptor, errors } = sfc.parse(source, { filename: 'Section.vue' })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, { id: 'docs-section', inlineTemplate: true })
  const rewritten = compiled.content
    .replaceAll("'@/app/editor/active-store'", "'./ed-store.ts'")
    .replaceAll("'@pairdraw/vue/i18n'", "'./i18n.ts'")
    .replaceAll("'@/components/ui/panel/PanelSection.vue'", "'./panel.ts'")
    .replaceAll("'./ComponentDocumentationFields.vue'", "'./fields.ts'")
  const dir = mkdtempSync(join(repoPath('.'), '.docs-mount-'))
  writeFileSync(join(dir, 'ed-store.ts'), STORE_STUB)
  writeFileSync(join(dir, 'i18n.ts'), I18N_STUB)
  writeFileSync(join(dir, 'panel.ts'), PANEL_STUB)
  writeFileSync(join(dir, 'fields.ts'), FIELDS_STUB)
  const sectionPath = join(dir, 'section.ts')
  writeFileSync(sectionPath, rewritten)
  const module = (await import(`${pathToFileURL(sectionPath).href}?v=${Date.now()}`)) as {
    default: Component
  }
  return { component: module.default, dir }
}

function mount(component: Component, nodeId: string, state: DocsState) {
  ;(globalThis as never as { docsState: DocsState }).docsState = state
  ;(globalThis as never as { docsFields?: FieldsState }).docsFields = undefined
  const renderer = createTestRenderer()
  const app = renderer.createApp({ render: () => h(component, { nodeId }) })
  app.mount(hostNode())
}

function fields(): FieldsState {
  const value = (globalThis as never as { docsFields?: FieldsState }).docsFields
  if (!value) throw new Error('the fields were not rendered')
  return value
}

function componentNode(overrides: Record<string, unknown> = {}) {
  return {
    id: 'c1',
    type: 'COMPONENT',
    symbolDescription: '',
    symbolLinks: [],
    ...overrides
  }
}

test('a component is editable and commits each field once', async () => {
  const { component: section, dir } = await sectionComponent()
  try {
    const state: DocsState = { selected: ['c1'], nodes: { c1: componentNode() }, calls: [] }
    mount(section, 'c1', state)
    await nextTick()
    expect(fields().props.readOnly).toBe(false)

    fields().emit('commitDescription')
    fields().emit('commitLink')
    await nextTick()
    expect(state.calls).toEqual([])

    fields().emit('update:description', 'A button.')
    fields().emit('commitDescription')
    fields().emit('update:link', 'https://example.com/button')
    fields().emit('commitLink')
    await nextTick()
    expect(state.calls).toEqual([
      {
        id: 'c1',
        changes: { symbolDescription: 'A button.' },
        action: 'Edit component description'
      },
      {
        id: 'c1',
        changes: { symbolLinks: [{ uri: 'https://example.com/button' }] },
        action: 'Edit component documentation link'
      }
    ])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a component set is editable', async () => {
  const { component: section, dir } = await sectionComponent()
  try {
    mount(section, 's1', {
      selected: ['s1'],
      nodes: { s1: { ...componentNode(), id: 's1', type: 'COMPONENT_SET' } },
      calls: []
    })
    await nextTick()
    expect(fields().props.readOnly).toBe(false)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('an instance shows its main component read-only and writes nothing', async () => {
  const { component: section, dir } = await sectionComponent()
  try {
    const state: DocsState = {
      selected: ['i1'],
      nodes: {
        i1: { id: 'i1', type: 'INSTANCE', componentId: 'c1' },
        c1: componentNode({
          symbolDescription: 'Main text',
          symbolLinks: [{ uri: 'https://example.com/docs' }]
        })
      },
      calls: []
    }
    mount(section, 'i1', state)
    await nextTick()
    expect(fields().props.readOnly).toBe(true)
    expect(fields().props.description).toBe('Main text')

    fields().emit('commitDescription')
    fields().emit('commitLink')
    await nextTick()
    expect(state.calls).toEqual([])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('an instance with no documentation hides the section', async () => {
  const { component: section, dir } = await sectionComponent()
  try {
    mount(section, 'i1', {
      selected: ['i1'],
      nodes: { i1: { id: 'i1', type: 'INSTANCE', componentId: 'c1' }, c1: componentNode() },
      calls: []
    })
    await nextTick()
    expect((globalThis as never as { docsFields?: FieldsState }).docsFields).toBeUndefined()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a multi-selection hides the section', async () => {
  const { component: section, dir } = await sectionComponent()
  try {
    mount(section, 'c1', {
      selected: ['c1', 'c2'],
      nodes: { c1: componentNode(), c2: componentNode({ id: 'c2' }) },
      calls: []
    })
    await nextTick()
    expect((globalThis as never as { docsFields?: FieldsState }).docsFields).toBeUndefined()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
