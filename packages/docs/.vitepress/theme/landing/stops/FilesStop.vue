<script setup lang="ts">
import { computed, onBeforeUnmount, shallowRef, useTemplateRef } from 'vue'
import IconFolderOpen from '~icons/lucide/folder-open'

import AgentLogo from '../agents/AgentLogo.vue'
import { LINKS } from '../content/links'
import { useLandingMessages, useLocalePath } from '../content/messages'
import { BRAND, paletteStyle } from '../demo/palette'
import { cup } from '../demo/scene'
import { SceneView } from '../demo/SceneView'
import { openDesignFile } from '../files/open'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'

/** The fifth stop: a place for a file, and the questions people ask, pinned to the canvas. */
const messages = useLandingMessages()
const localePath = useLocalePath()
const { still } = useTour()
const picker = useTemplateRef<HTMLInputElement>('picker')
const over = shallowRef(false)
const card = shallowRef({ name: 'Kopi Senja', detail: '.fig, 204 KB' })
const unloaded = shallowRef(false)
const tilt = shallowRef({ x: 0, y: 0 })
/** The questions that are open; the drawn ones are from the start. */
const open = shallowRef<readonly number[]>([0, 2, 3])

/** The opened file lies over the whole site, so it goes when this page does. */
const left = new AbortController()
onBeforeUnmount(() => left.abort())

async function take(file: File | undefined): Promise<void> {
  if (!file) return
  const dot = file.name.lastIndexOf('.')
  const name = dot > 0 ? file.name.slice(0, dot) : file.name
  const size = Math.max(1, Math.round(file.size / 1000)).toLocaleString(
    document.documentElement.lang
  )
  card.value = {
    name,
    detail: `${dot > 0 ? file.name.slice(dot) : ''}, ${size} KB`.replace(/^, /, '')
  }
  unloaded.value = !(await openDesignFile(file, localePath(LINKS.downloadPage), left.signal))
}

function picked(event: Event): void {
  if (!(event.target instanceof HTMLInputElement)) return
  const file = event.target.files?.[0]
  // The same file may be picked again after the viewer is closed.
  event.target.value = ''
  void take(file)
}

function drop(event: DragEvent): void {
  over.value = false
  void take(event.dataTransfer?.files[0])
}

function lean(event: PointerEvent): void {
  if (still.value || !(event.currentTarget instanceof HTMLElement)) return
  const box = event.currentTarget.getBoundingClientRect()
  tilt.value = {
    x: ((event.clientX - box.left) / box.width - 0.5) * 24,
    y: ((event.clientY - box.top) / box.height - 0.5) * 24
  }
}

function toggle(index: number): void {
  open.value = open.value.includes(index)
    ? open.value.filter((other) => other !== index)
    : [...open.value, index]
}

const PLACES = [
  [104, 470, 340],
  [250, 622, 290],
  [1128, 150, 280],
  [1128, 372, 280],
  [1128, 580, 280]
] as const
const picture = [cup(35, 48, 200)]
const cardStyle = computed(() => ({
  ...paletteStyle(BRAND),
  transform: `rotate(${over.value ? 0 : -7}deg) translate(${tilt.value.x}px, ${tilt.value.y}px) scale(${over.value ? 0.94 : 1})`
}))
</script>

<template>
  <div class="words">
    <StageTitle :text="messages.files.title" :size="92" :width="600" :lines="3" />
    <p class="lede">{{ messages.files.lede }}</p>
  </div>
  <div
    class="drop"
    :data-over="over ? '' : undefined"
    @dragenter.prevent="over = true"
    @dragover.prevent="over = true"
    @dragleave.self="over = false"
    @drop.prevent="drop"
    @pointermove="lean"
    @pointerleave="tilt = { x: 0, y: 0 }"
  >
    <div class="card" :style="cardStyle">
      <SceneView :nodes="picture" />
      <b>{{ card.name }}</b>
      <span>{{ card.detail }}</span>
    </div>
  </div>
  <div class="under">
    <button type="button" class="pick on-accent" @click="picker?.click()">
      <IconFolderOpen />{{ messages.files.pick }}
    </button>
    <input ref="picker" type="file" accept=".fig,.pen,.svg,.png" hidden @change="picked" />
    <p class="not-loaded" role="status">
      <template v-if="unloaded">
        {{ messages.files.notLoaded }}
        <a :href="localePath(LINKS.downloadPage)">{{ messages.files.getApp }}</a>
      </template>
    </p>
  </div>
  <ul class="notes">
    <li
      v-for="(note, index) in messages.files.notes"
      :key="note.question"
      :style="{
        '--x': `${PLACES[index][0]}px`,
        '--y': `${PLACES[index][1]}px`,
        '--w': `${PLACES[index][2]}px`
      }"
    >
      <button
        type="button"
        :aria-expanded="open.includes(index)"
        :aria-controls="`answer-${index}`"
        @click="toggle(index)"
      >
        {{ note.question }}
      </button>
      <div :id="`answer-${index}`" class="answer" :data-open="open.includes(index) || undefined">
        <p>
          <span class="by"><AgentLogo agent="claude" /></span>{{ note.answer }}
        </p>
      </div>
    </li>
  </ul>
