import { computed } from 'vue'

import { providerLogo } from '@/app/ai/models/provider-logo'

import { useAIChat } from './use'

/**
 * The mark the chat's current AI wears: the coding agent when one runs the chat, otherwise the
 * model maker (or the provider's own mark when it serves its own models). Shared by the top bar,
 * the chat header, and the typing indicator so all three name the same AI.
 */
/** The chat's current AI, as its mark. */
export function useChatIdentity() {
  const { providerID, modelID, customModelID, isConfigured } = useAIChat()
  const logo = computed(() =>
    isConfigured.value ? providerLogo(providerID.value, customModelID.value || modelID.value) : null
  )
  return { logo }
}
