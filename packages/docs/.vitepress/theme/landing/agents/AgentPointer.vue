<script setup lang="ts">
import { computed } from 'vue'

import AgentLogo from './AgentLogo.vue'
import { agentOf, type AgentId } from './agents'

/** An agent's pointer on the canvas, in its colour, with its logo and what it is doing. */
const {
  agent,
  says = '',
  side = 'right'
} = defineProps<{ agent: AgentId; says?: string; side?: 'left' | 'right' }>()
const brand = computed(() => agentOf(agent))
</script>

<template>
  <span class="pointer" :data-side="side">
    <svg viewBox="0 0 30 30" width="32" height="32" aria-hidden="true">
      <path
        d="M4.4 3.6 26 12.2c1 .4 1 1.8-.1 2.1l-8.6 2.8-3.4 8.6c-.4 1-1.8 1-2.1-.1L2.6 5.4c-.4-1.1.7-2.2 1.8-1.8Z"
        :fill="brand.color"
        stroke="#fff"
        stroke-width="2.2"
      />
    </svg>
    <span class="tag"
      ><AgentLogo :agent /><b>{{ brand.name }}</b
      >{{ says }}</span
    >
  </span>
</template>

<style scoped>
.pointer {
  position: relative;
  display: block;
  width: 32px;
  height: 32px;
}

svg {
  filter: drop-shadow(0 2px 4px rgb(20 21 18 / 0.25));
}

.tag {
  position: absolute;
  top: 36px;
  left: 20px;
  display: flex;
  align-items: center;
  gap: 7px;
  border-radius: 6px 17px 17px;
  padding: 0 13px 0 8px;
  height: 34px;
  background: #fff;
  box-shadow: 0 4px 16px rgb(20 21 18 / 0.18);
  color: #5e6058;
  font: 500 13px var(--pd-body);
  white-space: nowrap;
}

[data-side='left'] .tag {
  right: 0;
  left: auto;
  border-radius: 17px 6px 17px 17px;
}

.tag b {
  color: #141512;
  font-weight: 600;
}

.tag .agent-logo {
  width: 19px;
  height: 19px;
}
</style>
