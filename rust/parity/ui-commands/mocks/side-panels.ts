import { ui } from './runtime.ts'

export const layersPanelOpen = {
  get value() {
    return ui.layersPanelOpen
  },
  set value(value: boolean) {
    ui.layersPanelOpen = value
  }
}

export const designPanelOpen = {
  get value() {
    return ui.designPanelOpen
  },
  set value(value: boolean) {
    ui.designPanelOpen = value
  }
}

export function showDesignPanel(): void {
  ui.designPanelOpen = true
}

export function toggleDesignPanel(): void {
  ui.designPanelOpen = !ui.designPanelOpen
}

export function toggleLayersPanel(): void {
  ui.layersPanelOpen = !ui.layersPanelOpen
}
