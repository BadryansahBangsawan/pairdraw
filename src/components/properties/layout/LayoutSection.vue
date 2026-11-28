<script setup lang="ts">
import { isGeneratedFrame } from '@pairdraw/scene-graph/generated'
import { LAYOUT_CONTAINER_TYPES } from '@pairdraw/vue/controls/selection-layout'
import { useI18n } from '@pairdraw/vue/i18n'
import { LayoutControlsRoot } from '@pairdraw/vue/primitives/LayoutControls'

import { hasAutoLayoutParent } from '@/components/properties/layout/absolute-position'
import ClipContentControl from '@/components/properties/layout/ClipContentControl.vue'
import FlexControls from '@/components/properties/layout/flex/FlexControls.vue'
import GridChildControls from '@/components/properties/layout/grid/GridChildControls.vue'
import GridControls from '@/components/properties/layout/grid/GridControls.vue'
import LayoutCheckboxRow from '@/components/properties/layout/LayoutCheckboxRow.vue'
import LayoutFlowControl from '@/components/properties/layout/LayoutFlowControl.vue'
import LayoutWrapToggle from '@/components/properties/layout/LayoutWrapToggle.vue'
import PaddingControls from '@/components/properties/layout/padding/PaddingControls.vue'
import SizeControls from '@/components/properties/layout/size/SizeControls.vue'
import StrokesInLayoutControl from '@/components/properties/layout/StrokesInLayoutControl.vue'
import TextResizingControl from '@/components/properties/layout/TextResizingControl.vue'
import OverriddenMarker from '@/components/properties/OverriddenMarker.vue'
import {
  AUTO_LAYOUT_OVERRIDE_FIELDS,
  SIZE_OVERRIDE_FIELDS
} from '@/components/properties/override-field-groups'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'

const { panels } = useI18n()

/** The parent whose layout decides whether Absolute position applies to this layer. */
function parentNode(ctx: {
  editor: { graph: { getNode: (id: string) => unknown } }
  node: { parentId?: string }
}) {
  const parent = ctx.node.parentId ? ctx.editor.graph.getNode(ctx.node.parentId) : undefined
  return parent as { layoutMode?: string } | undefined
}
</script>

<template>
  <LayoutControlsRoot v-slot="ctx">
    <template v-if="ctx.node">
      <!-- A generated frame, such as a shape with text, lays out its own sublayers; its auto layout is not offered. -->
      <PanelSection
        :label="
          ctx.node.layoutMode === 'NONE' || isGeneratedFrame(ctx.node)
            ? panels.layout
            : panels.autoLayout
        "
      >
        <template #actions>
          <OverriddenMarker
            v-if="LAYOUT_CONTAINER_TYPES.has(ctx.node.type)"
            :node-id="ctx.node.id"
            :fields="[
              'layoutMode',
              'layoutWrap',
              'primaryAxisSizingMode',
              'counterAxisSizingMode',
              'primaryAxisAlignItems',
              'counterAxisAlignItems',
              'paddingTop',
              'paddingRight',
              'paddingBottom',
              'paddingLeft',
              'itemSpacing',
              'counterAxisSpacing',
              'strokesIncludedInLayout',
              'itemReverseZIndex',
              'layoutAlignSelf',
              'layoutGrow',
              'counterAxisAlignContent'
            ]"
          />
          <IconButton
            :label="ctx.node.layoutMode === 'NONE' ? panels.addAutoLayout : panels.removeAutoLayout"
            size="xs"
            :active="ctx.node.layoutMode !== 'NONE'"
            class="data-[state=on]:bg-accent/15"
            @click="
              ctx.editor.setLayoutMode(
                ctx.node.id,
                ctx.node.layoutMode === 'NONE' ? 'VERTICAL' : 'NONE'
              )
            "
          >
            <icon-lucide-layout-panel-top class="size-3.5" />
          </IconButton>
        </template>

        <LayoutFlowControl v-if="LAYOUT_CONTAINER_TYPES.has(ctx.node.type)">
          <LayoutWrapToggle v-if="ctx.isFlex" />
        </LayoutFlowControl>
        <div v-if="ctx.node.type !== 'TEXT'" class="mt-2 mb-1 text-[11px] text-muted">
          {{ panels.dimensions }}
        </div>
        <TextResizingControl v-if="ctx.node.type === 'TEXT'" />
        <SizeControls />
        <LayoutCheckboxRow
          v-if="!ctx.isMulti && hasAutoLayoutParent(parentNode(ctx))"
          :model-value="ctx.node.layoutPositioning === 'ABSOLUTE'"
          :label="panels.absolutePosition"
          data-test-id="absolute-position-toggle"
          @toggle="
            ctx.editor.setLayoutPositioning(
              [ctx.node.id],
              ctx.node.layoutPositioning === 'ABSOLUTE' ? 'AUTO' : 'ABSOLUTE'
            )
          "
        />
        <GridChildControls v-if="ctx.isGridChild" />
        <ClipContentControl
          v-if="LAYOUT_CONTAINER_TYPES.has(ctx.node.type) && ctx.node.layoutMode === 'NONE'"
        />

        <template
          v-if="LAYOUT_CONTAINER_TYPES.has(ctx.node.type) && ctx.node.layoutMode !== 'NONE'"
        >
          <FlexControls v-if="ctx.isFlex" />
          <template v-if="ctx.isGrid">
            <GridControls />
            <PaddingControls />
            <ClipContentControl />
            <StrokesInLayoutControl />
          </template>
        </template>
      </PanelSection>
    </template>
  </LayoutControlsRoot>
</template>
