import { log, ui } from './runtime.ts'

export function setCommentsOnCanvas(value: boolean): void {
  log(`stub:setCommentsOnCanvas:${value}`)
  ui.commentsShowOnCanvas = value
}

export function setSnappingPreference(key: 'geometry' | 'objects' | 'pixelGrid', value: boolean): void {
  log(`stub:setSnappingPreference:${key}:${value}`)
  ui.store.snappingPreferences[key] = value
}

export function toggleLayoutGrids(_store: unknown): void {
  log('stub:toggleLayoutGrids')
}

export function togglePixelGrid(_store: unknown): void {
  log('stub:togglePixelGrid')
}
