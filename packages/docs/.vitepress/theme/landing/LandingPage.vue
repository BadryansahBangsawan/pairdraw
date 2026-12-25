<script setup lang="ts">
import { computed, onMounted, useTemplateRef } from 'vue'

import { provideLandingMessages, type LandingMessages } from './content/messages'
import ColourStop from './stops/ColourStop.vue'
import DrawStop from './stops/DrawStop.vue'
import FilesStop from './stops/FilesStop.vue'
import GetStop from './stops/GetStop.vue'
import PlugStop from './stops/PlugStop.vue'
import RewindStop from './stops/RewindStop.vue'
import { ROUTE, type Tool } from './tour/stops'
import StopStage from './tour/StopStage.vue'
import TourDock from './tour/TourDock.vue'
import TourMap from './tour/TourMap.vue'
import { provideTour } from './tour/useTour'

/** The copy of the page's locale, imported by that locale's `index.md`. */
const { messages } = defineProps<{ messages: LandingMessages }>()
provideLandingMessages(messages)

const viewport = useTemplateRef<HTMLElement>('viewport')
const canvas = useTemplateRef<HTMLElement>('canvas')
const { at, flying } = provideTour(viewport, canvas)

/** The box the first stop is drawn with, for the agent to fill when nobody draws another. */
const FIRST_BOX = { x: 952, y: 112, width: 296, height: 470 }
const STOP_VIEWS = [RewindStop, ColourStop, PlugStop, FilesStop, GetStop]

const first = useTemplateRef('first')
const others = useTemplateRef('others')
const stages = computed(() => [first.value, ...(others.value ?? [])])
const draw = useTemplateRef('draw')
onMounted(() => draw.value?.start())

function place(tool: Tool): void {
  stages.value[at.value]?.place(tool)
}
</script>

<template>
  <div ref="viewport" class="site-page site-light viewport" :data-flying="flying || undefined">
    <TourDock @place="place" />
    <main ref="canvas" class="canvas canvas-dots">
      <svg class="route" viewBox="0 0 1440 900" preserveAspectRatio="none" aria-hidden="true">
        <path :d="ROUTE" vector-effect="non-scaling-stroke" />
      </svg>
      <StopStage ref="first" :index="0" :box="FIRST_BOX">
        <DrawStop ref="draw" @draw="place('box')" />
      </StopStage>
      <StopStage v-for="(view, index) in STOP_VIEWS" :key="index" ref="others" :index="index + 1">
        <component :is="view" />
      </StopStage>
    </main>
    <TourMap />
  </div>
</template>

<style scoped>
.viewport {
  color: #141512;
  font-family: var(--pd-body);
}

.tour .viewport {
  position: fixed;
  inset: 0;
  overflow: clip;
  background: var(--pd-canvas);
}

.viewport[data-panning] {
  cursor: grabbing;
}

.tour .canvas {
  position: absolute;
  top: 0;
  left: 0;
  width: 600vw;
  height: 600vh;
  transform: translate(calc(var(--at-x, 70) / -240 * 100vw), calc(var(--at-y, 520) / -150 * 100vh));
  transform-origin: 0 0;
  background-size: 64px 64px;
}

.route {
  display: none;
}

.tour .route {
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
}

.route path {
  fill: none;
  stroke: var(--pd-accent);
  stroke-width: 12;
}

.tour [data-stop] {
  transition: border-radius 0.3s;
}

.tour [data-flying] :deep([data-stop]),
.tour [data-panning] :deep([data-stop]) {
  border-radius: 48px;
}
</style>

<style>
/* Below each other, the stops catch the scroll without holding it. */
html:not(.tour):has(.viewport) {
  scroll-snap-type: y proximity;
}

html.tour,
html.tour body {
  overflow: hidden;
}

.viewport .canvas [data-tone='paper'] {
  background-color: #e6e5de;
  background-image: radial-gradient(circle, #cfcec4 1.2px, transparent 1.4px);
  background-size: 32px 32px;
}

.viewport .canvas [data-tone='night'] {
  background-color: #141512;
  background-image: radial-gradient(circle, #2b2c26 1.2px, transparent 1.4px);
  background-size: 32px 32px;
}
</style>
