<script setup lang="ts">
import { useHead } from '@unhead/vue'
import { computed, onMounted, onUnmounted, provide, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useI18n } from '@pairdraw/vue/i18n'

import { companionUpdate } from '@/app/ai/agents/setup/update'
import { detectAgentsOnFirstRun } from '@/app/ai/models/settings/onboarding/dialog'
import { exposeAutomationTestRequests } from '@/app/automation/bridge/test-hooks'
import { startMCPRuntime, stopMCPRuntime } from '@/app/automation/mcp/runtime'
import { startWebMCP } from '@/app/automation/webmcp/runtime'
import { exposeCollaborationActions } from '@/app/browser/bridge'
import { openingCloudLink, shownEditorStore, versionPreviewKey } from '@/app/cloud/integration'
import { useJoinRoom } from '@/app/collab/join'
import { roomArrival } from '@/app/collab/room/arrival'
import { bindDesktopRoomLinks } from '@/app/collab/room/links'
import { COLLAB_KEY, useCollab } from '@/app/collab/use'
import { openDemoDocument } from '@/app/demo/document'
import type { PendingOpenFile } from '@/app/document/io/pending-open'
import { openPendingFiles } from '@/app/document/io/pending-open'
import { openWebLinkFromLocation, withoutWebLinkParams } from '@/app/document/io/web-link'
import { setActiveEditorStore } from '@/app/editor/active-store'
import { focusNodesByName } from '@/app/editor/selection/focus'
import { embedStatus, startEmbed } from '@/app/embed'
import { notificationMessages } from '@/app/i18n/notifications'
import { appRuntimeConfig } from '@/app/runtime/config'
import { useDocumentDrop } from '@/app/shell/document-drop'
import { useKeyboard } from '@/app/shell/keyboard/use'
import { useEditorMenu } from '@/app/shell/menu/use'
import { toast } from '@/app/shell/ui'
import { useEditorWheelGuard } from '@/app/shell/wheel/use'
import {
  activeTab,
  createHomeTab,
  ensureHomeTab,
  createTab,
  getActiveStore,
  getTabsSnapshot,
  tabCount,
  type Tab
} from '@/app/tabs'
import { syncTabAddress } from '@/app/tabs/address'
import { restoreSessionTabs } from '@/app/tabs/open/session'
import { readSavedSession } from '@/app/tabs/session'
import { isTauri } from '@/app/tauri/env'
import { watchOpenDocuments } from '@/app/window/documents'
import { useWindowTitle } from '@/app/window/title'
import ColorSpaceBanner from '@/components/canvas/ColorSpaceBanner.vue'
import { CloudVersionDialog } from '@/components/cloud/integration'
import CommandPalette from '@/components/commands/CommandPalette.vue'
import EditorWorkspace from '@/components/editor/EditorWorkspace.vue'
import EmbedStatusOverlay from '@/components/embed/EmbedStatusOverlay.vue'
import FileApiBanner from '@/components/FileApiBanner.vue'
import FontStatusBanner from '@/components/font-status/FontStatusBanner.vue'
import GoodiesDialog from '@/components/goodies/GoodiesDialog.vue'
import HomeWorkspace from '@/components/home/HomeWorkspace.vue'
import ImageAIPromptDialog from '@/components/image-ai/ImageAIPromptDialog.vue'
import FindLayersDialog from '@/components/layers/FindLayersDialog.vue'
import RenameSelectionDialog from '@/components/selection/RenameSelectionDialog.vue'
import LoadingScreen from '@/components/shell/LoadingScreen.vue'
import ShellTopBar from '@/components/shell/ShellTopBar.vue'
import ShortcutSheetHost from '@/components/shortcuts/ShortcutSheetHost.vue'
import { COLLABORATION_INCLUDED, IS_BROWSER } from '@/constants'

const route = useRoute()
/**
 * The active tab as it shows: a version of its document being previewed takes the document's
 * place, in a workspace of its own, until the history goes back to the document.
 */
