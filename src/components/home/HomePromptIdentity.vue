<script setup lang="ts">
import { tv } from 'tailwind-variants'
import { computed } from 'vue'

import { ACP_AGENTS, AI_PROVIDERS, HARNESS_PROVIDER_ID } from '@pairdraw/core/constants'
import { useI18n } from '@pairdraw/vue/i18n'

import { isConfigured } from '@/app/ai/chat/storage'
import { designModelProfile, modelConnection } from '@/app/ai/models'
import { providerLogo } from '@/app/ai/models/provider-logo'
import ChatProfileSelect from '@/components/chat/ChatProfileSelect.vue'
import ProviderLogo from '@/components/settings/provider/ProviderLogo.vue'
import theme from '@/theme/home/prompt-identity'

/**
 * The design model or coding agent a Home prompt will go to, as its real mark and name. Home
 * starts a new chat, so this is the Design role's identity, not a document's running agent.
 */
const { disabled = false } = defineProps<{
  /** A Home prompt is on its way, so the identity cannot open its picker. */
  disabled?: boolean
}>()
const { ai } = useI18n()
const ui = tv(theme)()
const profile = computed(() => designModelProfile.value)
const providerID = computed(() =>
  profile.value ? (modelConnection(profile.value.connectionId)?.providerID ?? '') : ''
)
const agentName = computed(() => {
  if (providerID.value === HARNESS_PROVIDER_ID) return 'Pi'
  if (!providerID.value.startsWith('acp:')) return null
  return (
    ACP_AGENTS.find((candidate) => `acp:${candidate.id}` === providerID.value)?.name ??
    providerID.value.slice('acp:'.length)
  )
})
const modelID = computed(() => profile.value?.customModelID || profile.value?.modelID || '')
const modelName = computed(() => {
  const provider = AI_PROVIDERS.find((candidate) => candidate.id === providerID.value)
  const known = provider?.models.find((candidate) => candidate.id === modelID.value)?.name
  // A coding agent can choose its own model, so an unknown ACP model adds no second chip.
  return known || (agentName.value ? null : profile.value?.name || ai.value.designModelName)
})
const logo = computed(() =>
  isConfigured.value ? providerLogo(providerID.value, modelID.value) : null
)
/** What the trigger shows, worn as its accessible name. */
const identityName = computed(() => {
  if (agentName.value && modelName.value) return `${agentName.value} · ${modelName.value}`
  return agentName.value ?? modelName.value ?? ai.value.designModelName
})
const label = computed(() => ai.value.modelSelectionLabel({ model: identityName.value }))
</script>

<template>
  <ChatProfileSelect
    v-if="isConfigured && providerID"
    :disabled="disabled"
    :leading="false"
    :label="label"
    surface="home"
    :warn-context-loss="false"
  >
    <template #value>
      <span data-slot="home-prompt-identity" :class="ui.root()">
        <span v-if="agentName" :class="[ui.chip(), ui.agent()]" data-slot="home-prompt-agent">
          <ProviderLogo :provider="providerID" :class="ui.logo()" />
          <span :class="ui.label()">{{ agentName }}</span>
          <span :class="ui.live()" aria-hidden="true" />
        </span>
        <span v-if="modelName" :class="ui.chip()">
          <ProviderLogo v-if="logo" :provider="providerID" :model="modelID" :class="ui.logo()" />
          <span :class="ui.label()">{{ modelName }}</span>
        </span>
      </span>
    </template>
  </ChatProfileSelect>
  <span
    v-else-if="providerID"
    data-slot="home-prompt-identity"
    data-configured="false"
    :class="ui.root()"
  >
    <span :class="ui.chip()">
      <icon-lucide-message-circle :class="ui.logo()" aria-hidden="true" />
      <span :class="ui.label()">{{ ai.designModelName }}</span>
    </span>
  </span>
</template>
