<script setup lang="ts">
import { computed, shallowRef, useTemplateRef, watch } from 'vue'

import type { Vector } from '@pairdraw/scene-graph/primitives'

import AgentBox, { type Box } from '../demo/AgentBox.vue'
import { BRAND, SWATCHES, tryPaint } from '../demo/palette'
import { MIN_BOX } from '../demo/plan'
import CanvasItem from '../items/CanvasItem.vue'
import { createItems } from '../items/useItems'
import { followPointer } from '../motion/useDrag'
import { STOPS, type Tool } from './stops'
import { useTour } from './useTour'
import { STAGE } from './window'

/**
 * One stop of the canvas: its place under the camera, its stage of 1440 by 900, and what the
 * tools of the dock do on it.
 */
const { index, box = null } = defineProps<{
  index: number
  /** A box that is there from the start, for an agent to fill. */
  box?: Box | null
}>()
const stop = STOPS[index]
const { onCanvas, scale, tool, swatch, pan, at } = useTour()
const stage = useTemplateRef<HTMLElement>('stage')

const drawn = shallowRef<Box | null>(null)
const drawing = shallowRef(false)
const palette = shallowRef(BRAND)
/** The first box waits for the visitor to look before the agent shows how it goes. */
const wait = shallowRef(1200)
const { items, add, remove } = createItems()

watch(
  onCanvas,
  (now) => {
    drawn.value = now ? box : null
  },
  { immediate: true }
)
const area = computed(() => (stop.id === 'draw' ? { ...STAGE, height: 790 } : STAGE))

function onStage(at: Vector): Vector {
  const corner = stage.value?.getBoundingClientRect()
  return {
    x: (at.x - (corner?.left ?? 0)) / scale.value,
    y: (at.y - (corner?.top ?? 0)) / scale.value
  }
}

const grown = (next: Box): Box => ({
  ...next,
  width: Math.max(next.width, MIN_BOX.width),
  height: Math.max(next.height, MIN_BOX.height)
})

function drawBox(event: PointerEvent): void {
  const from = onStage({ x: event.clientX, y: event.clientY })
  followPointer(event, {
    move(at) {
      const to = onStage(at)
      if (!drawing.value) palette.value = BRAND
      drawing.value = true
      drawn.value = {
        x: Math.min(from.x, to.x),
        y: Math.min(from.y, to.y),
        width: Math.abs(to.x - from.x),
        height: Math.abs(to.y - from.y)
      }
    },
    release(_at, moved) {
      if (!moved || !drawn.value) return
      drawing.value = false
      wait.value = 250
      drawn.value = grown(drawn.value)
    }
  })
}

function change(next: Box, released: boolean): void {
  drawing.value = !released
  wait.value = 250
  drawn.value = grown(next)
}

function paintBox(): void {
  const verdict = tryPaint(palette.value, 'main', SWATCHES[swatch.value])
  const second = verdict.ok ? verdict : tryPaint(palette.value, 'button', SWATCHES[swatch.value])
  if (second.ok) palette.value = second.palette
}

function down(event: PointerEvent): void {
  if (!onCanvas.value || event.button !== 0 || !(event.target instanceof Element)) return
  const { target } = event
  if (tool.value === 'colour' && target.closest('.agent-box .paper')) {
    paintBox()
    return
  }
  if (target.closest('a, button, input, textarea, [role="slider"], [data-grab]')) return
  // Words are for selecting with the Move tool only when a drag does not start on them.
  event.preventDefault()
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
  if (tool.value === 'box') drawBox(event)
  else if (tool.value === 'text' || tool.value === 'note') {
    const { x, y } = onStage({ x: event.clientX, y: event.clientY })
    add(tool.value, x - 12, y - 24)
    tool.value = 'move'
  } else pan(event)
}

/** Puts what a tool makes in the middle of the stop, for hands that do not use a pointer. */
function place(chosen: Tool): void {
  if (chosen === 'box') {
    palette.value = BRAND
    wait.value = 250
    drawn.value = box ? { ...box } : { x: 572, y: 190, width: 296, height: 470 }
  }
  if (chosen === 'text' || chosen === 'note') add(chosen, 580, 400)
}

defineExpose({ place, items })
</script>

<template>
  <section
    :id="stop.id"
    :data-stop="index"
    :data-tone="stop.tone"
    :data-tool="tool"
    class="stop"
    :style="{ '--x': stop.map.x, '--y': stop.map.y }"
    @pointerdown="down"
  >
    <div ref="stage" class="stage">
      <slot :draw="() => place('box')" />
      <template v-if="onCanvas && (at === index || drawn || items.length > 0)">
        <AgentBox
          v-if="drawn"
          :box="drawn"
          :area
          :palette
          :drawing
          :wait="at === index || wait !== 1200 ? wait : null"
          @change="change"
          @again="place('box')"
        />
        <CanvasItem v-for="item in items" :key="item.id" :item @remove="remove(item.id)" />
      </template>
    </div>
  </section>
</template>

<style scoped>
.stop {
  position: relative;
  box-sizing: border-box;
  min-height: 100svh;
  overflow: clip;
  scroll-snap-align: start;
}

.stage {
  position: relative;
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  margin: 0 auto;
  padding: 92px 20px 20px;
  max-width: 720px;
  min-height: 100svh;
}

[data-tone='paper'] {
  background: #e6e5de;
  color: #141512;
}

[data-tone='clay'] {
  background: #d97757;
  color: #141512;
}

[data-tone='forest'] {
  background: #1f3d2e;
  color: #f6efe2;
}

[data-tone='white'] {
  background: #fff;
  color: #141512;
}

[data-tone='night'] {
  background: #141512;
  color: #f2f1ec;
}

[data-tone='orange'] {
  background: #ff5b2e;
  color: #141512;
}

.tour .stop {
  position: absolute;
  top: calc(var(--y) / 150 * 100vh);
  left: calc(var(--x) / 240 * 100vw);
  width: 100vw;
  height: 100vh;
  min-height: 0;
  contain: layout paint;
  touch-action: none;
  user-select: none;
}

.tour .stage {
  position: absolute;
  top: 50%;
  left: 50%;
  display: block;
  margin: -450px 0 0 -720px;
  padding: 0;
  width: 1440px;
  max-width: none;
  height: 900px;
  min-height: 0;
  transform: scale(var(--s, 1));
}

.tour [data-tool='box'] {
  cursor: crosshair;
}

.tour [data-tool='text'] {
  cursor: text;
}

.tour [data-tool='move'] {
  cursor: grab;
}

.tour [data-tool='note'] {
  cursor: copy;
}
</style>
