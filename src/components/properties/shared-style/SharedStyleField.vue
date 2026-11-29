<script setup lang="ts">
import { ref } from 'vue'

import type { SharedStyleKind } from '@pairdraw/scene-graph'
import { useI18n } from '@pairdraw/vue/i18n'
import { vTestId } from '@pairdraw/vue/testing'

import StyleDefinitionRow from '@/components/properties/shared-style/StyleDefinitionRow.vue'
import StyleNameRow from '@/components/properties/shared-style/StyleNameRow.vue'
import { useSharedStylePicker } from '@/components/properties/shared-style/useSharedStylePicker'
import { useStyleCreation } from '@/components/properties/shared-style/useStyleCreation'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelFieldGroup from '@/components/ui/panel/PanelFieldGroup.vue'
import PanelGrid from '@/components/ui/panel/PanelGrid.vue'
import AppPickerField from '@/components/ui/select/AppPickerField.vue'

const { kind, label } = defineProps<{ kind: SharedStyleKind; label: string }>()
const { visible, value, options, update, defaultName, create, canCreate } =
  useSharedStylePicker(kind)
const { panels, common } = useI18n()

const {
  creating,
  name,
  start: startCreate,
  confirm: confirmCreate,
  cancel: cancelCreate
} = useStyleCreation({
  defaultName,
  create,
  returnFocus: () => createButton.value?.focus()
})

const createButton = ref<InstanceType<typeof IconButton> | null>(null)
const editing = ref(false)
const editingStyleId = ref<string | null>(null)

function startEdit() {
  if (typeof value.value !== 'string' || value.value === 'NONE' || value.value === 'MIXED') return
  editingStyleId.value = value.value
  editing.value = true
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
          :label="panels.editStyle"
          v-test-id="`${kind}-style-edit`"
          :disabled="!hasStyle || value === 'MIXED' || typeof value !== 'string'"
          @click="startEdit"
        >
          <icon-lucide-pencil class="size-3.5" />
        </IconButton>
        <IconButton
          ref="createButton"
          :label="panels.createStyle"
          v-test-id="`${kind}-style-create`"
          :disabled="!canCreate"
          @click="startCreate"
        >
          <icon-lucide-plus class="size-3.5" />
        </IconButton>
      </div>
    </PanelFieldGroup>
    <StyleDefinitionRow v-if="editing && editingStyleId" :kind="kind" :style-id="editingStyleId" />
    <StyleNameRow
      v-if="creating"
      v-model="name"
      :label="panels.createStyleName"
      :placeholder="panels.createStyleName"
      :confirm-label="panels.createStyleConfirm"
      :cancel-label="common.cancel"
      @confirm="confirmCreate"
      @cancel="cancelCreate"
    />
  </PanelGrid>
</template>
