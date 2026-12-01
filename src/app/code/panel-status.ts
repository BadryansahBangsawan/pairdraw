import { computed, ref, type ComputedRef, type Ref } from 'vue'

/** What the Code panel says about the code and the canvas. */
export type CodePanelStatus = 'idle' | 'updating' | 'updated' | 'error'

/** The visible status line, independent of how the code arrived at its state. */
export type CodePanelText = 'jsxUpToDate' | 'updating' | 'updatedLive' | 'previewFailed'

export interface PanelStatus {
  readonly status: Ref<CodePanelStatus>
  /** The text to show: chosen from the status alone, so an idle empty draft is not called live. */
  readonly text: ComputedRef<CodePanelText>
  /** A person changed the draft; its preview has not rendered it yet. */
  edited(): void
  /**
   * Starts a preview for `version` when it is the current draft and the code is editable. An
   * empty or whitespace draft settles back to idle, where the panel started, instead of waiting
   * forever; a stale run leaves the state to the newer edit's preview. Returns whether the
   * preview should render.
   */
  begin(version: number, readOnly: boolean, draft: string): boolean
  /** The preview for `version` rendered; a stale run cannot speak for the current draft. */
  succeeded(version: number): void
  /** The preview for `version` failed. */
  failed(version: number): void
  /** The panel replaced the code (reset, another source): no preview is pending. */
  reset(): void
}

/** The status the Code panel shows, kept honest about which preview it describes. */
export function createPanelStatus(currentVersion: () => number): PanelStatus {
  const status = ref<CodePanelStatus>('idle')
  const text = computed<CodePanelText>(() => {
    if (status.value === 'updating') return 'updating'
    if (status.value === 'error') return 'previewFailed'
    if (status.value === 'updated') return 'updatedLive'
    return 'jsxUpToDate'
  })
  const current = (version: number) => version === currentVersion()
  return {
    status,
    text,
    edited() {
      status.value = 'updating'
    },
    begin(version, readOnly, draft) {
      if (!current(version) || readOnly) return false
      if (!draft.trim()) {
        status.value = 'idle'
        return false
      }
      status.value = 'updating'
      return true
    },
    succeeded(version) {
      if (current(version)) status.value = 'updated'
    },
    failed(version) {
      if (current(version)) status.value = 'error'
    },
    reset() {
      status.value = 'idle'
    }
  }
}
