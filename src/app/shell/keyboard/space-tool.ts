import { useEventListener } from '@vueuse/core'
import type { ComputedRef } from 'vue'

import type { EditorStore } from '@/app/editor/active-store'

import { isButtonActivation } from './focus'

export function bindSpaceHandTool(inputFocused: ComputedRef<boolean>, store: EditorStore) {
  let toolBeforeSpace: typeof store.state.activeTool | null = null
  // A button a pointer pressed keeps focus, so Space would activate it instead of panning, as Figma
  // pans. Remember which button that was: focus moved afterwards by code (a dialog's OK, a menu's
  // roving focus) belongs to something else, and Space stays activation there.
  let pointerPressedButton: HTMLButtonElement | null = null
  useEventListener(
    window,
    'pointerdown',
    (event) => {
      pointerPressedButton =
        event
          .composedPath()
          .find((target): target is HTMLButtonElement => target instanceof HTMLButtonElement) ??
        null
    },
    { capture: true }
  )
  useEventListener(
    window,
    'focusin',
    (event) => {
      if (event.target !== pointerPressedButton) pointerPressedButton = null
    },
    { capture: true }
  )

  function restoreTool() {
    if (toolBeforeSpace === null) return
    store.setTool(toolBeforeSpace)
    toolBeforeSpace = null
  }

  useEventListener(window, 'keydown', (event: KeyboardEvent) => {
    const focusedButton =
      document.activeElement instanceof HTMLButtonElement ? document.activeElement : null
    const pointerFocused = focusedButton !== null && focusedButton === pointerPressedButton
    if (event.code !== 'Space' || (isButtonActivation(event) && !pointerFocused)) return
    if (inputFocused.value || store.state.editingTextId) return
    if (event.metaKey || event.ctrlKey || event.altKey) return
    event.preventDefault()
    if (toolBeforeSpace !== null || store.state.activeTool === 'HAND') return
    toolBeforeSpace = store.state.activeTool
    store.setTool('HAND')
  })

  useEventListener(window, 'keyup', (event: KeyboardEvent) => {
    if (event.code === 'Space') restoreTool()
  })

  useEventListener(window, 'blur', restoreTool)

  return {
    resetToolBeforeSpace() {
      toolBeforeSpace = null
    }
  }
}
