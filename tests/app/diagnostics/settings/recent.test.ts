import 'fake-indexeddb/auto'
import { beforeEach, expect, test } from 'bun:test'

import { effectScope, nextTick } from 'vue'

import { diagnosticsMessages } from '@pairdraw/vue/i18n'

import { diagnostics } from '@/app/diagnostics'
import { recordToolCompleted } from '@/app/diagnostics/events/ai'
import { recordRuntimeError } from '@/app/diagnostics/events/runtime'
import { useRecentDiagnostics } from '@/app/diagnostics/settings/recent'
import { summarizeDiagnosticEvent } from '@/app/diagnostics/summary'
import type { DiagnosticEvent } from '@/app/diagnostics/types'

const summarize = (event: DiagnosticEvent) =>
  summarizeDiagnosticEvent(event, diagnosticsMessages.get())

beforeEach(async () => {
  await diagnostics.clear()
})

async function flush(): Promise<void> {
  await nextTick()
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 10)
  })
  await nextTick()
}

test('resets a filtered category to all after Clear removes it so later events stay visible', async () => {
  recordToolCompleted({ tool: 'render', durationMs: 12, mutates: false, failed: false }, {})
  const scope = effectScope()
  try {
    const recent = scope.run(() => useRecentDiagnostics(summarize, async () => undefined))
    if (!recent) throw new Error('Expected scope result')
    await flush()

    recent.category.value = 'ai'
    await flush()
    expect(recent.total.value).toBe(1)

    await diagnostics.clear()
    await flush()

    recordRuntimeError(new Error('after clear'), 'window')
    await flush()

    expect<string>(recent.category.value).toBe('all')
    expect(recent.total.value).toBe(1)
  } finally {
    scope.stop()
  }
})

test('resets a filtered category to all when retention pruning removes its events', async () => {
  recordToolCompleted({ tool: 'render', durationMs: 12, mutates: false, failed: false }, {})
  await flush()
  recordRuntimeError(new Error('newer event'), 'window')

  const scope = effectScope()
  try {
    const recent = scope.run(() => useRecentDiagnostics(summarize, async () => undefined))
    if (!recent) throw new Error('Expected scope result')
    await flush()

    recent.category.value = 'ai'
    await flush()
    expect(recent.total.value).toBe(1)

    await diagnostics.prune(1)
    await flush()

    expect<string>(recent.category.value).toBe('all')
    expect(recent.total.value).toBe(1)
  } finally {
    scope.stop()
  }
})

test('keeps the selected category when other categories are recorded', async () => {
  recordToolCompleted({ tool: 'render', durationMs: 12, mutates: false, failed: false }, {})
  const scope = effectScope()
  try {
    const recent = scope.run(() => useRecentDiagnostics(summarize, async () => undefined))
    if (!recent) throw new Error('Expected scope result')
    await flush()

    recent.category.value = 'ai'
    await flush()

    recordRuntimeError(new Error('unrelated runtime event'), 'window')
    await flush()

    expect(recent.category.value).toBe('ai')
    expect(recent.total.value).toBe(1)
  } finally {
    scope.stop()
  }
})
