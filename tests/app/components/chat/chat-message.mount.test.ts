import { expect, test } from 'bun:test'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import type { UIMessage } from 'ai'
import { h, nextTick, ref, type Component } from 'vue'
// The compiler is loaded from the bun store at runtime (its version is discovered there), so the
// module can only be typed statically via vue's re-export.
import type * as CompilerSfc from 'vue/compiler-sfc'

import { repoPath } from '#tests/helpers/paths'
import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

/**
 * ChatMessage is a `<script setup>` SFC. This mounts it with the compiler Vite uses against
 * stubbed stores, i18n, and child components, so a prop created fresh on every render shows up as
 * a child re-render. It guards the streamed-reply behaviour: a finished reasoning block must not
 * render again when a later part of the same reply takes a chunk.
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

const I18N_STUB = `
import { computed, shallowRef } from 'vue'

const labels = shallowRef({
  thinking: 'Thinking',
  reasoning: 'Reasoning',
  editMessage: 'Edit message',
  retryRequest: 'Retry',
  thoughtFor: ({ seconds }: { seconds: number }) => \`Thought for \${seconds}s\`
})
export const ai = computed(() => labels.value)
export function setThoughtFor(thoughtFor: (input: { seconds: number }) => string): void {
  labels.value = { ...labels.value, thoughtFor }
}
export function useI18n() {
  return { ai }
}
`

const REASONING_STUB = `
import { defineComponent, h } from 'vue'

export const reasoningProbe = {
  functions: [] as Array<(seconds: number) => string>,
  renders: 0
}
export default defineComponent({
  name: 'ChatReasoning',
  props: {
    text: String,
    display: String,
    streaming: Boolean,
    thinkingLabel: String,
    reasoningLabel: String,
    durationLabel: { type: Function, required: true }
  },
  setup(props) {
    return () => {
      reasoningProbe.renders += 1
      reasoningProbe.functions.push(props.durationLabel as (seconds: number) => string)
      return h('span', props.text)
    }
  }
})
`

const MARKDOWN_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  name: 'ChatMarkdown',
  props: { content: String, mode: String },
  setup(props) {
    return () => h('span', props.content ?? '')
  }
})
`

const CHILD_STUB = `
import { defineComponent, h } from 'vue'
export default defineComponent({
  setup() {
    return () => h('span')
  }
})
`

const STUBS: Record<string, string> = {
  '@pairdraw/vue/i18n': I18N_STUB,
  '@pairdraw/vue/testing': 'export const vTestId = {}',
  '@/app/ai/attachment/presentation/store': `import { ref } from 'vue'
export const attachmentsForMessage = () => ref(undefined)`,
  '@/app/ai/chat/metadata': `export const undoOf = () => null
export const wasStopped = () => false`,
  '@/app/ai/chat/preferences': `import { ref } from 'vue'
export const reasoningDisplay = ref('auto')`,
  '@/app/ai/chat/presentation': `export const visibleUserMessageText = (_id: string, text: string) => text`,
  '@/app/ai/chat/tool-calls/display': `import { isToolUIPart } from 'ai'
export function groupMessageParts(parts: ReadonlyArray<{ type: string }>) {
  const groups: Array<Record<string, unknown>> = []
  parts.forEach((part, index) => {
    if (part.type === 'step-start') return
    if (!isToolUIPart(part as never)) {
      groups.push({ kind: 'part', part, index })
      return
    }
    const last = groups.at(-1)
    if (last?.kind === 'tools') (last.parts as unknown[]).push({ part, index })
    else groups.push({ kind: 'tools', parts: [{ part, index }] })
  })
  return groups
}`,
  '@/app/ai/chat/usage/aggregate': `export const turnUsageOf = () => null
export const estimatedCostUsd = () => null`,
  '@/app/ai/chat/usage/pricing': `import { computed } from 'vue'
export const useDesignModelPricing = () => computed(() => undefined)`,
  '@/components/chat/attachment/ChatAttachmentList.vue': CHILD_STUB,
  '@/components/chat/ChatMarkdown.vue': MARKDOWN_STUB,
  '@/components/chat/ChatReasoning.vue': REASONING_STUB,
  '@/components/chat/reference/ChatReferenceText.vue': CHILD_STUB,
  '@/components/chat/tool/ChatToolCallGroup.vue': CHILD_STUB,
  '@/components/chat/tool/show-node': 'export const showNodeOnCanvas = async () => undefined',
  '@/components/chat/turn/ChatMessageEditor.vue': CHILD_STUB,
  '@/components/chat/turn/ChatTurnActions.vue': CHILD_STUB,
  '@/components/chat/turn/ChatTurnRenders.vue': CHILD_STUB,
  '@/components/chat/ui': `const ui = new Proxy({}, { get: () => () => '' })
export const chatMessageTheme = () => ui`,
  '@/components/ui/button/AppButton.vue': CHILD_STUB,
  '@/components/ui/button/IconButton.vue': CHILD_STUB
}

async function chatMessageComponent() {
  const loaded = (await import(pathToFileURL(SFC_PATH).href)) as {
    default?: typeof CompilerSfc
  } & typeof CompilerSfc
  const sfc = loaded.default ?? loaded
  const source = readFileSync(repoPath('src/components/chat/ChatMessage.vue'), 'utf8')
  const { descriptor, errors } = sfc.parse(source, { filename: 'ChatMessage.vue' })
  if (errors.length > 0) throw errors[0]
  const compiled = sfc.compileScript(descriptor, { id: 'chat-message', inlineTemplate: true })
  const dir = mkdtempSync(join(repoPath('.'), '.chat-message-mount-'))
  let rewritten = compiled.content
  for (const [specifier, content] of Object.entries(STUBS)) {
    const name = `${specifier.replaceAll(/[^a-zA-Z0-9]+/g, '-').replace(/^-/, '')}.ts`
    writeFileSync(join(dir, name), content)
    rewritten = rewritten.replaceAll(`'${specifier}'`, `'./${name}'`)
  }
  const modulePath = join(dir, 'chat-message.ts')
  writeFileSync(modulePath, rewritten)
  const module = (await import(`${pathToFileURL(modulePath).href}?v=${Date.now()}`)) as {
    default: Component
  }
  return { component: module.default, dir }
}

const reasoningPart = { type: 'reasoning', text: 'Plan the card.', state: 'done' }
const firstText = { type: 'text', text: 'Hello', state: 'streaming' }

function assistantMessage(textPart: { type: string; text: string; state: string }): UIMessage {
  return {
    id: 'reply',
    role: 'assistant',
    parts: [reasoningPart, textPart]
  } as UIMessage
}

test('a finished reasoning block keeps its duration label across a streamed chunk', async () => {
  const { component, dir } = await chatMessageComponent()
  try {
    const i18n = (await import(
      `${pathToFileURL(join(dir, 'pairdraw-vue-i18n.ts')).href}?v=${Date.now()}`
    )) as { setThoughtFor: (thoughtFor: (input: { seconds: number }) => string) => void }
    const reasoning = (await import(
      `${pathToFileURL(join(dir, 'components-chat-ChatReasoning-vue.ts')).href}?v=${Date.now()}`
    )) as { reasoningProbe: { functions: Array<(seconds: number) => string>; renders: number } }

    const message = ref<UIMessage>(assistantMessage(firstText))
    const renderer = createTestRenderer()
    const app = renderer.createApp({
      render: () => h(component, { message: message.value, streaming: true })
    })
    app.mount(hostNode())
    await nextTick()

    expect(reasoning.reasoningProbe.renders).toBe(1)
    const durationLabel = reasoning.reasoningProbe.functions[0]
    if (!durationLabel) throw new Error('The reasoning block did not receive a duration label')

    // A streamed chunk: a new message and a new text part, while the reasoning part is done.
    message.value = assistantMessage({ type: 'text', text: 'Hello world', state: 'streaming' })
    await nextTick()

    expect(reasoning.reasoningProbe.renders).toBe(1)
    expect(reasoning.reasoningProbe.functions.at(-1)).toBe(durationLabel)

    // The captured function reads the locale at call time, so the finished label follows it.
    i18n.setThoughtFor(({ seconds }) => `Gedacht ${seconds}s`)
    expect(durationLabel(5)).toBe('Gedacht 5s')
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
