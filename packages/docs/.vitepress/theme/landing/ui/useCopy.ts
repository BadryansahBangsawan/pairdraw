import { onUnmounted, shallowRef } from 'vue'

import { COPIED_MS } from './copy'

/** Copies a text, and says so for a moment. */
export function useCopy() {
  const copied = shallowRef(false)
  let timer = 0
  onUnmounted(() => window.clearTimeout(timer))
  return {
    copied,
    async copy(text: string): Promise<void> {
      try {
        await navigator.clipboard.writeText(text)
      } catch {
        // Without permission the text stays selectable where it stands.
        return
      }
      copied.value = true
      window.clearTimeout(timer)
      timer = window.setTimeout(() => (copied.value = false), COPIED_MS)
    }
  }
}
