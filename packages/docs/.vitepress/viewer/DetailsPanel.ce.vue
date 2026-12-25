<script setup lang="ts">
// oxlint-disable-next-line pairdraw/vue-component-file-pascal-case -- `.ce.vue` keeps its styles in its script (`show.ts`)
import { onUnmounted, shallowRef } from 'vue'
import IconCopy from '~icons/lucide/copy'
import IconDownload from '~icons/lucide/download'

import type { Details } from './reader'
import type { ViewerWords } from './words'

/** The small panel of the selected layer. */
const { details, words, picture } = defineProps<{
  details: Details
  words: ViewerWords
  /** Makes and saves the layer's PNG. */
  picture: () => Promise<void>
}>()

const copied = shallowRef(false)
const busy = shallowRef(false)
let timer = 0
onUnmounted(() => window.clearTimeout(timer))

async function copy(): Promise<void> {
  try {
    await navigator.clipboard.writeText(details.css)
  } catch {
    return
  }
  copied.value = true
  window.clearTimeout(timer)
  timer = window.setTimeout(() => (copied.value = false), 1600)
}

async function save(): Promise<void> {
  busy.value = true
  try {
    await picture()
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="details" :aria-label="details.name || words.noName">
    <h2>{{ details.name || words.noName }}</h2>
    <div v-if="details.color" class="value color">
      <i :style="{ background: `#${details.color.hex}`, opacity: details.color.alpha }" />
      <b>{{ details.color.name ?? '' }}</b>
      <code>{{ details.color.hex }}</code>
    </div>
    <div v-if="details.corners !== null" class="value">
      <span>{{ words.corners }}</span>
      <b>{{ details.corners }}</b>
    </div>
    <div class="actions">
      <button v-if="details.css" class="copy" type="button" @click="copy">
        <IconCopy /><span aria-live="polite">{{ copied ? words.copied : words.copyCss }}</span>
      </button>
      <button class="png" type="button" :disabled="busy" @click="save">
        <IconDownload />{{ words.png }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.details {
  position: absolute;
  right: 32px;
  bottom: 199px;
  z-index: 3;
  display: grid;
  gap: 12px;
  box-sizing: border-box;
  border-radius: 30px;
  padding: 18px;
  width: 280px;
  background: #fff;
  box-shadow: 0 16px 50px rgb(20 21 18 / 0.2);
}

h2 {
  overflow: hidden;
  margin: 0;
  font: 700 17px/22px var(--pd-body);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.value {
  display: flex;
  align-items: center;
  gap: 12px;
  border-radius: 16px;
  padding: 0 14px;
  height: 48px;
  background: var(--pd-inset);
  font-size: 14px;
}

.color {
  padding-left: 7px;
}

.color i {
  border-radius: 11px;
  width: 34px;
  height: 34px;
  box-shadow: inset 0 0 0 1px rgb(20 21 18 / 0.12);
}

.color b,
.value span {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.value b {
  font-weight: 600;
}

.value span {
  color: var(--pd-text-2);
  font-weight: 500;
}

.value code {
  color: var(--pd-text-2);
  font: 500 13px var(--pd-mono);
}

.actions {
  display: flex;
  gap: 8px;
}

button {
  display: flex;
  align-items: center;
  gap: 9px;
  border: 0;
  border-radius: 23px;
  padding: 0 20px 0 18px;
  height: 46px;
  font: 600 14px var(--pd-body);
  white-space: nowrap;
  cursor: pointer;
}

button svg {
  width: 16px;
  height: 16px;
}

.copy {
  background: #141512;
  color: #f2f1ec;
}

.copy:hover {
  background: #2b2c26;
}

.png {
  background: var(--pd-inset);
  color: var(--pd-ink);
}

.png:hover {
  background: #e4e3db;
}

.png:disabled {
  color: var(--pd-text-2);
  cursor: progress;
}

@media (max-width: 720px) {
  .details {
    right: 16px;
    bottom: 100px;
    left: 16px;
    gap: 8px;
    border-radius: 24px;
    padding: 14px;
    width: auto;
  }
}
</style>
