<script setup lang="ts">
import { useEventListener } from '@vueuse/core'
import { onMounted, shallowRef, useTemplateRef } from 'vue'
import IconArrowLeft from '~icons/lucide/arrow-left'
import IconBookOpen from '~icons/lucide/book-open'

import AgentPointer from '../agents/AgentPointer.vue'
import { LINKS } from '../content/links'
import { useSite } from './useSite'

const { messages, home, link } = useSite()
const page = useTemplateRef<HTMLElement>('page')
/** Where the agent looks: it follows the visitor's pointer about, a little behind. */
const looking = shallowRef({ x: 0, y: 0 })
let still = true

onMounted(() => {
  still = matchMedia('(prefers-reduced-motion: reduce)').matches
})
useEventListener(page, 'pointermove', (event) => {
  if (still || !page.value) return
  const { width, height } = page.value.getBoundingClientRect()
  looking.value = {
    x: (event.clientX / width - 0.5) * 220,
    y: (event.clientY / height - 0.5) * 160
  }
})
</script>

<template>
  <main ref="page" class="site-page site-light not-found canvas-dots">
    <p class="code" aria-hidden="true">404</p>
    <div class="ghost" aria-hidden="true">
      <i /><i /><i /><i /><i />
      <svg>
        <path d="M10 100C74 116 78 330 2 370" />
        <rect x="6" y="96" width="8" height="8" rx="1.5" />
      </svg>
    </div>
    <div
      class="agent"
      aria-hidden="true"
      :style="{ transform: `translate(${looking.x}px, ${looking.y}px)` }"
    >
      <AgentPointer agent="claude" :says="messages.notFound.looking" side="left" />
    </div>
    <div class="words">
      <h1>{{ messages.notFound.title }}</h1>
      <div class="links">
        <a class="back" :href="home"><IconArrowLeft />{{ messages.notFound.back }}</a>
        <a :href="link(LINKS.docs)"><IconBookOpen />{{ messages.docs }}</a>
      </div>
    </div>
  </main>
</template>

<style scoped>
.not-found {
  position: relative;
  min-height: 100vh;
  overflow: clip;
  color: var(--pd-ink);
}

.code {
  position: absolute;
  top: 17vh;
  left: 52px;
  margin: 0;
  font: 700 clamp(170px, min(29.2vw, 47vh), 460px) / 0.86 var(--pd-head);
  letter-spacing: -0.066em;
}

.ghost {
  position: absolute;
  top: calc(50vh - 300px);
  right: 8.33vw;
  box-sizing: border-box;
  border: 1.5px dashed #d97757;
  border-radius: 36px;
  width: 420px;
  height: 560px;
  background: rgb(217 119 87 / 0.08);
}

.ghost i {
  position: absolute;
  box-sizing: border-box;
  border: 1.5px dashed #d97757;
  border-radius: 22px;
  background: rgb(217 119 87 / 0.08);
}

.ghost i:nth-child(1) {
  inset: 46px 160px auto 40px;
  height: 44px;
  border-radius: 14px;
}

.ghost i:nth-child(2) {
  inset: 114px 40px auto;
  height: 180px;
}

.ghost i:nth-child(3) {
  inset: 318px auto auto 40px;
  width: 162px;
  height: 120px;
}

.ghost i:nth-child(4) {
  inset: 318px 40px auto auto;
  width: 162px;
  height: 120px;
}

.ghost i:nth-child(5) {
  inset: 464px 40px auto;
  height: 54px;
}

.ghost svg {
  position: absolute;
  top: 0;
  left: 100%;
  overflow: visible;
  width: 80px;
  height: 400px;
  fill: none;
  stroke: #d97757;
  stroke-width: 2;
}

.ghost rect {
  fill: #fff;
  stroke-width: 2.5;
}

.agent {
  position: absolute;
  top: calc(50vh + 64px);
  right: calc(8.33vw - 30px);
  transition: transform 0.7s var(--pd-glide);
}

.words {
  position: absolute;
  top: 62.5vh;
  left: 80px;
}

h1 {
  margin: 0 0 max(28px, 8vh);
  max-width: 12em;
  font: 700 clamp(40px, 4.5vw, 64px) / 0.96 var(--pd-head);
  letter-spacing: -0.04em;
}

.links {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.links a {
  display: flex;
  align-items: center;
  gap: 10px;
  border-radius: 30px;
  padding: 0 26px;
  height: 60px;
  background: var(--pd-panel);
  font-size: 16px;
  font-weight: 600;
}

.links .back {
  background: #141512;
  color: #f2f1ec;
}

.links svg {
  width: 18px;
  height: 18px;
}

@media (max-width: 959px) {
  .code {
    left: 16px;
  }

  .ghost {
    top: 270px;
    right: 24px;
    transform: scale(0.55);
    transform-origin: top right;
  }

  .agent {
    top: 470px;
    right: 40px;
  }

  .words {
    inset: auto 20px 40px;
  }
}
</style>
