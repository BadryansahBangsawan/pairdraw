import { beforeEach, expect, test } from 'bun:test'

import { defineComponent, h, nextTick, type Ref } from 'vue'

import { diagnostics } from '@/app/diagnostics'
import { recordChatCompleted, recordModelStepCompleted } from '@/app/diagnostics/events/ai'
import { useDiagnosticsSettings } from '@/app/diagnostics/settings'
import { useUsageSettings } from '@/app/usage/settings/use'

import { createTestRenderer, hostNode } from '#tests/helpers/vue/renderer'

const { usageEnabled } = useDiagnosticsSettings()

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
  await diagnostics.list()
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
}

function recordUsage(): void {
  recordModelStepCompleted({
    provider: 'openrouter',
    model: 'test/model',
    inputTokens: 120,
    outputTokens: 30,
    cacheReadTokens: null,
    cacheWriteTokens: null
  })
  recordChatCompleted({ finishReason: 'stop' })
}

beforeEach(async () => {
  await diagnostics.clear()
  usageEnabled.value = true
})

test('turning Usage history on while the panel is open shows the recorded usage', async () => {
  usageEnabled.value = false
  recordUsage()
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
  recordUsage()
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
