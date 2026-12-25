import { reactive } from 'vue'

import { randomHex } from '@pairdraw/scene-graph/random'

import type { Swatch } from '../demo/palette'

/** A text or a note a visitor put on a stop, in pixels of the stage. */
export interface Item {
  id: string
  kind: 'text' | 'note'
  x: number
  y: number
  text: string
  color: Swatch | null
}

/** What visitors put on each stop lives as long as the page; nothing is sent or kept. */
export function createItems() {
  const items = reactive<Item[]>([])
  return {
    items,
    add(kind: Item['kind'], x: number, y: number): string {
      const id = randomHex(8)
      items.push({ id, kind, x, y, text: '', color: null })
      return id
    },
    remove(id: string): void {
      const at = items.findIndex((item) => item.id === id)
      if (at !== -1) items.splice(at, 1)
    }
  }
}
export type Items = ReturnType<typeof createItems>
