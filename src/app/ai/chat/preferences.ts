import { computed, toRaw } from 'vue'

import type { HarnessPermissionMode } from '@/app/ai/models/types'
import { resolveAgentStepLimit } from '@/app/ai/reply/step-limit'
import {
  appPreferences,
  type ChangePreviewSize,
  type ReasoningDisplay
} from '@/app/settings/preferences/store'

export const maxAgentSteps = computed({
  get: () => resolveAgentStepLimit(appPreferences.value.chat.maxAgentSteps),
  set: (value: number) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), maxAgentSteps: resolveAgentStepLimit(value) }
    }
  }
})

export const reasoningDisplay = computed({
  get: () => appPreferences.value.chat.reasoningDisplay,
  set: (reasoningDisplay: ReasoningDisplay) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), reasoningDisplay }
    }
  }
})

export const changePreviewSize = computed({
  get: () => appPreferences.value.chat.changePreviewSize,
  set: (changePreviewSize: ChangePreviewSize) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), changePreviewSize }
    }
  }
})

/** Whether AI edits play on the canvas while the app's motion allows; Settings → AI turns them off. */
export const animateAIEdits = computed({
  get: () => appPreferences.value.chat.animateEdits,
  set: (animateEdits: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), animateEdits }
    }
  }
})

/** Whether an empty page offers a prompt over the canvas; Settings → AI turns it off. */
export const canvasPrompt = computed({
  get: () => appPreferences.value.chat.canvasPrompt,
  set: (canvasPrompt: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), canvasPrompt }
    }
  }
})

/**
 * Whether every agent's permission request is allowed without asking; Settings → AI turns it on.
 * One setting for all agents, so no agent's dialog interrupts the person while it is on.
 */
export const alwaysAllow = computed({
  get: () => appPreferences.value.chat.alwaysAllow,
  set: (alwaysAllow: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), alwaysAllow }
    }
  }
})

/**
 * The tool permission Pi starts with. Pi never asks in the chat, so Always allow lets it use
 * every tool; otherwise its profile decides.
 */
export function piPermissionMode(
  profile: HarnessPermissionMode | undefined
): HarnessPermissionMode {
  return alwaysAllow.value ? 'allow-all' : (profile ?? 'allow-edits')
}

/** Whether a reply shows the frames it changed, in before and after renders; Settings → AI turns it off. */
export const turnRenders = computed({
  get: () => appPreferences.value.chat.turnRenders,
  set: (turnRenders: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), turnRenders }
    }
  }
})

/** Whether a long chat compacts itself before the context fills; Settings → AI turns it off. */
export const compactAutomatically = computed({
  get: () => appPreferences.value.chat.compactAutomatically,
  set: (compactAutomatically: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), compactAutomatically }
    }
  }
})

/** Whether the chat shows each reply's tokens and the conversation's cost; Settings → AI turns it off. */
export const showTokenUsage = computed({
  get: () => appPreferences.value.chat.showTokenUsage,
  set: (showTokenUsage: boolean) => {
    const preferences = toRaw(appPreferences.value)
    appPreferences.value = {
      ...preferences,
      chat: { ...toRaw(preferences.chat), showTokenUsage }
    }
  }
})