const shown = computed(() => {
  const tab = activeTab.value
  if (!tab) return null
  return {
    tab: { ...tab, store: shownEditorStore(tab.store) },
    key: tab.id + versionPreviewKey(tab.store)
  }
})
// Shortcuts, menus, and the clipboard act on what the tab shows.
watch(
  () => shown.value?.tab.store,
  (store) => {
    if (store) setActiveEditorStore(store)
  }
)
const router = useRouter()
const createdInitialTab = tabCount() === 0
// Home is pinned first everywhere but tests and the demo, and opens in front, as Figma's does:
// it is where a design or a board is started, with or without recent files to list.
// An embed shows the one document its host page hands it, with no Home and none of the app's
// own services: no agents, MCP, rooms, or links read off its address.
const embed = appRuntimeConfig.embed
const pinHome = !appRuntimeConfig.test && !route.meta.demo && !embed
const showHomeFirst = route.path === '/' && pinHome
// The view stays mounted from /demo to /, so Home is pinned once a route that has it is reached.
watch(
  () => !appRuntimeConfig.test && !route.meta.demo && !embed,
  (pins) => {
    if (pins) ensureHomeTab()
  }
)
/**
 * A Cloud link's first tab is Home, beside which the document it opens gets its own tab; Home is
 * also where a link that fails or waits for a sign-in leaves the person, never an empty document.
 */
const opensCloudLink = ['documentId', 'shareId', 'invitationId'].some(
  (param) => typeof route.params[param] === 'string'
)
const { collaboration } = useI18n()
const joinRoomFromInput = useJoinRoom()

/**
 * A share link opens its room in a tab of its own, so nothing editable shows before it. Home, where
 * the app has one, is pinned first behind it.
 */
function openFirstTab(): Tab {
  if (embed) return createTab()
  const arrival = roomArrival(
    typeof route.params.roomId === 'string' ? route.params.roomId : undefined,
    {
      included: COLLABORATION_INCLUDED
    }
  )
  // Without shared rooms a room link opens what any other address does, so the address goes.
  if (arrival.action === 'unavailable') {
    toast.info(collaboration.value.roomsUnavailable)
    void router.replace({ path: '/' })
  }
  if (pinHome) createHomeTab()
  if (arrival.action === 'join') {
    const { roomId } = arrival
    if (joinRoomFromInput(roomId) && activeTab.value) return activeTab.value
    toast.error(collaboration.value.invalidRoomLink)
    // A link that fails leaves the person on Home, not in an empty design.
    if (pinHome) return createHomeTab()
  }
  return showHomeFirst || opensCloudLink ? createHomeTab() : createTab()
}

// Read before the first tab is made: saving the session starts as soon as tabs exist, and the
// stored list is what this launch has to reopen.
const sessionToRestore = readSavedSession()

// Block-scoped so the view does not keep the first tab's store after that tab closes.
{
  const firstTab = activeTab.value ?? openFirstTab()
  if (createdInitialTab && route.meta.demo && !appRuntimeConfig.test) {
    openDemoDocument(firstTab.store).catch((error: unknown) => {
      console.error('[Demo] Could not open the demo document:', error)
      toast.error(
        notificationMessages.get().openFileFailed({
          name: 'Demo',
          error: error instanceof Error ? error.message : String(error)
        })
      )
    })
  }
}

// Relaunch returns the files that were open, with the page each showed. A link's own document, a
// room, a demo, an embed, and a test each open what they name instead.
if (isTauri() && !embed && !appRuntimeConfig.test && route.path === '/' && !route.meta.demo) {
  void restoreSessionTabs(sessionToRestore)
}

if (!embed) {
  // A fresh install looks for a coding agent in the background; it opens nothing.
  void detectAgentsOnFirstRun()
}

useHead({ title: route.meta.demo ? 'Demo' : undefined })
useKeyboard()
useEditorMenu()
// An embed's document comes from its host page, never from a file dropped on it.
if (!embed) useDocumentDrop()

const collab = useCollab()
provide(COLLAB_KEY, collab)
exposeCollaborationActions(collab, joinRoomFromInput)
exposeAutomationTestRequests()
const stopEmbed = embed ? startEmbed(embed) : undefined
syncTabAddress(router, route)

useEditorWheelGuard()

const fileAssociationCleanup = ref<(() => void) | null>(null)
const roomLinksCleanup = ref<(() => void) | null>(null)
const documentClaimsCleanup = ref<(() => void) | null>(null)

/**
 * A drain that fails wholesale — the `take_pending_open` invoke, the event binding —
 * leaves the user staring at an app that ignored their double-click or their link.
 * Per-entry failures are already toasted inside `openPendingFiles`; this is the outer
 * net, and it must be visible, not console-only.
 */
function reportOpenFailure(error: unknown): void {
  console.error('[Open With]', error)
  toast.error(
    notificationMessages.get().openQueuedFilesFailed({
      error: error instanceof Error ? error.message : String(error)
    })
  )
}

