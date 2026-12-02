<script setup lang="ts">
import { tv } from 'tailwind-variants'

import type { ProviderLogoID } from '@/app/ai/models/provider-logo'
import theme from '@/theme/chat/identity'

import ChatAgentMark from './ChatAgentMark.vue'

/** The chat header's AI identity: the current agent's or model's real mark. */
const { logo, working = false } = defineProps<{
  logo: ProviderLogoID | null
  working?: boolean
}>()

const ui = tv(theme)()
</script>

<template>
  <span data-slot="chat-identity-avatar" :class="ui.root()">
    <ChatAgentMark :logo="logo" :working="working" surface="field" />
  </span>
</template>
