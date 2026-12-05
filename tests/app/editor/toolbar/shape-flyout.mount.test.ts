import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { h, type Component } from 'vue'
import type * as CompilerSfc from 'vue/compiler-sfc'

import { TOOL_SHORTCUTS, type Tool } from '@pairdraw/core'

import {
  normalizeToolbarLayout,
  toolbarItems,
  type ToolbarEntry
} from '@/app/editor/toolbar/layout'
import { toolShortcutLabels } from '@/app/editor/toolbar/shortcuts'

import { repoPath } from '#tests/helpers/paths'
import { createTestRenderer, hostNode, type HostNode } from '#tests/helpers/vue/renderer'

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

const STUBS_MODULE = `
import { defineComponent, h } from 'vue'

export const ToolbarRoot = defineComponent({
  setup(_, { slots }) {
    return () => h('div', { 'data-stub': 'toolbar-root' }, slots.default?.())
  }
})

export const Tip = defineComponent({
  props: { label: String, side: String },
  setup(_, { slots }) {
    return () => h('div', { 'data-stub': 'tip' }, slots.default?.())
  }
})

export const ShapeToolButton = defineComponent({
  props: { mobile: Boolean, ui: Object },
  setup() {
    return () => h('span', 'SHAPE_TOOL_BUTTON')
  }
})

export const ToolButton = defineComponent({
  props: { label: String, active: Boolean, mobile: Boolean, icon: null, ui: Object },
  setup(props) {
    return () => h('span', 'TOOL_BUTTON:' + (props.label ?? ''))
  }
})

export const ToolFlyout = defineComponent({
  props: {
    tool: Object,
    activeTool: String,
    selectedTool: String,
    toolIcons: Object,
    toolLabels: Object,
    toolShortcuts: Object,
    ui: Object,
    mobile: Boolean
  },
  setup(props, { slots }) {
    return () =>
      h('div', [
        h('span', 'FLYOUT:' + props.tool?.key + ':' + (props.tool?.flyout ?? []).join(',') + ':' + props.selectedTool),
        ...(slots.default ? [h('span', 'FLYOUT_SLOT_START'), ...(slots.default({ label: '' }) ?? []), h('span', 'FLYOUT_SLOT_END')] : [])
      ])
  }
})

export const ToolbarActionGroup = defineComponent({
  setup() {
    return () => h('span', 'ACTION_GROUP')
  }
})

export const ToolbarItem = defineComponent({
  props: { tool: String },
  setup(_, { slots }) {
    return () => h('div', slots.default?.({ active: false, actions: { select: () => undefined } }))
  }
})

export const AnimatePresence = defineComponent({
  setup(_, { slots }) {
    return () => h('div', slots.default?.())
  }
})

const passthrough = defineComponent({
  setup(_, { slots }) {
    return () => h('div', slots.default?.())
  }
})

export const motion = { button: passthrough, div: passthrough }
export const IconStub = passthrough
export const animationsEnabled = false
export const useMotionTransitions = () => ({ quick: {}, layout: {} })
export const useMenuMessages = () => ({ previousToolbarCategory: 'Prev', nextToolbarCategory: 'Next' })
`

const SHORTCUTS = toolShortcutLabels(TOOL_SHORTCUTS, 'mac')
const LABELS: Readonly<Record<Tool, string>> = Object.fromEntries(
  (Object.keys(TOOL_SHORTCUTS) as Tool[]).map((tool) => [tool, tool])
) as Record<Tool, string>
const ICONS = Object.fromEntries(
  (Object.keys(TOOL_SHORTCUTS) as Tool[]).map((tool) => [tool, () => null])
)

async function compileToolbarSfc(
  relativeSource: string,
  id: string,
  replacements: [string, string][]
) {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const source = readFileSync(repoPath(relativeSource), 'utf8')
  const { descriptor, errors } = sfc.parse(source, { filename: relativeSource })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, { id, inlineTemplate: true })
  let content = compiled.content
  for (const [from, to] of replacements) content = content.replaceAll(from, to)

  const dir = mkdtempSync(join(repoPath('.'), `.${id}-mount-`))
  writeFileSync(join(dir, 'stubs.ts'), STUBS_MODULE)
  writeFileSync(
    join(dir, 'shape-btn.ts'),
    `export { ShapeToolButton as default } from './stubs.ts'`
  )
  writeFileSync(join(dir, 'tool-btn.ts'), `export { ToolButton as default } from './stubs.ts'`)
  writeFileSync(join(dir, 'flyout.ts'), `export { ToolFlyout as default } from './stubs.ts'`)
  writeFileSync(join(dir, 'tip.ts'), `export { Tip as default } from './stubs.ts'`)
  writeFileSync(
    join(dir, 'action-group.ts'),
    `export { ToolbarActionGroup as default } from './stubs.ts'`
  )
  writeFileSync(join(dir, 'icon.ts'), `export { IconStub as default } from './stubs.ts'`)
  writeFileSync(
    join(dir, 'toolbar-primitives.ts'),
    `export { getToolbarToolSelection, isToolbarToolActive } from '@pairdraw/vue/primitives/Toolbar'\nexport { ToolbarItem } from './stubs.ts'`
  )
  const componentPath = join(dir, `${id}.ts`)
  writeFileSync(componentPath, content)
  const module = (await import(`${pathToFileURL(componentPath).href}?v=${Date.now()}`)) as {
    default: Component
  }
  return { component: module.default, dir }
}