function openDocumentPaths(): string[] {
  return getTabsSnapshot()
    .map((tab) => tab.store.getSourceIdentity().path)
    .filter((path): path is string => path !== null)
}

/**
 * Drops the link params through the router, not through `history` directly: the router
 * keeps its own copy of the current URL in `history.state` and re-applies it on the next
 * navigation, which would put `file` and `node` back into the entry. Route and hash are
 * preserved, so the link works on `/`, `/rooms/:id` and `/demo` alike.
 */
function stripWebLinkParams(): void {
  void router.replace({
    path: route.path,
    query: withoutWebLinkParams(route.query),
    hash: route.hash
  })
}

/** The action both link handlers take; see `focusNodesByName`. */
async function selectNodeByName(name: string): Promise<boolean> {
  // A search the user overtook by switching pages is not a missing layer.
  return (await focusNodesByName(getActiveStore(), name)) !== 'missing'
}

async function openPendingAssociatedFiles(): Promise<void> {
  const { invoke } = await import('@tauri-apps/api/core')
  const files = await invoke<PendingOpenFile[]>('take_pending_open')
  await openPendingFiles(files, {
    openPaths: openDocumentPaths,
    selectByName: selectNodeByName,
    notify: toast.info
  })
}

// A deep link can block this drain on a modal file picker, so a second event must
// queue behind the first: overlapping drains would prompt twice for the same file.
let pendingOpenDrain: Promise<void> = Promise.resolve()

function drainPendingOpens(): Promise<void> {
  pendingOpenDrain = pendingOpenDrain.then(openPendingAssociatedFiles).catch(reportOpenFailure)
  return pendingOpenDrain
}

async function bindAssociatedFileOpen(): Promise<void> {
  if (!isTauri()) return
  const { listen } = await import('@tauri-apps/api/event')
  fileAssociationCleanup.value = await listen('open-associated-files', () => {
    void drainPendingOpens()
  })
  await drainPendingOpens()
}

let stopWebMCP: (() => void) | undefined

useWindowTitle()

onMounted(async () => {
  if (!embed) {
    stopWebMCP = startWebMCP(getActiveStore)
    await startMCPRuntime(getActiveStore)
    // After the server started, so updating it can restart it; nothing waits for the update.
    void companionUpdate.run()
  }

  try {
    await bindAssociatedFileOpen()
  } catch (error) {
    reportOpenFailure(error)
  }

  documentClaimsCleanup.value = watchOpenDocuments()

  try {
    if (COLLABORATION_INCLUDED)
      roomLinksCleanup.value = await bindDesktopRoomLinks((roomId) => {
        if (!joinRoomFromInput(roomId)) toast.error(collaboration.value.invalidRoomLink)
      })
  } catch (error) {
    console.error('[Room link]', error)
  }

  // The browser twin of the deep link: the desktop build takes its links through the
  // deep-link plugin above, so only a real browser reads them off the address bar.
  if (IS_BROWSER && !isTauri() && !embed) {
    try {
      await openWebLinkFromLocation(window.location.search, stripWebLinkParams, {
        selectByName: selectNodeByName,
        notify: (message, level) => (level === 'error' ? toast.error : toast.info)(message)
      })
    } catch (error) {
      console.error('[Web link]', error)
    }
  }
})

onUnmounted(() => {
  stopWebMCP?.()
  void stopMCPRuntime()
  stopEmbed?.()
  fileAssociationCleanup.value?.()
  roomLinksCleanup.value?.()
  documentClaimsCleanup.value?.()
})
</script>

<template>
  <div data-test-id="editor-root" class="flex h-screen w-screen flex-col">
    <FileApiBanner />
    <ColorSpaceBanner />
    <RenameSelectionDialog />
    <CommandPalette v-if="!embed" />
    <FindLayersDialog v-if="!embed" />
    <GoodiesDialog v-if="!embed" />
    <ImageAIPromptDialog />
    <ShortcutSheetHost />
    <ShellTopBar v-if="!embed" />
    <!-- Below the bar, which already leaves room for the macOS traffic lights. -->
    <FontStatusBanner />
    <HomeWorkspace v-show="activeTab && activeTab.kind !== 'document'" />
    <CloudVersionDialog />
    <EditorWorkspace
      v-if="shown && shown.tab.kind === 'document'"
      :key="shown.key"
      :tab="shown.tab"
    />
    <LoadingScreen v-if="openingCloudLink && !embed" />
    <EmbedStatusOverlay v-if="embed" :status="embedStatus" />
  </div>
</template>
