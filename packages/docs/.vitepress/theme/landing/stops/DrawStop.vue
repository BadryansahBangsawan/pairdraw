<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import IconAnchor from '~icons/lucide/anchor'
import IconBell from '~icons/lucide/bell'
import IconBike from '~icons/lucide/bike'
import IconCamera from '~icons/lucide/camera'
import IconCloud from '~icons/lucide/cloud'
import IconFish from '~icons/lucide/fish'
import IconGift from '~icons/lucide/gift'
import IconLeaf from '~icons/lucide/leaf'
import IconMap from '~icons/lucide/map'
import IconSailboat from '~icons/lucide/sailboat'
import IconShuffle from '~icons/lucide/shuffle'
import IconSun from '~icons/lucide/sun'
import IconTree from '~icons/lucide/tree-palm'

import AgentPicker from '../agents/AgentPicker.vue'
import { useLandingMessages } from '../content/messages'
import AgentBox, { type Box } from '../demo/AgentBox.vue'
import { BRAND } from '../demo/palette'
import { MIN_BOX } from '../demo/plan'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'

/** The first stop: a box, and the agent that fills it. */
const emit = defineEmits<{ draw: [] }>()
const messages = useLandingMessages()
const { onCanvas } = useTour()

const ART = [
  IconLeaf,
  IconSun,
  IconCloud,
  IconAnchor,
  IconBike,
  IconBell,
  IconCamera,
  IconGift,
  IconMap,
  IconFish,
  IconSailboat,
  IconTree
]

/** On a phone there is one box, pulled by its corner; its shuffle button draws other shapes. */
const AREA = { width: 350, height: 400 }
const SHAPES: readonly Box[] = [
  { x: 14, y: 20, width: 222, height: 332 },
  { x: 14, y: 70, width: 312, height: 190 },
  { x: 40, y: 30, width: 250, height: 270 }
]
const shape = shallowRef(0)
const box = shallowRef<Box>(SHAPES[0])
const drawing = shallowRef(false)
const wait = shallowRef(1400)
const ready = shallowRef(false)
watch(onCanvas, () => (ready.value = true))
const flows = computed(() => ready.value && !onCanvas.value)

function shuffle(): void {
  if (onCanvas.value) {
    emit('draw')
    return
  }
  shape.value = (shape.value + 1) % SHAPES.length
  wait.value = 300
  box.value = { ...SHAPES[shape.value] }
}

function change(next: Box, released: boolean): void {
  drawing.value = !released
  wait.value = 300
  box.value = {
    ...next,
    width: Math.min(Math.max(next.width, MIN_BOX.width), AREA.width - next.x),
    height: Math.min(Math.max(next.height, MIN_BOX.height), AREA.height - next.y)
  }
}
defineExpose({ start: () => (ready.value = true) })
</script>

<template>
  <StageTitle top class="heading" :text="messages.draw.title" :size="128" :width="720" :lines="3" />
  <p class="lede">{{ messages.draw.lede }}</p>
  <div class="arena">
    <AgentBox
      v-if="flows"
      :box
      :area="AREA"
      :palette="BRAND"
      :drawing
      :wait
      @change="change"
      @again="shuffle"
    />
    <span v-else-if="!ready" class="empty" aria-hidden="true"><i /><i /><i /><i /></span>
  </div>
  <AgentPicker>
    <button type="button" class="shuffle" :aria-label="messages.draw.draw" @click="shuffle">
      <IconShuffle />
    </button>
  </AgentPicker>
  <p class="scripted">{{ messages.draw.scripted }}</p>
  <div class="site" aria-hidden="true">
    <b>Rumah<br />kayu</b><span>Pesan</span>
    <svg viewBox="0 0 330 148">
      <path fill="#5A3717" d="M235 16 308 71H162Z" />
      <path fill="#8A5628" d="M170 88h130v60H170Z" />
      <path fill="#F0C987" d="M218 104h32v44h-32Z" />
    </svg>
  </div>
  <div class="icons" aria-hidden="true">
    <span v-for="(art, index) in ART" :key="index"><component :is="art" /></span>
  </div>
