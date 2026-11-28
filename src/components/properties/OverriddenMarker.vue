<script setup lang="ts">
import { computed } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'
import IconButton from '@/components/ui/button/IconButton.vue'

import { canShowOverrideMarker } from './override-marker'

const {
  /** The layer whose override state decides whether this row is marked. */
  nodeId,
  /** The fields this row's controls write, in the names the instance override state uses. */
  fields
} = defineProps<{
  nodeId?: string
  fields: readonly string[]
}>()

const store = useEditorStore()
const { panels } = useI18n()

const canOverride = computed(() =>
  canShowOverrideMarker(nodeId, store.state.selectedIds, (id) => store.canOverrideFields(id))
)

const overridden = computed(() => {
  const id = nodeId
  if (!id) return false
  const recorded = store.overriddenFields(id)
  return fields.some((field) => recorded.has(field))
})

function reset() {
  if (!nodeId) return
  store.resetLayerOverrideFields(nodeId, [...fields])
}
</script>

<template>
<<<<<<< HEAD
  <span v-if="overridden" class="inline-flex items-center" data-slot="override-marker">
    <span aria-hidden="true" class="mr-0.5 size-1.5 rounded-full bg-accent" />
    <IconButton :label="panels.resetOverride" data-test-id="instance-reset-property" @click="reset">
      <icon-lucide-rotate-ccw class="size-3.5" />
    </IconButton>
=======
  <!-- The slot keeps its width whether or not a marker shows, so rows never shift. -->
  <span
    v-if="canOverride"
    class="inline-flex w-6 items-center justify-end"
    data-slot="override-marker"
  >
    <template v-if="overridden">
      <span aria-hidden="true" class="mr-0.5 size-1.5 rounded-full bg-accent" />
      <IconButton
        :label="panels.resetOverride"
        data-test-id="instance-reset-property"
        @click="reset"
      >
        <icon-lucide-rotate-ccw class="size-3.5" />
      </IconButton>
    </template>
>>>>>>> 3ee2e3716 (fix(editor): reset a row's mapped keys and mark the rows that record)
  </span>
</template>
