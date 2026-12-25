<script setup lang="ts">
import { useLandingMessages } from '../content/messages'
import { STOPS } from './stops'
import { useTour } from './useTour'

/** The whole canvas in the corner: every stop is a door. */
const messages = useLandingMessages()
const { at, go } = useTour()

const PLACES = [
  [10, 62, 40, 26],
  [30, 20, 40, 26],
  [66, 48, 36, 26],
  [92, 14, 36, 26],
  [112, 58, 34, 26],
  [134, 22, 32, 26]
] as const
</script>

<template>
  <nav class="map" :aria-label="messages.map">
    <svg viewBox="0 0 176 114" aria-hidden="true">
      <path
        d="M30 75C40 40 40 33 50 33S70 60 84 61S96 30 110 27S120 70 129 71S140 40 150 35"
        fill="none"
        stroke="#9C9E95"
        stroke-width="1.5"
        stroke-dasharray="4 4"
      />
    </svg>
    <a
      v-for="(stop, index) in STOPS"
      :key="stop.id"
      :href="`#${stop.id}`"
      :title="messages.stops[index]"
      :aria-label="messages.stops[index]"
      :aria-current="index === at ? 'location' : undefined"
      :data-tone="stop.tone"
      :class="stop.tone"
      :style="{
        left: `${PLACES[index][0]}px`,
        top: `${PLACES[index][1]}px`,
        width: `${PLACES[index][2]}px`,
        height: `${PLACES[index][3]}px`
      }"
      @click.prevent.stop="go(index)"
    />
  </nav>
</template>

<style scoped>
.map {
  position: fixed;
  bottom: 24px;
  left: 32px;
  z-index: 20;
  display: none;
  border-radius: 22px;
  width: 176px;
  height: 114px;
  background: #fff;
  box-shadow: 0 8px 28px rgb(20 21 18 / 0.16);
}

.tour .map {
  display: block;
}

a {
  position: absolute;
  border-radius: 7px;
  box-shadow: 0 0 0 1px rgb(20 21 18 / 0.12);
  transition:
    transform 0.25s var(--pd-pop),
    box-shadow 0.25s;
}

.paper {
  background: #e6e5de;
}

.clay {
  background: #d97757;
}

.forest {
  background: #1f3d2e;
}

.white {
  background: #fff;
}

.night {
  background: #141512;
}

.orange {
  background: #ff5b2e;
}

/* Reaches past its picture, to a size a finger or a shaky hand can hit. */
a::after {
  position: absolute;
  inset: -4px;
  content: '';
}

a:hover {
  transform: scale(1.12);
}

a[aria-current] {
  box-shadow: 0 0 0 3px var(--pd-accent);
}

a[data-tone='orange'][aria-current] {
  box-shadow:
    0 0 0 2px #fff,
    0 0 0 4px #141512;
}

@media (max-height: 640px) {
  .map {
    transform: scale(0.8);
    transform-origin: left bottom;
  }
}
</style>
