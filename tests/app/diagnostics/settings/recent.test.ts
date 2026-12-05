import 'fake-indexeddb/auto'
import { beforeEach, expect, test } from 'bun:test'

import { effectScope, nextTick } from 'vue'

import { diagnostics } from '@/app/diagnostics'
import { recordToolCompleted } from '@/app/diagnostics/events/ai'
import { recordRuntimeError } from '@/app/diagnostics/events/runtime'
import { useRecentDiagnostics } from '@/app/diagnostics/settings/recent'
import { summarizeDiagnosticEvent } from '@/app/diagnostics/summary'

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
    const recent = scope.run(() =>
      useRecentDiagnostics(summarizeDiagnosticEvent, async () => undefined)
    )
    if (!recent) throw new Error('Expected scope result')
    await flush()

    recent.category.value = 'ai'
    await flush()
    expect(recent.total.value).toBe(1)

    await diagnostics.clear()
    await flush()

    recordRuntimeError(new Error('after clear'), 'window')
    await flush()

    expect(recent.category.value).toBe('all')
    expect(recent.total.value).toBe(1)
  } finally {
    scope.stop()
  }
})
