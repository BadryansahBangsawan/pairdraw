<script setup lang="ts">
import type { Component } from 'vue'
import IconChevronDown from '~icons/lucide/chevron-down'
import IconChevronUp from '~icons/lucide/chevron-up'
import IconColour from '~icons/lucide/droplet'
import IconNote from '~icons/lucide/message-circle'
import IconMove from '~icons/lucide/mouse-pointer-2'
import IconBox from '~icons/lucide/square-dashed'
import IconText from '~icons/lucide/type'

import { useLandingMessages } from '../content/messages'
import { SWATCHES, type Swatch } from '../demo/palette'
import { STOPS, TOOLS, type Tool } from './stops'
import { useTour } from './useTour'

/** The tools, which work on the page itself, and the way to the next stop. */
const emit = defineEmits<{ place: [tool: Tool] }>()
const messages = useLandingMessages()
const { at, go, tool, swatch } = useTour()

const ICONS: Record<Tool, Component> = {
  move: IconMove,
  box: IconBox,
  text: IconText,
  colour: IconColour,
  note: IconNote
}
const COLOURS: readonly Swatch[] = ['caramel', 'matcha', 'chili', 'sky', 'sand']

function take(next: Tool, event: MouseEvent): void {
  tool.value = next
  // A key press has no place on the canvas to click afterwards, so the thing is put in the middle.
  if (event.detail === 0) emit('place', next)
}
</script>

<template>
  <div class="dock" :data-tone="STOPS[at].tone" data-own-keys>
    <div
      v-if="tool === 'colour' && STOPS[at].id !== 'colour'"
      class="colours"
      role="group"
      :aria-label="messages.dock.colour"
    >
      <button
        v-for="name in COLOURS"
        :key="name"
        type="button"
        :title="messages.colour.names[name]"
        :aria-label="messages.colour.names[name]"
        :aria-pressed="swatch === name"
        :style="{ background: SWATCHES[name] }"
        @click="swatch = name"
      />
    </div>
    <div class="tools" role="toolbar" :aria-label="messages.dock.label">
      <button
        v-for="name in TOOLS"
        :key="name"
        type="button"
        class="tool"
        :aria-pressed="tool === name"
        :aria-label="messages.dock[name]"
        :title="messages.dock[name]"
        @click="take(name, $event)"
      >
        <component :is="ICONS[name]" />
        <span v-if="tool === name">{{ messages.dock[name] }}</span>
      </button>
      <span class="gap" />
      <button
        type="button"
        class="step"
        :aria-label="messages.dock.previous"
        :title="messages.dock.previous"
        :disabled="at === 0"
        @click="go(at - 1)"
      >
        <IconChevronUp />
      </button>
      <span class="count" aria-live="polite">
        <span class="site-hidden">{{ messages.stops[at] }}</span>
        {{ at + 1 }}/{{ STOPS.length }}
      </span>
      <button
        type="button"
        class="step next"
        :aria-label="messages.dock.next"
        :title="messages.dock.next"
        :disabled="at === STOPS.length - 1"
        @click="go(at + 1)"
      >
        <IconChevronDown />
      </button>
    </div>
  </div>
</template>

<style scoped>
.dock {
  position: fixed;
  bottom: 24px;
  left: 50%;
  z-index: 21;
  display: none;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  transform: translateX(-50%);
}

.tour .dock {
  display: flex;
}

.tools,
.colours {
  display: flex;
  align-items: center;
  gap: 3px;
  border-radius: 29px;
  padding: 6px;
  height: 58px;
  background: #141512;
  color: #f2f1ec;
  transition: background 0.4s;
}

[data-tone='night'] > div {
  background: #2b2c26;
}

.colours {
  gap: 8px;
  padding: 0 10px;
}

.colours button {
  border: 0;
  border-radius: 50%;
  width: 38px;
  height: 38px;
  cursor: pointer;
  transition: transform 0.2s var(--pd-pop);
}

.colours button[aria-pressed='true'] {
  box-shadow:
    0 0 0 3px #141512,
    0 0 0 5px #fff;
}

.colours button:hover {
  transform: scale(1.12);
}

.tool,
.step {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 0;
  border-radius: 23px;
  width: 46px;
  height: 46px;
  background: transparent;
  color: inherit;
  cursor: pointer;
}

.tool:hover {
  background: #2b2c26;
}

[data-tone='night'] .tool:hover,
[data-tone='night'] .next {
  background: #3a3b34;
}

.tool[aria-pressed='true'] {
  padding: 0 18px 0 17px;
  width: auto;
  background: var(--pd-accent) !important;
  color: #141512;
  font: 700 14px var(--pd-body);
}

.tool[aria-pressed='true']:focus-visible {
  outline-color: #fff;
}

svg {
  width: 20px;
  height: 20px;
}

.gap {
  width: 14px;
}

.step {
  width: 34px;
}

.next {
  width: 46px;
  background: #2b2c26;
}

.step:disabled {
  color: #7c7e75;
  cursor: default;
}

.count {
  font: 700 14px var(--pd-body);
  font-variant-numeric: tabular-nums;
}
</style>
