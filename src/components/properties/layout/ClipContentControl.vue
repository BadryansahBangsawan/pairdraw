<script setup lang="ts">
import { computed } from 'vue'

import { MIXED } from '@pairdraw/vue/controls/node-props'
import { useSelectionLayout } from '@pairdraw/vue/controls/selection-layout'
import { useI18n } from '@pairdraw/vue/i18n'

import OverriddenMarker from '@/components/properties/OverriddenMarker.vue'
import { CLIP_OVERRIDE_FIELDS } from '@/components/properties/override-field-groups'

import LayoutCheckboxRow from './LayoutCheckboxRow.vue'

const layout = useSelectionLayout()
const { panels } = useI18n()

const state = computed(() => {
  const clips = layout.clipsContent.value
  return clips === MIXED ? 'indeterminate' : clips === true
})
</script>

<template>
  <div class="flex items-center gap-1">
    <LayoutCheckboxRow
      :model-value="state"
      :label="panels.clipContent"
      data-test-id="clip-content-checkbox"
      @toggle="layout.toggleClipsContent()"
    />
    <OverriddenMarker :node-id="layout.nodes.value.at(0)?.id" :fields="CLIP_OVERRIDE_FIELDS" />
  </div>
</template>
