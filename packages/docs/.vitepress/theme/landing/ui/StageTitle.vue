<script setup lang="ts">
import { computed } from 'vue'

import { titleSize } from './title'

/** The words of a stop, as large as drawn or as the language allows. */
const {
  text,
  size,
  width,
  lines,
  top = false
} = defineProps<{
  text: string
  /** The drawn size, and the width and the lines it was drawn on. */
  size: number
  width: number
  lines: number
  /** The first stop's title is the title of the page. */
  top?: boolean
}>()
const style = computed(() => ({
  '--title': `${titleSize(text, size, width, lines)}px`,
  '--title-flow': `${titleSize(text, 58, 350, Math.max(lines, 3))}px`,
  '--title-width': `${width}px`
}))
</script>

<template>
  <component :is="top ? 'h1' : 'h2'" class="title" :style>{{ text }}</component>
</template>

<style scoped>
.title {
  margin: 0;
  font-family: var(--pd-head);
  font-size: var(--title-flow);
  font-weight: 700;
  line-height: 0.96;
  letter-spacing: -0.04em;
  overflow-wrap: break-word;
  text-wrap: pretty;
}

@media (min-width: 640px) {
  .title {
    font-size: calc(var(--title-flow) * 1.4);
  }
}

.tour .title {
  position: absolute;
  width: var(--title-width);
  font-size: var(--title);
  line-height: 0.94;
}
</style>