</template>

<style scoped>
.tour .heading {
  top: 138px;
  left: 76px;
}

.lede {
  margin: 14px 0 0;
  color: #5e6058;
  font-size: 17px;
  font-weight: 500;
  line-height: 1.45;
}

.tour .lede {
  position: absolute;
  top: 524px;
  left: 82px;
  margin: 0;
  width: 560px;
  font-size: 22px;
}

.arena {
  position: relative;
  flex: 1 0 400px;
  align-self: center;
  margin: 8px 0;
  width: 350px;
  touch-action: pan-y;
}

.tour .arena {
  position: absolute;
  align-self: stretch;
  inset: 0;
  margin: 0;
  width: auto;
  pointer-events: none;
}

.empty {
  position: absolute;
  top: 20px;
  left: 14px;
  box-sizing: border-box;
  border: 2px solid #141512;
  width: 222px;
  height: 332px;
  background: rgb(255 255 255 / 0.5);
}

.empty i {
  position: absolute;
  box-sizing: border-box;
  border: 3px solid #141512;
  border-radius: 2px;
  width: 12px;
  height: 12px;
  background: #fff;
}

.empty i:nth-child(1) {
  top: -7px;
  left: -7px;
}

.empty i:nth-child(2) {
  top: -7px;
  right: -7px;
}

.empty i:nth-child(3) {
  bottom: -7px;
  left: -7px;
}

.empty i:nth-child(4) {
  right: -10px;
  bottom: -10px;
  border: 0;
  border-radius: 50%;
  width: 18px;
  height: 18px;
  background: var(--pd-accent);
}

.tour .empty {
  top: 110px;
  left: 950px;
  width: 300px;
  height: 474px;
}

.shuffle {
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  width: 44px;
  height: 44px;
  background: #2b2c26;
  color: #f2f1ec;
  cursor: pointer;
}

.shuffle svg {
  width: 20px;
  height: 20px;
}

.tour .shuffle {
  border-radius: 22px;
  width: 64px;
  height: 64px;
  background: #141512;
  transition: transform 0.25s var(--pd-pop);
}

.tour .shuffle:hover {
  transform: translateY(-3px);
}

.scripted {
  margin: 12px 0 0;
  color: #5e6058;
  font-size: 13px;
  font-weight: 500;
  text-align: center;
}

.tour .scripted {
  position: absolute;
  top: 708px;
  left: 82px;
  margin: 0;
  font-size: max(14px, calc(12px / var(--s)));
}

.site,
.icons {
  display: none;
}

.tour .site {
  position: absolute;
  top: 648px;
  left: 840px;
  display: block;
  width: 330px;
  height: 148px;
  overflow: hidden;
  background: #c98f55;
  color: #1b2a2f;
}

.site b {
  position: absolute;
  top: 20px;
  left: 20px;
  font: 700 30px/1 var(--pd-head);
  letter-spacing: -0.03em;
}

.site span {
  position: absolute;
  top: 100px;
  left: 20px;
  border-radius: 15px;
  padding: 0 14px;
  background: #1b2a2f;
  color: #f7f4ec;
  font: 600 12px/30px var(--pd-body);
}

.tour .icons {
  position: absolute;
  top: 648px;
  left: 1222px;
  display: grid;
  grid-template-columns: repeat(4, 48px);
  gap: 10px 9px;
  box-sizing: border-box;
  padding: 16px 15px;
  width: 250px;
  height: 148px;
  overflow: hidden;
  background: #dde7f7;
}

.icons span {
  display: grid;
  place-items: center;
  border-radius: 14px;
  height: 50px;
  background: #fff;
  color: #1b3a6b;
}

.icons svg {
  width: 22px;
  height: 22px;
}
</style>
