import { log, ui } from './runtime.ts'

export function showsDocument(): boolean {
  return ui.showsDocument
}

export const activeTab = { value: null as { id: string; kind: string } | null }

export function closeTab(_id: string): void {
  log('stub:closeTab')
}

export function setAutosaveForOpenDocuments(value: boolean): void {
  ui.store.autosaveEnabled = value
}

export function switchAdjacentTab(_step: number): void {
  log('stub:switchAdjacentTab')
}
