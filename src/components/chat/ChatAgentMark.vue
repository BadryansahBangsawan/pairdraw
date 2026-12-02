<script setup lang="ts">
import { tv, type VariantProps } from 'tailwind-variants'

import type { ProviderLogoID } from '@/app/ai/models/provider-logo'
import ProviderLogoMark from '@/components/settings/provider/ProviderLogoMark.vue'
import theme from '@/theme/chat/agent/mark'

const ui = tv(theme)

/**
 * The real mark of the AI a chat runs on, with the violet live dot beside it while it works.
 * The dot's ring follows the surface so the count and the logo never float on nothing.
 */
const {
  logo,
  working = false,
  surface,
  class: className
} = defineProps<{
  logo: ProviderLogoID | null
  working?: boolean
  surface?: NonNullable<VariantProps<typeof ui>['surface']>
  class?: string
}>()

const styles = ui({ surface })
</script>

<template>
  <span data-slot="chat-agent-mark" :class="styles.root({ class: className })">
    <ProviderLogoMark v-if="logo" :logo="logo" :class="styles.logo()" />
    <icon-lucide-message-circle v-else :class="styles.fallback()" aria-hidden="true" />
    <span v-if="working" :class="styles.live()" aria-hidden="true" />
  </span>
</template>
