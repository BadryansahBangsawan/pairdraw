<script setup lang="ts">
import claude from '@lobehub/icons-static-svg/icons/claudecode-color.svg?url&no-inline'
import codex from '@lobehub/icons-static-svg/icons/codex-color.svg?url&no-inline'
import cursor from '@lobehub/icons-static-svg/icons/cursor.svg?url&no-inline'
import gemini from '@lobehub/icons-static-svg/icons/gemini-color.svg?url&no-inline'
import IconOmp from '~icons/ai/omp-color'

import type { AgentId } from './agents'

/** An agent's own logo. Its name stands beside it or on the control around it. */
const { agent } = defineProps<{ agent: AgentId }>()
const LOGOS: Record<Exclude<AgentId, 'omp'>, string> = { claude, codex, cursor, gemini }
</script>

<template>
  <IconOmp v-if="agent === 'omp'" class="agent-logo" aria-hidden="true" />
  <img v-else class="agent-logo" :src="LOGOS[agent]" alt="" draggable="false" />
</template>

<style scoped>
.agent-logo {
  display: block;
  flex: none;
  object-fit: contain;
  user-select: none;
}
</style>