function collectText(node: HostNode): string[] {
  const out = node.text ? [node.text] : []
  for (const child of node.children) out.push(...collectText(child))
  return out
}

function renderToTexts(component: Component, props: Record<string, unknown>): string[] {
  const renderer = createTestRenderer()
  const root = hostNode()
  const app = renderer.createApp({ render: () => h(component, props) })
  app.mount(root)
  const texts = collectText(root)
  app.unmount()
  return texts
}

function groupedItems(groups: ToolbarEntry[][]) {
  const layout = normalizeToolbarLayout(groups, [])
  return toolbarItems(layout, LABELS, SHORTCUTS)
}

test('DesktopToolbar renders ToolFlyout when tools are grouped under SHAPE_WITH_TEXT', async () => {
  const { component, dir } = await compileToolbarSfc(
    'src/components/toolbar/DesktopToolbar.vue',
    'desktop-toolbar',
    [
      ["'reka-ui'", "'./stubs.ts'"],
      ["'@pairdraw/vue/primitives/Toolbar'", "'./toolbar-primitives.ts'"],
      ["'@/components/toolbar/ShapeToolButton.vue'", "'./shape-btn.ts'"],
      ["'@/components/toolbar/ToolButton.vue'", "'./tool-btn.ts'"],
      ["'@/components/toolbar/ToolFlyout.vue'", "'./flyout.ts'"],
      ["'@/components/ui/overlay/Tip.vue'", "'./tip.ts'"]
    ]
  )
  try {
    const items = groupedItems([['SELECT'], ['SHAPE_WITH_TEXT', 'CONNECTOR']])
    const withShapeSelected = renderToTexts(component, {
      items,
      activeTool: 'SELECT',
      flyoutSelections: new Map(),
      toolIcons: ICONS,
      toolLabels: LABELS,
      toolShortcuts: SHORTCUTS
    })
    expect(withShapeSelected).toContain(
      'FLYOUT:SHAPE_WITH_TEXT:SHAPE_WITH_TEXT,CONNECTOR:SHAPE_WITH_TEXT'
    )
    expect(withShapeSelected).toContain('SHAPE_TOOL_BUTTON')

    const withConnectorSelected = renderToTexts(component, {
      items,
      activeTool: 'CONNECTOR',
      flyoutSelections: new Map(),
      toolIcons: ICONS,
      toolLabels: LABELS,
      toolShortcuts: SHORTCUTS
    })
    expect(withConnectorSelected).toContain(
      'FLYOUT:SHAPE_WITH_TEXT:SHAPE_WITH_TEXT,CONNECTOR:CONNECTOR'
    )
    expect(withConnectorSelected).not.toContain('FLYOUT_SLOT_START')
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('MobileToolbar renders ToolFlyout when tools are grouped under SHAPE_WITH_TEXT', async () => {
  const { component, dir } = await compileToolbarSfc(
    'src/components/toolbar/MobileToolbar.vue',
    'mobile-toolbar',
    [
      ["'motion-v'", "'./stubs.ts'"],
      ["'reka-ui'", "'./stubs.ts'"],
      ["'~icons/lucide/chevron-left'", "'./icon.ts'"],
      ["'~icons/lucide/chevron-right'", "'./icon.ts'"],
      ["'@pairdraw/vue/i18n'", "'./stubs.ts'"],
      ["'@pairdraw/vue/primitives/Toolbar'", "'./toolbar-primitives.ts'"],
      ["'@/app/shell/motion'", "'./stubs.ts'"],
      ["'@/app/shell/motion/transitions'", "'./stubs.ts'"],
      ["'@/components/toolbar/ShapeToolButton.vue'", "'./shape-btn.ts'"],
      ["'@/components/toolbar/ToolbarActionGroup.vue'", "'./action-group.ts'"],
      ["'@/components/toolbar/ToolButton.vue'", "'./tool-btn.ts'"],
      ["'@/components/toolbar/ToolFlyout.vue'", "'./flyout.ts'"]
    ]
  )
  try {
    const tools = groupedItems([['SELECT'], ['SHAPE_WITH_TEXT', 'CONNECTOR']]).flatMap((item) =>
      item.kind === 'tool' ? [item.tool] : []
    )
    const rendered = renderToTexts(component, {
      tools,
      activeTool: 'SELECT',
      flyoutSelections: new Map(),
      toolIcons: ICONS,
      toolLabels: LABELS,
      toolShortcuts: SHORTCUTS,
      mobileCategory: 0,
      slideDirection: 1,
      hasPrev: false,
      hasNext: true,
      editActions: [],
      arrangeActions: []
    })
    expect(rendered).toContain('FLYOUT:SHAPE_WITH_TEXT:SHAPE_WITH_TEXT,CONNECTOR:SHAPE_WITH_TEXT')
    expect(rendered).toContain('SHAPE_TOOL_BUTTON')
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
