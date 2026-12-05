import { tryOnScopeDispose } from '@vueuse/core'
import { onMounted, ref, watch } from 'vue'

import { diagnostics } from '@/app/diagnostics'
import { isUsageEnabled } from '@/app/diagnostics/settings'
import { summarizeUsage, type UsageSummary } from '@/app/usage'

export function useUsageSettings() {
  let version = 0
  let disposed = false

  const summary = ref<UsageSummary>(summarizeUsage([]))

  async function refresh() {
    const request = ++version
    const events = await diagnostics.list()
    if (!disposed && request === version && isUsageEnabled()) summary.value = summarizeUsage(events)
  }

  function clear(): void {
    version++
    summary.value = summarizeUsage([])
  }

  onMounted(() => {
    if (!isUsageEnabled()) return

    void refresh()
  })

  // The switch is a plain storage ref, so no diagnostic event follows it; follow it here.
  watch(isUsageEnabled, (enabled) => {
    if (enabled) void refresh()
    else clear()
  })

  const unsubscribe = diagnostics.subscribe(() => {
    if (isUsageEnabled()) void refresh()
    else clear()
  })

  tryOnScopeDispose(() => {
    disposed = true
    unsubscribe()
  })

  return { summary }
}
