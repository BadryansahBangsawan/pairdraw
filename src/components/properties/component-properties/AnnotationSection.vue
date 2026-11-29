<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { slotScope } from '@pairdraw/scene-graph/slots'
import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'
import AppButton from '@/components/ui/button/AppButton.vue'
import AppTextarea from '@/components/ui/input/AppTextarea.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'

const { nodeId } = defineProps<{ nodeId: string }>()
const store = useEditorStore()
const { panels } = useI18n()

const node = computed(() => store.graph.getNode(nodeId) ?? null)
const singleSelection = computed(() => store.state.selectedIds.size === 1)
/**
 * Dev Mode notes are not a design override, but our archive only saves a copy's own record, so a
 * note on the locked part of an instance would not survive a save; show it read-only there.
 */
const locked = computed(() => {
  const parentId = node.value?.parentId
  if (!parentId) return false
  return slotScope(store.graph, parentId).kind === 'locked'
})
const notes = computed(() => node.value?.annotations ?? [])
const categories = computed(() => [...store.graph.annotationCategories.values()])
const categoryOptions = computed(() =>
  categories.value.map((category) => ({ value: category.id, label: category.label }))
)
const text = ref('')
const categoryId = ref('')
watch(
  notes,
  (value) => {
    text.value = value[0]?.labelMarkdown ?? ''
    categoryId.value = value[0]?.categoryId ?? ''
  },
  { immediate: true }
)

function commit() {
  if (locked.value) return
  const current = notes.value[0]
  const next = text.value
  if ((current?.labelMarkdown ?? '') === next && (current?.categoryId ?? '') === categoryId.value)
    return
  const annotations =
    next || categoryId.value
      ? [
          {
            label: next,
            labelMarkdown: next,
            properties: current?.properties ?? [],
            categoryId: categoryId.value || null
          }
        ]
      : []
  if (!node.value) return
  store.updateNodeWithUndo(node.value.id, { annotations }, 'Edit annotation')
}

function commitCategory(value: string) {
  categoryId.value = value
  commit()
}

function removeNote() {
  if (!node.value) return
  store.updateNodeWithUndo(node.value.id, { annotations: [] }, 'Remove annotation')
  text.value = ''
  categoryId.value = ''
}
</script>

<template>
  <PanelSection
    v-if="singleSelection && node && (notes.length > 0 || !locked)"
    :label="panels.annotations"
  >
    <div class="flex flex-col gap-2">
      <span v-if="locked" class="text-xs text-muted">{{ panels.annotationLocked }}</span>
      <AppTextarea
        v-if="!locked"
        v-model="text"
        :label="panels.annotationText"
        :rows="3"
        data-test-id="annotation-text"
        @blur="commit"
      />
      <p v-else class="whitespace-pre-wrap text-xs" data-test-id="annotation-read-only">
        {{ text || panels.noAnnotations }}
      </p>
      <AppSelect
        :label="panels.annotationCategory"
        :model-value="categoryId"
        :options="categoryOptions"
        :disabled="locked"
        data-test-id="annotation-category"
        @update:model-value="commitCategory"
      />
      <div v-if="!locked" class="flex gap-2">
        <AppButton data-test-id="annotation-remove" @click="removeNote">
          {{ panels.removeAnnotation }}
        </AppButton>
      </div>
    </div>
  </PanelSection>
</template>
