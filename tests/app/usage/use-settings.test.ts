import { afterAll, afterEach, beforeEach, expect, spyOn, test } from 'bun:test'

import { defineComponent, h, nextTick, type Ref } from 'vue'

import { diagnostics, type DiagnosticEvent } from '@/app/diagnostics'
import { useDiagnosticsSettings } from '@/app/diagnostics/settings'
import { useUsageSettings } from '@/app/usage/settings/use'

import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

const { usageEnabled } = useDiagnosticsSettings()
const usageWhenLoaded = usageEnabled.value

// The switch is a shared storage ref; leave it as this file found it for the other suites.
afterAll(() => {
  usageEnabled.value = usageWhenLoaded
})

/** What the diagnostics store holds for these tests: one counted reply and its model step. */
const recordedUsage: DiagnosticEvent[] = [
  {
    id: 'step-1',
    timestamp: 0,
    category: 'ai',
    level: 'info',
    name: 'model.step.completed',
    attributes: {
      provider: 'openrouter',
      model: 'test/model',
      inputTokens: 120,
      outputTokens: 30,
      cacheReadTokens: null,
      cacheWriteTokens: null
    }
  },
  {
    id: 'chat-1',
    timestamp: 0,
    category: 'ai',
    level: 'info',
    name: 'chat.completed',
    attributes: { finishReason: 'stop' }
  }
]

let restoreList: () => void = () => undefined

beforeEach(() => {
  usageEnabled.value = true
  // The composable is what these tests check; the stored events themselves are summarizeUsage's
  // tests, and a spy keeps this file independent of whichever diagnostics store the run uses.
  const spy = spyOn(diagnostics, 'list').mockResolvedValue(recordedUsage)
  restoreList = () => spy.mockRestore()
})

afterEach(() => {
  restoreList()
})

/** Mounts a component using the panel's composable and returns its live summary. */
async function mountUsageSummary(): Promise<{ summary: Ref; unmount: () => void }> {
  let summary: Ref | undefined
  const probe = defineComponent({
    setup() {
      summary = useUsageSettings().summary as Ref
      return () => h('div')
    }
  })
  const app = createTestRenderer().createApp(probe)
  app.mount(hostNode())
  await settle()
  return {
    summary: summary as Ref,
    unmount: () => app.unmount()
  }
}

/** Lets the composable's async refresh finish. */
async function settle(): Promise<void> {
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
  await Promise.resolve()
}

test('turning Usage history on while the panel is open shows the recorded usage', async () => {
  usageEnabled.value = false
  const mounted = await mountUsageSummary()
  try {
    expect(mounted.summary.value.requests).toBe(0)

    usageEnabled.value = true
    await settle()

    expect(mounted.summary.value.requests).toBe(1)
    expect(mounted.summary.value.inputTokens).toBe(120)
  } finally {
    mounted.unmount()
  }
})

test('turning Usage history off while the panel is open clears the totals', async () => {
  const mounted = await mountUsageSummary()
  try {
    expect(mounted.summary.value.requests).toBe(1)
    expect(mounted.summary.value.inputTokens).toBe(120)

    usageEnabled.value = false
    await settle()

    expect(mounted.summary.value.requests).toBe(0)
    expect(mounted.summary.value.inputTokens).toBeNull()
    expect(mounted.summary.value.models).toEqual([])
  } finally {
    mounted.unmount()
  }
})
