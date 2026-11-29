<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'
import PanelSection from '@/components/ui/panel/PanelSection.vue'

import ComponentDocumentationFields from './ComponentDocumentationFields.vue'

const { nodeId } = defineProps<{ nodeId: string }>()
const store = useEditorStore()
const { panels } = useI18n()

const node = computed(() => store.graph.getNode(nodeId) ?? null)
const owner = computed(() => {
  if (node.value?.type !== 'INSTANCE') return node.value
  return node.value.componentId ? (store.graph.getNode(node.value.componentId) ?? null) : null
})
// Only the component itself is editable: on an instance the owner is its main component, and
// editing that from the instance would change every instance (Figma keeps it read-only there).
const canEdit = computed(
  () =>
    (node.value?.type === 'COMPONENT' || node.value?.type === 'COMPONENT_SET') &&
    (owner.value?.type === 'COMPONENT' || owner.value?.type === 'COMPONENT_SET')
)
const visible = computed(() => {
  if (store.state.selectedIds.size !== 1 || !node.value || !owner.value) return false
  if (canEdit.value) return true
  return Boolean(owner.value.symbolDescription || owner.value.symbolLinks.length > 0)
})
const readOnly = computed(() => !canEdit.value)

const description = ref('')
const link = ref('')
const invalid = ref(false)

function reset() {
  description.value = owner.value?.symbolDescription ?? ''
  link.value = owner.value?.symbolLinks[0]?.uri ?? ''
  invalid.value = false
}

watch(
  [
    () => owner.value?.id,
    () => owner.value?.symbolDescription,
    () => owner.value?.symbolLinks.map((entry) => entry.uri).join('\n')
  ],
  reset,
  { immediate: true }
)

function commitDescription() {
  const target = owner.value
  if (!target || !canEdit.value || description.value === target.symbolDescription) return
  store.updateNodeWithUndo(
    target.id,
    { symbolDescription: description.value },
    'Edit component description'
  )
}

function commitLink() {
  const target = owner.value
  if (!target || !canEdit.value) return
  const value = link.value.trim()
  if (value) {
    let valid: boolean
    try {
      const url = new URL(value)
      valid = url.protocol === 'http:' || url.protocol === 'https:'
    } catch {
      valid = false
    }
    if (!valid) {
      invalid.value = true
      return
    }
  }
  invalid.value = false
  if (value === (target.symbolLinks[0]?.uri ?? '')) return
  store.updateNodeWithUndo(
    target.id,
    { symbolLinks: value ? [{ uri: value }] : [] },
    'Edit component documentation link'
  )
}
</script>

<template>
  <PanelSection v-if="visible" :label="panels.componentDescription">
    <ComponentDocumentationFields
      v-model:description="description"
      v-model:link="link"
      :read-only="readOnly"
      :invalid="invalid"
      @commit-description="commitDescription"
      @commit-link="commitLink"
    />
  </PanelSection>
</template>
