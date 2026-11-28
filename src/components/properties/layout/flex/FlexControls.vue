<script setup lang="ts">
import { computed } from 'vue'

import type { LayoutDirection } from '@pairdraw/scene-graph'
import { useI18n } from '@pairdraw/vue/i18n'
import { useLayoutControlsContext } from '@pairdraw/vue/primitives/LayoutControls'

import AppSelect from '@/components/ui/select/AppSelect.vue'

import LayoutAlignmentControl from '../alignment/LayoutAlignmentControl.vue'
import ClipContentControl from '../ClipContentControl.vue'
import PaddingControls from '../padding/PaddingControls.vue'
import StrokesInLayoutControl from '../StrokesInLayoutControl.vue'
import FlexGapField from './FlexGapField.vue'
import FlexStackingControl from './FlexStackingControl.vue'
import WrapAlignContentControl from './WrapAlignContentControl.vue'

const ctx = useLayoutControlsContext()
const { panels } = useI18n()
/** Space between or around, which the grid keeps while it moves children across. */
const distribution = computed(() => {
  const align = ctx.node.primaryAxisAlign
  return align === 'SPACE_BETWEEN' || align === 'SPACE_AROUND' ? align : null
})
const alignmentCells = computed(() => {
  const horizontal = [
    panels.value.alignLeft,
    panels.value.alignCenterHorizontally,
    panels.value.alignRight
  ]
  const vertical = [
    panels.value.alignTop,
    panels.value.alignCenterVertically,
    panels.value.alignBottom
  ]
  return ctx.alignGrid.map((cell, index) => ({
    ...cell,
    label: `${vertical[Math.floor(index / 3)]}, ${horizontal[index % 3]}`,
    active:
      ctx.node.primaryAxisAlign === (distribution.value ?? cell.primary) &&
      ctx.node.counterAxisAlign === cell.counter
  }))
})
</script>

<template>
  <div class="mt-2">
    <label class="mb-1 block text-[11px] text-muted">{{ panels.direction }}</label>
    <AppSelect
      :label="panels.direction"
      :model-value="ctx.layoutDirection"
      :options="[
        { value: 'AUTO', label: panels.auto },
        { value: 'LTR', label: 'LTR' },
        { value: 'RTL', label: 'RTL' }
      ]"
      @update:model-value="ctx.setLayoutDirection($event as LayoutDirection)"
    />
  </div>
  <div class="mt-2 grid grid-cols-[78px_minmax(0,1fr)] items-start gap-3">
    <LayoutAlignmentControl
      data-test-id="layout-alignment-grid"
      :label="panels.alignment"
      :cells="alignmentCells"
      @select="(primary, counter) => ctx.setAlignment(distribution ?? primary, counter)"
    />
    <div class="flex min-w-0 flex-col gap-1.5">
      <FlexGapField />
      <FlexGapField v-if="ctx.node.layoutWrap === 'WRAP'" axis="counter" />
    </div>
  </div>
  <FlexStackingControl />
  <WrapAlignContentControl v-if="ctx.node.layoutWrap === 'WRAP'" />
  <PaddingControls />
  <ClipContentControl />
  <StrokesInLayoutControl />
</template>
