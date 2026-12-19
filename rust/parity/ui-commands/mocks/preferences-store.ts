import { ui } from './runtime.ts'

export const appPreferences = {
  get value() {
    return {
      comments: { showOnCanvas: ui.commentsShowOnCanvas },
      editing: { nudge: { ...ui.nudge } }
    }
  }
}

export function updateFilesAutosave(value: boolean): void {
  ui.store.autosaveEnabled = value
}