</template>

<style scoped>
.tour .words {
  position: absolute;
  top: 140px;
  left: 76px;
}

.tour .words :deep(.title) {
  position: static;
}

.lede {
  margin: 14px 0 0;
  color: #a9aba1;
  font-size: 17px;
  font-weight: 500;
  line-height: 1.45;
}

.tour .lede {
  margin: 22px 0 0 6px;
  width: 520px;
  font-size: 19px;
}

.drop {
  position: relative;
  align-self: center;
  box-sizing: border-box;
  margin: 28px 0;
  border: 3px dashed #7c7e75;
  border-radius: 40px;
  width: 300px;
  height: 380px;
  transition:
    border-color 0.2s,
    background 0.2s;
}

.drop[data-over] {
  border-color: var(--pd-accent);
  background: rgb(255 91 46 / 0.12);
}

.tour .drop {
  position: absolute;
  top: 140px;
  left: 690px;
  margin: 0;
  width: 380px;
  height: 540px;
}

.card {
  position: absolute;
  top: -13px;
  left: 12px;
  box-sizing: border-box;
  border-radius: 34px;
  padding: 286px 28px 0;
  width: 270px;
  height: 400px;
  background: #1f3d2e;
  color: #f6efe2;
  scale: 0.78;
  transition: transform 0.35s var(--pd-glide);
}

.tour .card {
  top: 63px;
  left: 52px;
  scale: 1;
}

.card b {
  display: block;
  overflow: hidden;
  font: 700 28px/1.15 var(--pd-head);
  letter-spacing: -0.03em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card > span:last-child {
  display: block;
  margin-top: 8px;
  color: #c9d6c9;
  font-size: 16px;
  font-weight: 500;
}

.tour .under {
  position: absolute;
  top: 694px;
  left: 640px;
  width: 480px;
  text-align: center;
}

.pick {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  border: 0;
  border-radius: 31px;
  width: 100%;
  height: 62px;
  background: var(--pd-accent);
  color: #141512;
  font: 700 16px var(--pd-body);
  cursor: pointer;
}

.tour .pick {
  display: inline-flex;
  padding: 0 26px;
  width: auto;
  height: 52px;
}

.pick svg {
  width: 19px;
  height: 19px;
}

.not-loaded {
  margin: 10px 0 0;
  min-height: 1.4em;
  color: #f2f1ec;
  font-size: 15px;
  font-weight: 500;
  line-height: 1.4;
}

.not-loaded a {
  color: #ff9468;
  text-decoration: underline;
  text-underline-offset: 3px;
}

.notes {
  display: grid;
  gap: 12px;
  margin: 20px 0 0;
  padding: 0;
  list-style: none;
}

.notes li {
  position: relative;
  margin-left: 12px;
  border-radius: 6px 24px 24px;
  background: #2b2c26;
}

.notes li::before {
  position: absolute;
  top: -10px;
  left: -10px;
  box-sizing: border-box;
  border: 3px solid #fff;
  border-radius: 50%;
  width: 22px;
  height: 22px;
  background: var(--pd-accent);
  content: '';
}

.tour .notes li {
  position: absolute;
  top: var(--y);
  left: var(--x);
  margin: 0;
  width: var(--w);
}

.notes button {
  display: block;
  border: 0;
  border-radius: inherit;
  padding: 18px 20px;
  width: 100%;
  background: none;
  color: #f2f1ec;
  font: 700 17px/1.3 var(--pd-body);
  text-align: left;
  cursor: pointer;
}

.answer {
  display: grid;
  grid-template-rows: 0fr;
  visibility: hidden;
  transition:
    grid-template-rows 0.3s var(--pd-glide),
    visibility 0.3s;
}

.answer[data-open] {
  grid-template-rows: 1fr;
  visibility: visible;
}

.answer p {
  display: flex;
  gap: 10px;
  margin: -8px 0 0;
  padding: 0 20px;
  min-height: 0;
  overflow: hidden;
  color: #a9aba1;
  font-size: 16px;
  font-weight: 500;
  line-height: 1.4;
}

.by {
  display: grid;
  flex: none;
  place-items: center;
  border-radius: 7px;
  width: 24px;
  height: 24px;
  background: #fff;
}

.by .agent-logo {
  width: 17px;
  height: 17px;
}

.answer[data-open] p {
  padding-bottom: 18px;
}

/* Without scripts nothing can be opened, so every answer is. */
:global(html:not(.js) .answer) {
  grid-template-rows: 1fr;
  visibility: visible;
}

:global(html:not(.js) .answer p) {
  padding-bottom: 18px;
}
</style>
