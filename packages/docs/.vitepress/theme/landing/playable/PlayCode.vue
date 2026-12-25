<script setup lang="ts">
import { computed, shallowRef } from 'vue'
import IconCheck from '~icons/lucide/check'
import IconCopy from '~icons/lucide/copy'

import AgentLogo from '../agents/AgentLogo.vue'
import { useSite } from '../site/useSite'
import { useCopy } from '../ui/useCopy'
import { usePlay } from './usePlay'

/** What the example on the page is in code, and in a sentence for an agent. */
const { messages } = useSite()
const { kind, code } = usePlay()
const { copied, copy } = useCopy()

const tab = shallowRef<'css' | 'jsx' | 'agent'>('css')
const tabs = computed(() => [
  { id: 'css' as const, label: 'CSS' },
  { id: 'jsx' as const, label: 'JSX' },
  { id: 'agent' as const, label: messages.value.play.agent }
])
const sentence = computed(() =>
  code.value.ask(messages.value.play.ask[kind.value ?? 'auto-layout'])
)
</script>

<template>
  <div class="play">
    <div class="code">
      <div class="tabs" role="group" :aria-label="messages.play.code">
        <button
          v-for="{ id, label } in tabs"
          :key="id"
          type="button"
          :aria-pressed="tab === id"
          @click="tab = id"
        >
          {{ label }}
        </button>
      </div>
      <p v-if="tab === 'agent'" class="said">{{ sentence }}</p>
      <pre v-else><code><span
        v-for="(line, index) in code[tab]"
        :key="index"
        :class="{ live: line.live }"
      >{{ line.text }}
</span></code></pre>
    </div>
    <div class="ask">
      <p class="who">
        <span><AgentLogo agent="claude" /></span>{{ messages.play.say }}
      </p>
      <p class="sentence" aria-live="polite">{{ sentence }}</p>
      <button type="button" @click="copy(sentence)">
        <IconCheck v-if="copied" /><IconCopy v-else />
        {{ copied ? messages.play.copied : messages.play.copy }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.play {
  display: grid;
  gap: 14px;
  font-family: var(--pd-body);
}

.code {
  border-radius: 30px;
  padding: 20px;
  min-height: 198px;
  box-sizing: border-box;
  background: var(--vp-code-block-bg);
  color: #f2f1ec;
}

.tabs {
  display: flex;
  gap: 4px;
  margin-bottom: 10px;
}

.tabs button {
  border: 0;
  border-radius: 17px;
  padding: 0 14px;
  height: 34px;
  background: none;
  color: #a9aba1;
  font: 600 14px var(--pd-body);
  cursor: pointer;
}

.tabs [aria-pressed='true'] {
  background: #3a3b34;
  color: #f2f1ec;
}

pre {
  margin: 0;
  overflow-x: auto;
  background: none;
}

.code code {
  padding: 0;
  background: none;
  color: inherit;
  font: 400 14.5px/2.1 var(--pd-mono);
}

.code span {
  display: block;
  white-space: pre;
}

.live {
  color: #ff9468;
}

.said {
  margin: 0;
  font-size: 15px;
  line-height: 1.5;
}

.ask {
  border-radius: 30px;
  padding: 20px;
  background: var(--pd-agent-soft);
  color: var(--pd-ink);
}

.who {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0 0 10px;
  font-size: 15px;
  font-weight: 600;
  line-height: 1.3;
}

.who span {
  display: grid;
  place-items: center;
  border-radius: 10px;
  width: 34px;
  height: 34px;
  background: #fff;
}

.who .agent-logo {
  width: 24px;
  height: 24px;
}

.sentence {
  margin: 0 0 14px;
  font-size: 16px;
  font-weight: 500;
  line-height: 1.45;
}

.ask button {
  display: flex;
  align-items: center;
  gap: 8px;
  border: 0;
  border-radius: 21px;
  padding: 0 20px 0 16px;
  height: 42px;
  background: var(--pd-dock);
  color: var(--pd-on-dock);
  font: 600 14px var(--pd-body);
  cursor: pointer;
}

svg {
  width: 17px;
  height: 17px;
}
</style>
