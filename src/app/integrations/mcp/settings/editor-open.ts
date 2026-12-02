import { ref, type Ref } from 'vue'

/**
 * The MCP connection editor's open/close state. `PanelDrillIn` emits `closed` only after the
 * detail has slid away; a new edit can start during that slide, so the close must not reset it.
 */
export interface MCPEditorOpen {
  readonly editing: Ref<boolean>
  /**
   * Marks the editor open when `start` succeeds. The pending window is tracked so a close that
   * lands meanwhile leaves the edit to fill in.
   */
  open(start: () => Promise<boolean>): Promise<boolean>
  close(): void
  /** Settles the editor after its leave transition only when no newer edit is opening. */
  closed(reset: () => void): void
}

export function createMCPEditorOpen(): MCPEditorOpen {
  const editing = ref(false)
  let opening = 0
  return {
    editing,
    async open(start) {
      opening += 1
      try {
        if (!(await start())) return false
        editing.value = true
        return true
      } finally {
        opening -= 1
      }
    },
    close() {
      editing.value = false
    },
    closed(reset) {
      if (!editing.value && opening === 0) reset()
    }
  }
}
