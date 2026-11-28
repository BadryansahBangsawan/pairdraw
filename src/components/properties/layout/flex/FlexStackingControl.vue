<script setup lang="ts">
import { useI18n } from '@pairdraw/vue/i18n'
import { useLayoutControlsContext } from '@pairdraw/vue/primitives/LayoutControls'

import LayoutCheckboxRow from '@/components/properties/layout/LayoutCheckboxRow.vue'

const ctx = useLayoutControlsContext()
const { panels } = useI18n()

/** Figma's canvas stacking: the first child drawn above the rest. */
function toggleFirstOnTop() {
  ctx.editor.updateNodeWithUndo(
    ctx.node.id,
    { itemReverseZIndex: !ctx.node.itemReverseZIndex },
    'Reverse z-index'
  )
}
</script>

<template>
  <LayoutCheckboxRow
    :model-value="ctx.node.itemReverseZIndex"
    :label="panels.firstOnTop"
    data-test-id="first-on-top"
    @toggle="toggleFirstOnTop"
  />
</template>
