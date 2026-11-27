<script setup lang="ts">
import { nextTick, ref } from 'vue'

import type { SharedStyleKind } from '@pairdraw/scene-graph'
import { useI18n } from '@pairdraw/vue/i18n'

import { useSharedStylePicker } from '@/components/properties/shared-style/useSharedStylePicker'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelFieldGroup from '@/components/ui/panel/PanelFieldGroup.vue'
import PanelGrid from '@/components/ui/panel/PanelGrid.vue'
import AppPickerField from '@/components/ui/select/AppPickerField.vue'

const { kind, label } = defineProps<{ kind: SharedStyleKind; label: string }>()
const { visible, value, options, update, defaultName, create } = useSharedStylePicker(kind)
const { panels, common } = useI18n()

const creating = ref(false)
const name = ref('')
const nameField = ref<HTMLInputElement | null>(null)

async function startCreate() {
  name.value = defaultName.value
  creating.value = true
  await nextTick()
  nameField.value?.select()
}

function confirmCreate() {
  if (!creating.value) return
  create(name.value)
  creating.value = false
}
</script>

<template>
  <PanelGrid v-if="visible" class="mb-1.5">
    <PanelFieldGroup :label="label">
      <div class="flex items-center gap-1">
        <div class="min-w-0 flex-1">
          <AppPickerField
            :model-value="value"
            :items="options"
            :label="label"
            :search-placeholder="panels.searchStyles"
            :empty-label="panels.noStylesFound"
            :close-label="common.close"
            :data-property="`${kind}-style`"
            @update:model-value="update"
          />
        </div>
        <IconButton
          :label="panels.createStyle"
          v-test-id="`${kind}-style-create`"
          @click="startCreate"
        >
          <icon-lucide-plus class="size-3.5" />
        </IconButton>
      </div>
    </PanelFieldGroup>
    <form
      v-if="creating"
      class="mt-1 flex items-center gap-2 rounded border border-border px-2 py-1"
      @submit.prevent="confirmCreate"
    >
      <input
        ref="nameField"
        v-model="name"
        type="text"
        :aria-label="panels.createStyleName"
        :placeholder="panels.createStyleName"
        class="min-w-0 flex-1 bg-transparent text-xs text-surface outline-none placeholder:text-muted"
        data-test-id="style-create-name"
        @keydown.esc.stop="creating = false"
      />
      <button
        type="submit"
        class="shrink-0 rounded px-1.5 py-0.5 text-xs text-accent hover:bg-panel-field"
        data-test-id="style-create-confirm"
      >
        {{ panels.createStyleConfirm }}
      </button>
      <button
        type="button"
        class="shrink-0 text-xs text-muted hover:text-surface"
        @click="creating = false"
      >
        {{ common.cancel }}
      </button>
    </form>
  </PanelGrid>
</template>
