import { nextTick, watch, type Ref } from 'vue'

import { useViewportKind } from '@pairdraw/vue/editor/viewport-kind'

import { activeTab } from '@/app/tabs'

/**
 * Focuses Home's file search when the Home tab opens, without raising a touch keyboard and
 * without taking focus from the location tabs the person just used.
 */
export function useHomeSearchFocus(
  searchInput: Readonly<Ref<{ focus: (options?: FocusOptions) => void } | null>>
): void {
  const { isTouch } = useViewportKind()
  watch(
    () => activeTab.value?.id,
    (_id, _previousId, onCleanup) => {
      const tab = activeTab.value
      if (isTouch.value || !tab || tab.kind === 'document') return
      const tabId = tab.id
      const previousFocus = document.activeElement
      if (previousFocus instanceof HTMLElement && previousFocus.closest('[role="tablist"]')) {
        return
      }
      let cancelled = false
      onCleanup(() => {
        cancelled = true
      })
      void nextTick(() => {
        if (cancelled || isTouch.value || activeTab.value?.id !== tabId) return
        if (document.activeElement !== previousFocus) return
        searchInput.value?.focus({ preventScroll: true })
      })
    },
    { immediate: true, flush: 'post' }
  )
}
