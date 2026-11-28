<script setup lang="ts">
import { computed } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'
import { useLayoutControlsContext } from '@pairdraw/vue/primitives/LayoutControls'

import AppSelect from '@/components/ui/select/AppSelect.vue'

const ctx = useLayoutControlsContext()
const { panels } = useI18n()

const options = computed(() => [
  { value: 'AUTO', label: panels.value.wrapAlignAuto },
  { value: 'SPACE_BETWEEN', label: panels.value.wrapAlignSpaceBetween }
])

/** The lines a wrapped layout stacks, aligned as a block inside the frame. */
function choose(value: string) {
  ctx.editor.updateNodeWithUndo(
    ctx.node.id,
    { counterAxisAlignContent: value as 'AUTO' | 'SPACE_BETWEEN' },
    'Set wrap alignment'
  )
}
</script>

<template>
  <div class="mt-2 grid grid-cols-[78px_minmax(0,1fr)] items-center gap-3">
    <label class="text-[11px] text-muted">{{ panels.wrapAlignment }}</label>
    <AppSelect
      data-test-id="wrap-align-content"
      :label="panels.wrapAlignment"
      :model-value="ctx.node.counterAxisAlignContent"
      :options="options"
      @update:model-value="choose(String($event))"
    />
  </div>
</template>
