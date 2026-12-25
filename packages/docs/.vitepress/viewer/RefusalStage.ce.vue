<script setup lang="ts">
// oxlint-disable-next-line pairdraw/vue-component-file-pascal-case -- `.ce.vue` keeps its styles in its script (`show.ts`)
import { computed, onMounted, useTemplateRef } from 'vue'
import IconDownload from '~icons/lucide/download'
import IconFileUp from '~icons/lucide/file-up'
import IconHardDrive from '~icons/lucide/hard-drive'
import IconImageOff from '~icons/lucide/image-off'

import { READABLE, type Refusal } from './kind'
import type { ViewerWords } from './words'

/** Why a file was not opened, and the way on. */
const { refusal, words, appURL } = defineProps<{
  refusal: Refusal
  words: ViewerWords
  appURL: string
}>()
const emit = defineEmits<{ another: [] }>()

const large = computed(() => refusal.reason === 'big' || refusal.reason === 'heavy')
const title = computed(() => {
  if (large.value) return words.big
  if (refusal.reason === 'type') return words.type(refusal.type)
  return refusal.reason === 'empty' ? words.empty : words.torn
})
const text = computed(() => {
  if (refusal.reason === 'big') return words.bigText(refusal.size)
  if (refusal.reason === 'heavy') return words.heavyText(refusal.size)
  if (refusal.reason === 'type') return words.typeText
  return refusal.reason === 'empty' ? words.emptyText : words.tornText
})

const heading = useTemplateRef<HTMLHeadingElement>('heading')
onMounted(() => heading.value?.focus())
</script>

<template>
  <div class="refusal">
    <h2 ref="heading" tabindex="-1">{{ words.refused }}</h2>
    <div class="place" aria-hidden="true">
      <div v-if="refusal.reason === 'big' || refusal.reason === 'heavy'" class="file heavy">
        <IconHardDrive /><b>{{ refusal.size }}</b>
      </div>
      <div v-else-if="refusal.reason === 'type'" class="file strange">
        <IconImageOff /><b>{{ refusal.type }}</b>
      </div>
      <svg v-else class="sheet" viewBox="0 0 210 280" fill="#F3C6B3">
        <path d="M30 0H150L210 60V130L176 110L140 144L104 112L68 146L32 114L0 136V30Q0 0 30 0Z" />
        <path
          d="M0 164L32 142L68 174L104 140L140 172L176 138L210 158V250Q210 280 180 280H30Q0 280 0 250Z"
        />
      </svg>
    </div>
    <h3>{{ title }}</h3>
    <p>{{ text }}</p>
    <div class="ways">
      <a v-if="large" class="way accent" :href="appURL"> <IconDownload />{{ words.getApp }} </a>
      <button v-else class="way" type="button" @click="emit('another')">
        <IconFileUp />{{ words.another }}
      </button>
      <ul v-if="refusal.reason === 'type'" class="kinds">
        <li v-for="kind in READABLE" :key="kind">{{ kind }}</li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.refusal {
  position: absolute;
  inset: 0;
  overflow: auto;
  padding: 118px 76px 140px;
  color: #f2f1ec;
}

h2 {
  margin: 0;
  font: 700 clamp(48px, 6.4vw, 92px) / 1 var(--pd-head);
  letter-spacing: -0.045em;
}

.refusal h2:focus {
  outline: none;
}

.place {
  position: relative;
  box-sizing: border-box;
  margin: 76px 0 36px -12px;
  border: 3px dashed #55574e;
  border-radius: 40px;
  max-width: 400px;
  height: 300px;
}

.file {
  position: absolute;
  top: -30px;
  left: 50%;
  box-sizing: border-box;
  border-radius: 30px;
  padding: 64px 24px 0;
  width: 210px;
  height: 276px;
  box-shadow: 0 30px 60px rgb(0 0 0 / 0.33);
}

.heavy {
  background: #c98f55;
  color: #1b2a2f;
  transform: translateX(-50%) rotate(-8deg);
}

.strange {
  background: #23344f;
  color: #f0c987;
  transform: translateX(-50%) rotate(7deg);
}

.file svg {
  display: block;
  margin: 0 auto 66px;
  width: 84px;
  height: 84px;
}

.file b {
  font: 700 28px var(--pd-head);
  letter-spacing: -0.03em;
}

.sheet {
  position: absolute;
  top: 2px;
  left: 50%;
  width: 210px;
  height: 280px;
  transform: translateX(-50%) rotate(4deg);
}

h3 {
  margin: 0;
  font: 700 32px/34px var(--pd-head);
  letter-spacing: -0.035em;
}

p {
  margin: 10px 0 0;
  max-width: 370px;
  color: #a9aba1;
  font-size: 17px;
  font-weight: 500;
  line-height: 25px;
}

.ways {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}

.way,
.kinds li {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: 27px;
  padding: 0 25px 0 22px;
  height: 54px;
  background: #2b2c26;
  color: #f2f1ec;
  font: 600 15px var(--pd-body);
  text-decoration: none;
  cursor: pointer;
}

.way:hover {
  background: #3a3b34;
}

.accent,
.accent:hover {
  background: var(--pd-accent);
  color: #141512;
  font-weight: 700;
}

.accent:focus-visible {
  outline-color: #f2f1ec;
}

.way svg {
  width: 18px;
  height: 18px;
}

.kinds {
  display: flex;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.kinds li {
  padding: 0 18px;
  font-weight: 700;
  cursor: default;
}

@media (max-width: 720px) {
  .refusal {
    padding: 96px 20px 120px;
  }

  .place {
    margin: 56px 0 28px;
  }

  .kinds li {
    padding: 0 13px;
  }
}
</style>
