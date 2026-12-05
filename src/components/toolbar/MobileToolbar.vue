<script setup lang="ts">
import { AnimatePresence, motion } from 'motion-v'
import { ToolbarRoot } from 'reka-ui'
import { tv } from 'tailwind-variants'
import IconChevronLeft from '~icons/lucide/chevron-left'
import IconChevronRight from '~icons/lucide/chevron-right'

import type { EditorToolDef, Tool } from '@pairdraw/core'
import { useMenuMessages } from '@pairdraw/vue/i18n'
import { getToolbarToolSelection, ToolbarItem } from '@pairdraw/vue/primitives/Toolbar'
import { toolbarToolTestId } from '@pairdraw/vue/testing'

import { animationsEnabled } from '@/app/shell/motion'
import { useMotionTransitions } from '@/app/shell/motion/transitions'
import ShapeToolButton from '@/components/toolbar/ShapeToolButton.vue'
import ToolbarActionGroup from '@/components/toolbar/ToolbarActionGroup.vue'
import ToolButton from '@/components/toolbar/ToolButton.vue'
import ToolFlyout from '@/components/toolbar/ToolFlyout.vue'
import type {
  ToolbarActionItem,
  ToolbarUI,
  ToolIconMap,
  ToolLabels
} from '@/components/toolbar/types'
import toolbarTheme from '@/theme/toolbar'

const {
  tools,
  activeTool,
  flyoutSelections,
  toolIcons,
  toolLabels,
  toolShortcuts,
  ui,
  mobileCategory,
  slideDirection,
  hasPrev,
  hasNext,
  editActions,
  arrangeActions
} = defineProps<{
  tools: EditorToolDef[]
  activeTool: Tool
  flyoutSelections: ReadonlyMap<Tool, Tool>
  toolIcons: ToolIconMap
  toolLabels: ToolLabels
  toolShortcuts: Readonly<Record<Tool, string>>
  ui?: ToolbarUI
  mobileCategory: number
  slideDirection: number
  hasPrev: boolean
  hasNext: boolean
  editActions: ToolbarActionItem[]
  arrangeActions: ToolbarActionItem[]
}>()

const toolbar = tv(toolbarTheme)
const styles = toolbar()
const menu = useMenuMessages()

const emit = defineEmits<{
  setTool: [tool: Tool]
  prev: []
  next: []
  action: [item: ToolbarActionItem]
}>()

const { quick: itemTransition, layout: layoutTransition } = useMotionTransitions()

const slideVariants = {
  initial: (dir: unknown) => ({ opacity: 0, x: (dir as number) * 20 }),
  animate: { opacity: 1, x: 0 },
  exit: (dir: unknown) => ({ opacity: 0, x: (dir as number) * -20 })
}

function navigationClass(disabled: boolean) {
  return toolbar({ disabled }).navigationAction({ class: ui?.navigationAction })
}

function selectedTool(tool: EditorToolDef) {
  return getToolbarToolSelection(tool, activeTool, flyoutSelections)
}
</script>

<template>
  <div
    data-test-id="mobile-toolbar"
    data-canvas-inset="bottom"
    :class="styles.mobileDock({ class: ui?.mobileDock })"
  >
    <motion.button
      data-test-id="mobile-toolbar-prev"
      :aria-label="menu.previousToolbarCategory"
      :disabled="!hasPrev"
      :data-disabled="!hasPrev || undefined"
      :class="navigationClass(!hasPrev)"
      :animate="{ opacity: hasPrev ? 1 : 0 }"
      :transition="itemTransition"
      @click="emit('prev')"
    >
      <IconChevronLeft :class="styles.navigationIcon({ class: ui?.navigationIcon })" />
    </motion.button>

    <ToolbarRoot as-child>
      <motion.div
        :layout="animationsEnabled"
        data-test-id="mobile-toolbar-container"
        :class="styles.mobileBar({ class: ui?.mobileBar })"
        :transition="layoutTransition"
      >
        <AnimatePresence mode="popLayout" :custom="slideDirection">
          <motion.div
            v-if="mobileCategory === 0"
            key="tools"
            data-test-id="mobile-toolbar-tools"
            :class="styles.mobileGroup({ class: ui?.mobileGroup })"
            :variants="slideVariants"
            initial="initial"
            animate="animate"
            exit="exit"
            :transition="itemTransition"
          >
            <template v-for="tool in tools" :key="tool.key">
              <ToolFlyout
                v-if="tool.flyout && selectedTool(tool) === 'SHAPE_WITH_TEXT'"
                mobile
                :tool="tool"
                :active-tool="activeTool"
                :selected-tool="selectedTool(tool)"
                :tool-icons="toolIcons"
                :tool-labels="toolLabels"
                :tool-shortcuts="toolShortcuts"
                :ui="ui"
                @select="emit('setTool', $event)"
              >
                <ShapeToolButton mobile :ui="ui" />
              </ToolFlyout>

              <ToolFlyout
                v-else-if="tool.flyout"
                mobile
                :tool="tool"
                :active-tool="activeTool"
                :selected-tool="selectedTool(tool)"
                :tool-icons="toolIcons"
                :tool-labels="toolLabels"
                :tool-shortcuts="toolShortcuts"
                :ui="ui"
                @select="emit('setTool', $event)"
              />

              <ShapeToolButton v-else-if="tool.key === 'SHAPE_WITH_TEXT'" mobile :ui="ui" />

              <ToolbarItem v-else v-slot="{ active, actions }" :tool="tool.key">
                <ToolButton
                  mobile
                  :data-test-id="toolbarToolTestId(tool.key, true)"
                  :icon="toolIcons[tool.key]"
                  :label="toolLabels[tool.key]"
                  :active="
                    active ||
                    getToolbarToolSelection(tool, activeTool, flyoutSelections) === activeTool
                  "
                  :ui="ui"
                  @click="actions.select"
                />
              </ToolbarItem>
            </template>
          </motion.div>

          <motion.div
            v-else-if="mobileCategory === 1"
            key="edit"
            data-test-id="mobile-toolbar-edit"
            :class="styles.mobileGroup({ class: ui?.mobileGroup })"
            :variants="slideVariants"
            initial="initial"
            animate="animate"
            exit="exit"
            :transition="itemTransition"
          >
            <ToolbarActionGroup
              :actions="editActions"
              :ui="ui"
              test-prefix="mobile-toolbar"
              @action="emit('action', $event)"
            />
          </motion.div>

          <motion.div
            v-else
            key="arrange"
            data-test-id="mobile-toolbar-arrange"
            :class="styles.mobileGroup({ class: ui?.mobileGroup })"
            :variants="slideVariants"
            initial="initial"
            animate="animate"
            exit="exit"
            :transition="itemTransition"
          >
            <ToolbarActionGroup
              :actions="arrangeActions"
              :ui="ui"
              test-prefix="mobile-toolbar"
              @action="emit('action', $event)"
            />
          </motion.div>
        </AnimatePresence>
        <!-- Inserting rather than drawing, in every category: commands such as placing an icon. -->
        <slot name="end" />
      </motion.div>
    </ToolbarRoot>

    <motion.button
      data-test-id="mobile-toolbar-next"
      :aria-label="menu.nextToolbarCategory"
      :disabled="!hasNext"
      :data-disabled="!hasNext || undefined"
      :class="navigationClass(!hasNext)"
      :animate="{ opacity: hasNext ? 1 : 0 }"
      :transition="itemTransition"
      @click="emit('next')"
    >
      <IconChevronRight :class="styles.navigationIcon({ class: ui?.navigationIcon })" />
    </motion.button>
  </div>
</template>
