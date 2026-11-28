<script setup lang="ts">
import { computed } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'
import IconButton from '@/components/ui/button/IconButton.vue'

const props = defineProps<{
  /** The layer whose override state decides whether this row is marked. */
  nodeId?: string
  /** The fields this row's controls write, in the names the instance override state uses. */
  fields: readonly string[]
}>()

const store = useEditorStore()
const { panels } = useI18n()

const overridden = computed(() => {
  const id = props.nodeId
  if (!id) return false
  const fields = store.overriddenFields(id)
  return props.fields.some((field) => fields.has(field))
})

function reset() {
  if (!props.nodeId) return
  store.resetLayerOverrideFields(props.nodeId, [...props.fields])
}
</script>

<template>
  <span v-if="overridden" class="inline-flex items-center" data-slot="override-marker">
    <span aria-hidden="true" class="mr-0.5 size-1.5 rounded-full bg-accent" />
    <IconButton :label="panels.resetOverride" data-test-id="instance-reset-property" @click="reset">
      <icon-lucide-rotate-ccw class="size-3.5" />
    </IconButton>
  </span>
</template>
