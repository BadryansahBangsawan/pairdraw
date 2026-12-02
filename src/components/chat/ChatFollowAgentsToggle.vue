<script setup lang="ts">
import { computed } from 'vue'

import { useAIMessages } from '@pairdraw/vue/i18n'

import { useActiveEditorStoreRef, type EditorStore } from '@/app/editor/active-store'
import { agentLogo } from '@/app/presence/logo'
import { followWorkingAgents, presenceOf } from '@/app/presence/registry'
import { appPreferences } from '@/app/settings/preferences/store'
import ChatAgentMark from '@/components/chat/ChatAgentMark.vue'
import IconButton from '@/components/ui/button/IconButton.vue'

/**
 * Whether the view follows our AI agents while they work, from the chat's header. It acts on
 * the active tab unless a surface showing several documents names the one it belongs to. When an
 * agent is being followed, or one is at work, its mark stands in for the crosshair.
 */
const props = defineProps<{ store?: EditorStore }>()
const ai = useAIMessages()
const tabStore = useActiveEditorStoreRef()

const agent = computed(() => {
  const target = props.store ?? tabStore.value
  if (!target) return null
  const presence = presenceOf(target)
  const agents = [...presence.agents.value, ...presence.peers.value.flatMap((peer) => peer.agents)]
  const following = presence.following.value
  if (following?.kind === 'agent') {
    return agents.find((candidate) => candidate.id === following.agentId) ?? null
  }
  return agents.find((candidate) => candidate.status !== 'idle') ?? null
})
const logo = computed(() => (agent.value ? agentLogo(agent.value) : null))
const working = computed(() => Boolean(agent.value && agent.value.status !== 'idle'))

function toggle() {
  const on = !appPreferences.value.chat.followAgents
  appPreferences.value.chat.followAgents = on
  const target = props.store ?? tabStore.value
  if (on && target) followWorkingAgents(target)
}
</script>

<template>
  <IconButton
    :label="appPreferences.chat.followAgents ? ai.stopFollowingAgents : ai.followAgents"
    :active="appPreferences.chat.followAgents"
    size="sm"
    data-test-id="chat-follow-agents"
    @click="toggle"
  >
    <ChatAgentMark
      v-if="logo"
      :logo="logo"
      :working="working"
      :surface="appPreferences.chat.followAgents ? 'raised' : 'panel'"
    />
    <icon-lucide-locate-fixed v-else class="size-3.5" />
  </IconButton>
</template>
