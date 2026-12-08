<script setup lang="ts">
import { tv } from 'tailwind-variants'
import { computed } from 'vue'

import { useMenuMessages } from '@pairdraw/vue/i18n'

import { describeSaveFailure } from '@/app/document/save-failure'
import { useEditorStore } from '@/app/editor/active-store'
import { useNotificationMessages } from '@/app/i18n/notifications'
import { openSettingsDialog } from '@/app/settings/dialog'
import AppButton from '@/components/ui/button/AppButton.vue'
import AppAlert from '@/components/ui/feedback/AppAlert.vue'
import saveFailureTheme from '@/theme/editor/save-failure'

const store = useEditorStore()
const notifications = useNotificationMessages()
const menu = useMenuMessages()
const styles = tv(saveFailureTheme)()
const failure = computed(() => store.state.saveFailure)
const described = computed(() => {
  const current = failure.value
  if (!current) return null
  return describeSaveFailure(notifications.value, store.state.documentName, current)
})

function onSaveAs() {
  void store.saveFigFileAs().catch((error: unknown) => {
    console.warn('Save As failed:', error)
  })
}
</script>

<template>
  <div v-if="described" :class="styles.root()">
    <AppAlert
      tone="error"
      :heading="described.heading"
      :description="described.detail ?? undefined"
      :ui="{ root: styles.alert() }"
    >
      <template #actions>
        <AppButton size="xs" variant="solid" @click="onSaveAs">
          {{ menu.saveAs }}
        </AppButton>
        <AppButton size="xs" variant="outline" @click="openSettingsDialog('diagnostics')">
          {{ notifications.viewDiagnostics }}
        </AppButton>
      </template>
    </AppAlert>
  </div>
</template>
