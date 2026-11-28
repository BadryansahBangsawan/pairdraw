<script setup lang="ts">
import { useI18n } from '@pairdraw/vue/i18n'
import { useLayoutControlsContext } from '@pairdraw/vue/primitives/LayoutControls'

import NumberField from '@/components/inputs/NumberField.vue'

const ctx = useLayoutControlsContext()
const { panels } = useI18n()

/** The stored placement, with the auto-placement defaults for a layer that has none. */
function setPlacement(patch: {
  column?: number
  row?: number
  columnSpan?: number
  rowSpan?: number
}) {
  ctx.editor.setGridPlacement([ctx.node.id], patch)
}

function placed(key: 'column' | 'row' | 'columnSpan' | 'rowSpan'): number {
  const position = ctx.node.gridPosition
  if (position) return position[key]
  return key === 'columnSpan' || key === 'rowSpan' ? 1 : 0
}
</script>

<template>
  <div class="mt-2">
    <div class="mb-1 flex items-center justify-between">
      <label class="text-[11px] text-muted">{{ panels.gridPlacement }}</label>
    </div>
    <div class="grid grid-cols-2 gap-1.5">
      <NumberField
        :model-value="placed('column')"
        :min="0"
        :icon="'C'"
        :label="panels.gridColumnStart"
        data-test-id="grid-column-start"
        @commit="setPlacement({ column: $event })"
      />
      <NumberField
        :model-value="placed('row')"
        :min="0"
        :icon="'R'"
        :label="panels.gridRowStart"
        data-test-id="grid-row-start"
        @commit="setPlacement({ row: $event })"
      />
      <NumberField
        :model-value="placed('columnSpan')"
        :min="1"
        :icon="'C'"
        :label="panels.gridColumnSpan"
        data-test-id="grid-column-span"
        @commit="setPlacement({ columnSpan: $event })"
      />
      <NumberField
        :model-value="placed('rowSpan')"
        :min="1"
        :icon="'R'"
        :label="panels.gridRowSpan"
        data-test-id="grid-row-span"
        @commit="setPlacement({ rowSpan: $event })"
      />
    </div>
  </div>
</template>
