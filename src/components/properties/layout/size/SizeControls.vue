<script setup lang="ts">
import { SelectRoot, SelectTrigger } from 'reka-ui'
import { computed } from 'vue'

import { useI18n } from '@pairdraw/vue/i18n'
import { useLayoutControlsContext } from '@pairdraw/vue/primitives/LayoutControls'

import SizeAxisField from '@/components/properties/layout/size/SizeAxisField.vue'
import SizeLimitField from '@/components/properties/layout/size/SizeLimitField.vue'
import type { SizeLimitItem } from '@/components/properties/layout/size/types'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelGrid from '@/components/ui/panel/PanelGrid.vue'

const ctx = useLayoutControlsContext()
const { panels } = useI18n()

const sizeLimits = computed<SizeLimitItem[]>(() => [
  {
    prop: 'minWidth',
    icon: panels.value.minWidthShort,
    label: panels.value.minWidthShort,
    setLabel: panels.value.setToCurrentWidth,
    removeLabel: panels.value.removeMinWidth
  },
  {
    prop: 'maxWidth',
    icon: panels.value.maxWidthShort,
    label: panels.value.maxWidthShort,
    setLabel: panels.value.setToCurrentWidth,
    removeLabel: panels.value.removeMaxWidth
  },
  {
    prop: 'minHeight',
    icon: panels.value.minHeightShort,
    label: panels.value.minHeightShort,
    setLabel: panels.value.setToCurrentHeight,
    removeLabel: panels.value.removeMinHeight
  },
  {
    prop: 'maxHeight',
    icon: panels.value.maxHeightShort,
    label: panels.value.maxHeightShort,
    setLabel: panels.value.setToCurrentHeight,
    removeLabel: panels.value.removeMaxHeight
  }
])

const visibleSizeLimits = computed(() =>
  sizeLimits.value.filter((item) => ctx.node[item.prop] != null)
)
const missingSizeLimits = computed(() =>
  sizeLimits.value.filter((item) => ctx.node[item.prop] == null)
)

/** Figma's size dropdown adds a limit at the layer's current size. */
function addSizeLimit(prop: string) {
  ctx.setSizeLimitToCurrent(prop as (typeof sizeLimits.value)[number]['prop'])
}
</script>

<template>
  <PanelGrid :columns="1">
    <SizeAxisField axis="width" icon="W" :label="panels.width" :disabled="!ctx.resizes" />
    <SizeAxisField axis="height" icon="H" :label="panels.height" :disabled="!ctx.resizes" />
    <template v-if="ctx.aspectRatioLockable" #actions>
      <IconButton
        :label="panels.lockAspectRatio"
        size="xs"
        toggle
        :active="ctx.aspectRatioLocked"
        data-test-id="aspect-ratio-lock"
        @click="ctx.toggleAspectRatioLock"
      >
        <icon-lucide-proportions class="size-3" />
      </IconButton>
    </template>
  </PanelGrid>

  <PanelGrid v-if="visibleSizeLimits.length" :columns="2" class="mt-1.5">
    <SizeLimitField v-for="item in visibleSizeLimits" :key="item.prop" :item="item" />
  </PanelGrid>

  <div v-if="missingSizeLimits.length" class="mt-1.5 flex items-center gap-1">
    <SelectRoot @update:model-value="(value) => addSizeLimit(String(value))">
      <SelectTrigger
        data-test-id="add-size-limit"
        :aria-label="panels.addSizeLimit"
        class="flex h-6 cursor-pointer items-center gap-1 rounded-chip bg-well px-1.5 text-[11px] text-muted outline-none ring-1 ring-inset ring-divider hover:text-surface data-[state=open]:bg-accent/15"
      >
        <icon-lucide-plus class="size-3" />
        {{ panels.addSizeLimit }}
      </SelectTrigger>
      <AppSelectContent align="start">
        <AppSelectItem v-for="item in missingSizeLimits" :key="item.prop" :value="item.prop">
          {{ item.label }}
        </AppSelectItem>
      </AppSelectContent>
    </SelectRoot>
  </div>
</template>
