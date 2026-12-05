<script setup lang="ts">
import { computed, ref } from 'vue'

import { useCloudMessages, useCommonMessages } from '@pairdraw/vue/i18n'

import { cloudOfficialListed } from '@/app/cloud/availability'
import { openCloudConnect } from '@/app/cloud/connect/flow'
import { unsentCloudDocumentCount } from '@/app/cloud/documents/status'
import { cloudServerHost } from '@/app/cloud/servers/address'
import {
  cloudServers,
  findCloudServer,
  homeCloudServer,
  showCloudServerOnHome
} from '@/app/cloud/servers/store'
import { cloudConnection } from '@/app/cloud/sessions/connection'
import { disconnectCloudServer } from '@/app/cloud/sessions/disconnect'
import { signOutOfCloud } from '@/app/cloud/sessions/sign-out'
import { openExternalLink, toast } from '@/app/shell/ui'
import AppConfirmationDialog from '@/components/ui/dialog/AppConfirmationDialog.vue'
import { useHeldContent } from '@/components/ui/overlay/held'
import { OFFICIAL_CLOUD_URL } from '@/constants'

import CloudSettingsPanel from './CloudSettingsPanel.vue'
import type { CloudServerEntry } from './types'

/** The Cloud section of Settings: the saved servers with their live sessions, and their actions. */
const t = useCloudMessages()
const common = useCommonMessages()
const entries = computed<CloudServerEntry[]>(() =>
  cloudServers.value.map((server) => {
    const connection = cloudConnection(server.id)
    const account = connection.account ?? server.account
    let session: CloudServerEntry['session'] = account ? 'signed-in' : 'signed-out'
    if (
      connection.state === 'pending' ||
      connection.state === 'closed' ||
      connection.state === 'expired' ||
      connection.state === 'signed-out'
    ) {
      session = connection.state
    }
    return {
      id: server.id,
      host: cloudServerHost(server.url),
      kind: server.kind,
      account,
      session,
      onHome: homeCloudServer.value?.id === server.id
    }
  })
)

/** The server being removed, and how many documents would lose changes the server hasn't got. */
const removing = ref<{ entry: CloudServerEntry; unsaved: number } | null>(null)
const removingShown = useHeldContent(removing)

async function askToRemove(id: string) {
  const entry = entries.value.find((candidate) => candidate.id === id)
  if (!entry) return
  const unsaved = await unsentCloudDocumentCount(id).catch(() => 0)
  removing.value = { entry, unsaved }
}

function manageAccount(id: string) {
  const server = findCloudServer(id)
  if (server) void openExternalLink(new URL('/account', server.url).href)
}

async function signOut(id: string) {
  const discovery = cloudConnection(id).discovery
  if (!discovery) return
  try {
    await signOutOfCloud(id, discovery)
  } catch {
    toast.error(t.value.settingsSignOutFailed)
  }
}

async function remove() {
  const entry = removing.value?.entry
  removing.value = null
  if (!entry) return
  // The server may still be signed in with a token without a live connection; Disconnect asks it
  // again for its discovery itself, so this passes on only what is already known.
  const discovery = cloudConnection(entry.id).discovery
  try {
    if (!(await disconnectCloudServer(entry.id, discovery)))
      toast.error(t.value.settingsSignOutFailed)
  } catch (error) {
    // Everything on this device has to be gone before the server leaves Settings; say so.
    console.warn('[Cloud] Could not disconnect the server', error)
    toast.error(t.value.settingsDisconnectFailed)
  }
}
</script>

<template>
  <div class="flex min-h-0 min-w-0 flex-1 flex-col">
    <CloudSettingsPanel
      :servers="entries"
      :official="OFFICIAL_CLOUD_URL !== null"
      :listed="cloudOfficialListed"
      @connect="(kind) => openCloudConnect({ kind })"
      @sign-in="(id) => openCloudConnect({ serverId: id })"
      @manage-account="manageAccount"
      @show-on-home="showCloudServerOnHome"
      @sign-out="signOut"
      @remove="askToRemove"
    />
    <AppConfirmationDialog
      :open="removing !== null"
      tone="danger"
      :heading="t.settingsDisconnectHeading({ host: removingShown?.entry.host ?? '' })"
      :description="
        removingShown?.unsaved
          ? t.settingsDisconnectUnsavedDescription(removingShown.unsaved)
          : t.settingsDisconnectDescription
      "
      :cancel-label="common.cancel"
      :confirm-label="
        removingShown?.unsaved ? t.settingsDisconnectAndDiscard : t.settingsDisconnect
      "
      @update:open="(open) => !open && (removing = null)"
      @confirm="remove"
    />
  </div>
</template>
