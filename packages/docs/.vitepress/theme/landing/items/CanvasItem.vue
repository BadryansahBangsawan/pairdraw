<script setup lang="ts">
import { computed, onMounted, useTemplateRef } from 'vue'
import IconX from '~icons/lucide/x'

import { useLandingMessages } from '../content/messages'
import { INK, SWATCHES } from '../demo/palette'
import { followPointer } from '../motion/useDrag'
import { useTour } from '../tour/useTour'
import type { Item } from './useItems'

/** A text or a note on the canvas: written in place, moved by its edge or with Alt and arrows. */
const { item } = defineProps<{ item: Item }>()
const emit = defineEmits<{ remove: [] }>()
const messages = useLandingMessages()
const { scale, tool, swatch } = useTour()
const field = useTemplateRef<HTMLTextAreaElement>('field')

const hint = computed(() =>
  item.kind === 'text' ? messages.value.dock.writeText : messages.value.dock.writeNote
)
const style = computed(() => {
  const at = { left: `${item.x}px`, top: `${item.y}px` }
  if (!item.color) return at
  const paint = SWATCHES[item.color]
  // Colour goes behind the words, so they stay readable on every stop.
  return { ...at, background: paint, color: INK }
})

onMounted(() => field.value?.focus({ preventScroll: true }))

function grab(event: PointerEvent): void {
  if (tool.value === 'colour') {
    event.preventDefault()
    event.stopPropagation()
    item.color = swatch.value
    return
  }
  if (event.target === field.value && tool.value !== 'move') return
  const start = { x: event.clientX - item.x * scale.value, y: event.clientY - item.y * scale.value }
  followPointer(event, {
    move(at) {
      item.x = (at.x - start.x) / scale.value
      item.y = (at.y - start.y) / scale.value
    },
    release(_at, moved) {
      if (!moved) field.value?.focus({ preventScroll: true })
    }
  })
}

function keys(event: KeyboardEvent): void {
  if (event.key === 'Escape') field.value?.blur()
  if (!event.altKey) return
  const by = { ArrowLeft: [-16, 0], ArrowRight: [16, 0], ArrowUp: [0, -16], ArrowDown: [0, 16] }
  const way = Object.entries(by).find(([key]) => key === event.key)?.[1]
  if (!way) return
  event.preventDefault()
  item.x += way[0]
  item.y += way[1]
}

function leave(): void {
  if (item.text.trim() === '') emit('remove')
}
</script>

<template>
  <div class="item" :data-kind="item.kind" :style data-grab @pointerdown="grab">
    <textarea
      ref="field"
      v-model="item.text"
      rows="1"
      :placeholder="hint"
      :aria-label="hint"
      @keydown="keys"
      @blur="leave"
    />
    <button
      type="button"
      :aria-label="messages.dock.remove"
      :title="messages.dock.remove"
      @pointerdown.stop.prevent
      @click="emit('remove')"
    >
      <IconX />
    </button>
  </div>
</template>

<style scoped>
.item {
  position: absolute;
  z-index: 5;
  display: flex;
  border-radius: 10px;
  cursor: grab;
  touch-action: none;
}

textarea {
  field-sizing: content;
  border: 0;
  padding: 6px 12px;
  min-width: 90px;
  max-width: 520px;
  background: none;
  color: inherit;
  font: 700 44px/1 var(--pd-head);
  letter-spacing: -0.03em;
  outline: none;
  overflow: hidden;
  resize: none;
}

textarea::placeholder {
  color: inherit;
  opacity: 0.75;
}

.item:focus-within {
  box-shadow: 0 0 0 2px var(--pd-accent);
}

[data-kind='note'] {
  border-radius: 6px 24px 24px;
  padding: 10px;
  background: #fff;
  box-shadow: 0 10px 30px rgb(20 21 18 / 0.18);
  color: #141512;
}

[data-kind='note'] textarea {
  min-height: 60px;
  max-width: 280px;
  font: 500 17px/1.4 var(--pd-body);
  letter-spacing: 0;
}

button {
  position: absolute;
  top: -14px;
  right: -14px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  width: 28px;
  height: 28px;
  background: #141512;
  box-shadow: 0 0 0 2px #fff;
  color: #fff;
  opacity: 0;
  cursor: pointer;
}

.item:is(:hover, :focus-within) button {
  opacity: 1;
}

button svg {
  width: 14px;
  height: 14px;
}
</style>
