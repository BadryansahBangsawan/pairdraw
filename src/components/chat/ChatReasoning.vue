<script setup lang="ts">
import { useTimeoutFn } from '@vueuse/core'
import { CollapsibleContent, CollapsibleRoot } from 'reka-ui'
import { computed, nextTick, ref, useId, watch } from 'vue'

import type { ReasoningDisplay } from '@/app/settings/preferences/store'
import ChatMarkdown from '@/components/chat/ChatMarkdown.vue'
import { chatReasoningTheme } from '@/components/chat/ui'
import { collapsibleContentMotion } from '@/theme/collapsible/collapsible'

const {
  display = 'collapsed',
  text,
  streaming = false,
  thinkingLabel,
  reasoningLabel,
  durationLabel
} = defineProps<{
  display?: ReasoningDisplay
  text: string
  streaming?: boolean
  thinkingLabel: string
  reasoningLabel: string
  /** Formats the duration measured while this block streamed; restored history has none. */
  durationLabel?: (seconds: number) => string
}>()

const ui = chatReasoningTheme()
const open = ref(display === 'expanded' || (display === 'while-thinking' && streaming))
/**
 * Content mounts only once the block opens: a long run's blocks start folded, and mounting each
 * one measured and laid out the whole reply again while it streamed.
 */
const hasOpened = ref(open.value)
/** The disclosure's state, as reka names it; the trigger draws this, not the open source. */
const state = computed(() => (open.value ? 'open' : 'closed'))
const bodyId = `chat-reasoning-body-${useId()}`
// Set between a first click and the deferred open it scheduled, so a second click can cancel it.
let pendingOpen = false
watch(open, (value) => {
  if (value) hasOpened.value = true
})
const userChangedOpen = ref(false)
const markdownMode = computed(() => (streaming ? 'streaming' : 'static'))
const startedAt = ref(streaming ? performance.now() : null)
const durationSeconds = ref<number | null>(null)
const finishedLabel = computed(() =>
  durationSeconds.value !== null && durationLabel
    ? durationLabel(durationSeconds.value)
    : reasoningLabel
)
const { start: scheduleClose, stop: cancelClose } = useTimeoutFn(
  () => {
    if (display === 'while-thinking' && !streaming && !userChangedOpen.value) open.value = false
  },
  1000,
  { immediate: false }
)

watch(
  () => streaming,
  (isStreaming, wasStreaming) => {
    if (isStreaming) startedAt.value ??= performance.now()
    else if (wasStreaming && startedAt.value !== null)
      durationSeconds.value = Math.max(1, Math.round((performance.now() - startedAt.value) / 1000))
    cancelClose()
    if (userChangedOpen.value) return
    if (isStreaming) {
      open.value = display !== 'collapsed'
    } else if (wasStreaming && display === 'while-thinking') {
      scheduleClose()
    }
  }
)

watch(
  () => display,
  () => {
    cancelClose()
    if (!userChangedOpen.value)
      open.value = display === 'expanded' || (display === 'while-thinking' && streaming)
  }
)

function updateOpen(value: boolean): void {
  open.value = value
  userChangedOpen.value = true
  cancelClose()
}

/**
 * Mounts the content folded for one tick before its first open, so reka sees a closed content and
 * plays its enter animation; mounting it already open would skip that first animation.
 */
function toggleOpen(): void {
  if (open.value) {
    updateOpen(false)
    return
  }
  // A second click before the deferred first open lands leaves the block closed.
  if (pendingOpen) {
    pendingOpen = false
    return
  }
  if (hasOpened.value) {
    updateOpen(true)
    return
  }
  userChangedOpen.value = true
  cancelClose()
  hasOpened.value = true
  pendingOpen = true
  void nextTick(() => {
    if (!pendingOpen) return
    pendingOpen = false
    open.value = true
  })
}
</script>

<template>
  <CollapsibleRoot :open="open" :class="ui.root()" @update:open="updateOpen">
    <!-- Own button: reka's trigger names a content id that does not exist until the content
         mounts, so a folded block exposed an empty aria-controls. -->
    <button
      type="button"
      data-slot="chat-reasoning-trigger"
      :data-streaming="streaming || undefined"
      :data-state="state"
      :aria-expanded="state === 'open'"
      :aria-controls="state === 'open' ? bodyId : undefined"
      :class="ui.trigger()"
      @click="toggleOpen"
    >
      <icon-lucide-brain :class="ui.icon()" aria-hidden="true" />
      <span :class="ui.label()">{{ streaming ? thinkingLabel : finishedLabel }}</span>
      <icon-lucide-loader-circle v-if="streaming" :class="ui.spinner()" aria-hidden="true" />
      <icon-lucide-chevron-down v-else :class="ui.chevron()" aria-hidden="true" />
    </button>
    <CollapsibleContent
      v-if="hasOpened"
      data-slot="chat-reasoning-content"
      :class="collapsibleContentMotion"
    >
      <div :id="bodyId" :class="ui.body()">
        <ChatMarkdown :content="text" :mode="markdownMode" />
      </div>
    </CollapsibleContent>
  </CollapsibleRoot>
</template>
