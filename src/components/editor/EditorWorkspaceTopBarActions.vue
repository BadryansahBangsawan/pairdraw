<script setup lang="ts">
import { computed } from 'vue'

import { formatShortcut } from '@pairdraw/vue/editor/commands'
import { useI18n, useSlidesMessages } from '@pairdraw/vue/i18n'

import { useChatIdentity } from '@/app/ai/chat/identity'
import { CHAT_COLUMN_SHORTCUT, chatColumnOpen, toggleChatColumn } from '@/app/ai/chat/panel'
import { useEditorStore } from '@/app/editor/active-store'
import { openGoodies } from '@/app/goodies/actions'
import { presenceOf } from '@/app/presence/registry'
import { openSettingsDialog } from '@/app/settings/dialog'
import { appMenuShortcut } from '@/app/shell/menu/shortcut'
import { startPresentation } from '@/app/slides/present'
import BrowserToolbar from '@/components/browser/BrowserToolbar.vue'
import ChatAgentMark from '@/components/chat/ChatAgentMark.vue'
import { CloudDocumentStatusHost } from '@/components/cloud/integration'
import CollabPanel from '@/components/collab-panel/CollabPanel.vue'
import IconButton from '@/components/ui/button/IconButton.vue'

/**
 * The open document's end of the top bar: its cloud status, who is here, the AI chat, preview,
 * Settings, and Share last. The workspace teleports it into the bar, so it stays bound to that
 * workspace's tab.
 */
const store = useEditorStore()
const { logo: chatLogo } = useChatIdentity()
// The same live dot as the chat header: an agent is at work in this document.
const chatWorking = computed(() =>
  presenceOf(store).agents.value.some((agent) => agent.status !== 'idle')
)
const { editor, settings } = useI18n()
const slides = useSlidesMessages()
</script>

<template>
  <div class="flex items-center gap-1">
    <CloudDocumentStatusHost />
    <CollabPanel>
      <BrowserToolbar />
      <!-- Open, a panel's raised pill takes a ring on the bar's backdrop, like the front tab. -->
      <IconButton
        :label="editor.toggleAIChat({ shortcut: formatShortcut(CHAT_COLUMN_SHORTCUT) ?? '' })"
        size="sm"
        side="bottom"
        toggle
        :active="chatColumnOpen"
        aria-controls="editor-chat-column"
        data-test-id="editor-toggle-chat"
        class="data-[state=on]:ring-1 data-[state=on]:ring-border"
        @click="toggleChatColumn"
      >
        <ChatAgentMark
          :logo="chatLogo"
          :working="chatWorking"
          :surface="chatColumnOpen ? 'raised' : 'canvas'"
        />
      </IconButton>
      <IconButton
        :label="editor.goodies"
        size="sm"
        side="bottom"
        data-test-id="editor-open-goodies"
        @click="openGoodies(store)"
      >
        <icon-lucide-gift class="size-4" />
      </IconButton>
      <IconButton
        :label="
          editor.startPreview({
            shortcut: formatShortcut(appMenuShortcut('toggle-preview')) ?? ''
          })
        "
        size="sm"
        side="bottom"
        data-test-id="editor-start-preview"
        @click="store.startPlay()"
      >
        <icon-lucide-play class="size-4" />
      </IconButton>
      <IconButton
        :label="slides.present({ shortcut: formatShortcut(appMenuShortcut('present')) ?? '' })"
        size="sm"
        side="bottom"
        data-test-id="editor-start-presentation"
        @click="startPresentation(store)"
      >
        <icon-lucide-presentation class="size-4" />
      </IconButton>
      <IconButton
        :label="settings.title"
        size="sm"
        side="bottom"
        data-test-id="app-settings-trigger"
        @click="openSettingsDialog()"
      >
        <icon-lucide-settings class="size-4" />
      </IconButton>
    </CollabPanel>
  </div>
</template>
