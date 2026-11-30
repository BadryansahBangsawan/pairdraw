<script setup lang="ts">
import { computed, watch } from 'vue'

import { getNodeEditCapability } from '@pairdraw/core'
import { layerResizes, layerStrokesAndEffects } from '@pairdraw/scene-graph/generated'
import { readIcon } from '@pairdraw/scene-graph/icons'
import { isReplacedLayer } from '@pairdraw/scene-graph/instances'
import { useEditorCommands } from '@pairdraw/vue/editor/commands'
import { useInlineRename } from '@pairdraw/vue/editor/inline-rename'
import { useSelectionState } from '@pairdraw/vue/editor/selection-state'
import { useI18n } from '@pairdraw/vue/i18n'
import { useSceneComputed } from '@pairdraw/vue/internal/scene-computed'

import { useEditorStore } from '@/app/editor/active-store'
import { openVariablesDialog } from '@/app/editor/tokens/dialog'
import { openLibraryReview, useLibraryService } from '@/app/libraries'
import { COMPONENT_TYPES, sceneNodeIcon } from '@/components/icons'
import IconButton from '@/components/ui/button/IconButton.vue'
import Tip from '@/components/ui/overlay/Tip.vue'
import PanelHeader from '@/components/ui/panel/PanelHeader.vue'

import AgentNotesSection from './properties/agent-notes/AgentNotesSection.vue'
import AppearanceSection from './properties/AppearanceSection.vue'
import BrowserNodeSection from './properties/browser-node/BrowserNodeSection.vue'
import AnnotationSection from './properties/component-properties/AnnotationSection.vue'
import BehaviourPanel from './properties/component-properties/behaviour/BehaviourPanel.vue'
import ComponentDocumentationSection from './properties/component-properties/ComponentDocumentationSection.vue'
import ComponentPropertiesSection from './properties/component-properties/ComponentPropertiesSection.vue'
import ComponentPropertyListSection from './properties/component-properties/ComponentPropertyListSection.vue'
import InstanceSwapPicker from './properties/component-properties/instance-swap/InstanceSwapPicker.vue'
import { useInstanceSwap } from './properties/component-properties/instance-swap/use'
import InstanceUpdateAction from './properties/component-properties/instance-update/InstanceUpdateAction.vue'
import PropertyBindButton from './properties/component-properties/PropertyBindButton.vue'
import PropertyBoundField from './properties/component-properties/PropertyBoundField.vue'
import SlotAuthoringSection from './properties/component-properties/slot/SlotAuthoringSection.vue'
import { usePropertyBinding } from './properties/component-properties/usePropertyBinding'
import VariantAuthoringSection from './properties/component-properties/variant/VariantAuthoringSection.vue'
import ConnectorSection from './properties/connector/ConnectorSection.vue'
import ConstraintsSection from './properties/constraints/ConstraintsSection.vue'
import DesignMemorySection from './properties/design-memory/DesignMemorySection.vue'
import DesignMemorySelectionSection from './properties/design-memory/DesignMemorySelectionSection.vue'
import DocumentSection from './properties/DocumentSection.vue'
import EffectsSection from './properties/EffectsSection.vue'
import ExportSection from './properties/ExportSection.vue'
import FillSection from './properties/FillSection.vue'
import FramePresetSelect from './properties/frame-presets/FramePresetSelect.vue'
import FramePresetsSection from './properties/frame-presets/FramePresetsSection.vue'
import IconSection from './properties/IconSection.vue'
import LayerTypeMenu from './properties/LayerTypeMenu.vue'
import LayoutGridSection from './properties/layout/guides/LayoutGridSection.vue'
import LayoutSection from './properties/layout/LayoutSection.vue'
import MaskSection from './properties/MaskSection.vue'
import PageSection from './properties/PageSection.vue'
import RetainedPanel from './properties/panel/RetainedPanel.vue'
import PositionSection from './properties/PositionSection.vue'
import PrototypeSection from './properties/prototype/PrototypeSection.vue'
import ScaleSection from './properties/scale/ScaleSection.vue'
import ScriptSection from './properties/script/ScriptSection.vue'
import SelectionColorsSection from './properties/selection/SelectionColorsSection.vue'
import SelectionLayoutSection from './properties/selection/SelectionLayoutSection.vue'
import SelectionActionsControl from './properties/SelectionActionsControl.vue'
import ShapeWithTextSection from './properties/shape-with-text/ShapeWithTextSection.vue'
import StatusesSection from './properties/status/StatusesSection.vue'
import StatusSection from './properties/status/StatusSection.vue'
import StickySection from './properties/sticky/StickySection.vue'
import StrokeSection from './properties/stroke/StrokeSection.vue'
import TextContentControl from './properties/text-content/TextContentControl.vue'
import TextContentSection from './properties/text-content/TextContentSection.vue'
import TypographySection from './properties/TypographySection.vue'
import VariablesSection from './properties/VariablesSection.vue'
import VariationsSection from './properties/variations/VariationsSection.vue'

const store = useEditorStore()
const libraryService = useLibraryService()
const activeTool = computed(() => store.state.activeTool)
const { selectedNode: node, selectedCount: multiCount, canConvertToFrame } = useSelectionState()
const swapBinding = usePropertyBinding('INSTANCE_SWAP')
const swapLinked = computed(() => !!swapBinding.definition.value)
const {
  open: swapOpen,
  items: swapItems,
  current: swapCurrent,
  swap: swapInstance
} = useInstanceSwap(node, store)
// A layer pasted in place of one inside an instance can give that place back to the component.
const replacedLayer = useSceneComputed(
  () => !!node.value && isReplacedLayer(store.graph, node.value)
)
const showBooleanOperations = computed(() => multiCount.value >= 2)
const { getCommand } = useEditorCommands()
const goToMainComponent = getCommand('selection.goToMainComponent')
const detachInstance = getCommand('selection.detachInstance')
const resetInstanceOverrides = getCommand('selection.resetInstanceOverrides')
const resetLayerOverrides = getCommand('selection.resetLayerOverrides')
const pushInstanceOverrides = getCommand('selection.pushInstanceOverrides')
// ⌘R and a double-click rename the heading in place, as Figma's right panel does; the Layers view
// renames its own rows from the same request.
const rename = useInlineRename((id: string, name: string) => store.renameNode(id, name))
watch(
  () => store.state.renameNodeId,
  (id) => {
    if (!id) return
    const selected = store.graph.getNode(id)
    store.state.renameNodeId = null
    if (selected) rename.start(selected.id, selected.name)
  },
  { immediate: true }
)
function startRename() {
  const selected = node.value
  if (selected) rename.start(selected.id, selected.name)
}
const isComponentType = computed(() => {
  const type = node.value?.type
  return type ? COMPONENT_TYPES.has(type) : false
})
// A library's components are edited in the library, so Add variant, swap, and restore have
// nothing to change here.
const canEditSelected = computed(
  () => !!node.value && getNodeEditCapability(store.graph, node.value.id).editable
)
// Two or more writable sibling components can become one variant set from the header.
const canCombineSelection = useSceneComputed(() =>
  store.canCombineComponentsAsVariants(store.getSelectedNodes())
)
const selectedIcon = computed(() => (node.value ? sceneNodeIcon(node.value) : undefined))
function openSelectedInstanceReview() {
  const instance = node.value
  if (instance?.type !== 'INSTANCE' || !instance.componentId) return
  const component = store.graph.getNode(instance.componentId)
  const identity = component?.librarySource?.identity
  if (!identity) return
  openLibraryReview({
    libraryId: identity.libraryId,
    assetKey: identity.assetKey,
    instanceIds: [instance.id],
    initialInstanceId: instance.id
  })
}
const LAYOUT_GUIDE_TYPES = new Set(['FRAME', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE'])
// Figma offers layout guides while every selected layer is a frame.
const supportsLayoutGuides = useSceneComputed(() => {
  const nodes = store.getSelectedNodes()
  return nodes.length > 0 && nodes.every((selected) => LAYOUT_GUIDE_TYPES.has(selected.type))
})
// A sticky note has no strokes or effects, so a selection holding one offers neither.
const strokesAndEffects = useSceneComputed(() =>
  store.getSelectedNodes().every((selected) => layerStrokesAndEffects(selected))
)
// The Scale tool's panel replaces selection properties while it can scale the selection, as in Figma.
const showsScalePanel = useSceneComputed(
  () => activeTool.value === 'SCALE' && store.scaleSelectionBounds() !== null
)
const { panels, rename: renameMessages } = useI18n()
</script>

<template>
  <!-- Frame tool presets replace selection properties, matching Figma. -->
  <div
    v-if="activeTool === 'FRAME'"
    class="scrollbar-thin flex-1 overflow-x-hidden overflow-y-auto pb-4"
  >
    <FramePresetsSection />
  </div>

  <div
    v-else-if="showsScalePanel"
    data-test-id="design-panel-scale"
    class="scrollbar-thin flex-1 overflow-x-hidden overflow-y-auto pb-4"
  >
    <ScaleSection />
  </div>

  <!-- Multi-select summary -->
  <div
    v-else-if="multiCount > 1"
    data-test-id="design-panel-multi"
    class="scrollbar-thin flex-1 overflow-x-hidden overflow-y-auto pb-4"
  >
    <PanelHeader>
      <template #icon>
        <icon-lucide-layers-3 class="size-3.5" aria-hidden="true" />
      </template>
      <span role="heading" aria-level="2">
        {{ panels.selectedCount({ count: String(multiCount) }) }}
      </span>
      <template #actions>
        <IconButton
          v-if="canCombineSelection"
          :label="panels.combineAsVariants"
          data-test-id="combine-as-variants"
          @click="store.createComponentSetFromComponents()"
        >
          <icon-lucide-component class="size-3.5" />
        </IconButton>
        <SelectionActionsControl :show-boolean-operations="showBooleanOperations" />
      </template>
    </PanelHeader>
    <StatusSection />
    <ComponentPropertiesSection />
    <PositionSection />
    <ConstraintsSection />
    <SelectionLayoutSection />
    <AppearanceSection />
    <TypographySection />
    <FillSection />
    <template v-if="strokesAndEffects">
      <StrokeSection />
      <EffectsSection />
    </template>
    <SelectionColorsSection />
    <LayoutGridSection v-if="supportsLayoutGuides" />
    <ExportSection />
  </div>

  <!-- Single selection: retain one paused subtree while frame presets are shown. -->
  <RetainedPanel :active="activeTool !== 'FRAME' && !showsScalePanel && multiCount === 1 && !!node">
    <div
      v-if="node"
      data-test-id="design-panel-single"
      class="scrollbar-thin flex-1 overflow-x-hidden overflow-y-auto pb-4"
    >
      <PanelHeader :component="isComponentType">
        <template #icon>
          <LayerTypeMenu
            v-if="
              node.type === 'FRAME' ||
              node.type === 'GROUP' ||
              node.type === 'SECTION' ||
              (node.type === 'COMPONENT' && canConvertToFrame)
            "
            :node="node"
            :icon="selectedIcon"
          />
          <Tip v-else :label="node.type">
            <span role="img" :aria-label="node.type" class="contents">
              <component :is="selectedIcon" class="size-3.5" />
            </span>
          </Tip>
        </template>
        <span role="heading" aria-level="2" class="min-w-0" @dblclick="startRename">
          <!-- A swap linked to a property shows the property in place of the layer, as Figma does. -->
          <PropertyBoundField v-if="swapLinked" field="INSTANCE_SWAP" compact />
          <input
            v-else-if="rename.editingId.value === node.id"
            :ref="(input) => rename.focusInput(input as HTMLInputElement | null)"
            data-test-id="panel-name-input"
            :aria-label="renameMessages.layerName"
            class="w-full min-w-0 rounded border border-accent bg-input px-1 py-0 text-xs font-semibold text-surface outline-none"
            :value="node.name"
            @blur="rename.commit(node.id, $event)"
            @keydown.stop="rename.onKeydown"
          />
          <template v-else>{{ node.name }}</template>
        </span>
        <template #actions>
          <IconButton
            v-if="node.type === 'COMPONENT' || node.type === 'COMPONENT_SET'"
            :label="panels.addVariant"
            data-test-id="add-variant"
            :disabled="!canEditSelected"
            @click="store.addVariant(node.id)"
          >
            <icon-lucide-diamond-plus class="size-3.5" />
          </IconButton>
          <PropertyBindButton v-if="node.type === 'INSTANCE'" field="INSTANCE_SWAP" />
          <!-- A swap linked to a property is chosen in the heading instead. -->
          <InstanceSwapPicker
            v-if="node.type === 'INSTANCE' && !swapLinked"
            v-model:open="swapOpen"
            :items="swapItems"
            :selected="swapCurrent"
            :disabled="!canEditSelected"
            @select="swapInstance"
          />
          <IconButton
            v-if="replacedLayer"
            :label="panels.restoreComponentLayer"
            data-test-id="instance-restore-layer"
            :disabled="!canEditSelected"
            @click="store.restoreReplacedInstanceLayer(node.id)"
          >
            <icon-lucide-rotate-ccw class="size-3.5" />
          </IconButton>
          <TextContentControl v-if="node.type === 'TEXT'" :node-id="node.id" :text="node.text" />
          <InstanceUpdateAction
            v-if="node.type === 'INSTANCE'"
            :node="node"
            :editor="store"
            :service="libraryService"
            @review="openSelectedInstanceReview"
          />
          <SelectionActionsControl />
          <IconButton
            v-if="node.type !== 'INSTANCE' && resetLayerOverrides.enabled.value"
            :label="resetLayerOverrides.label"
            data-test-id="instance-reset-layer-changes"
            @click="resetLayerOverrides.run()"
          >
            <icon-lucide-rotate-ccw class="size-3.5" />
          </IconButton>
          <template v-if="node.type === 'INSTANCE'">
            <IconButton
              :label="pushInstanceOverrides.label"
              data-test-id="instance-push-to-main"
              :disabled="!pushInstanceOverrides.enabled.value"
              @click="pushInstanceOverrides.run()"
            >
              <icon-lucide-upload class="size-3.5" />
            </IconButton>
            <IconButton
              :label="resetInstanceOverrides.label"
              data-test-id="instance-reset-all-changes"
              :disabled="!resetInstanceOverrides.enabled.value"
              @click="resetInstanceOverrides.run()"
            >
              <icon-lucide-rotate-ccw class="size-3.5" />
            </IconButton>
            <IconButton
              :label="goToMainComponent.label"
              data-test-id="instance-go-to-main"
              @click="goToMainComponent.run()"
            >
              <icon-lucide-crosshair class="size-3.5" />
            </IconButton>
            <IconButton
              :label="detachInstance.label"
              data-test-id="instance-detach"
              @click="detachInstance.run()"
            >
              <icon-lucide-unlink class="size-3.5" />
            </IconButton>
          </template>
        </template>
      </PanelHeader>

      <VariationsSection />
      <TextContentSection v-if="node.type === 'TEXT'" :node-id="node.id" />
      <StatusSection />
      <ScriptSection v-if="node.type === 'SCRIPT'" :node-id="node.id" />
      <ComponentPropertiesSection v-if="node.type === 'INSTANCE'" />
      <ComponentDocumentationSection
        v-if="
          node.type === 'INSTANCE' || node.type === 'COMPONENT' || node.type === 'COMPONENT_SET'
        "
        :node-id="node.id"
      />
      <AnnotationSection :node-id="node.id" />
      <VariantAuthoringSection
        v-if="
          node.type === 'COMPONENT_SET' ||
          (node.type === 'COMPONENT' &&
            node.parentId &&
            store.graph.getNode(node.parentId)?.type === 'COMPONENT_SET')
        "
      />

      <ComponentPropertyListSection />
      <SlotAuthoringSection />
      <BehaviourPanel v-if="node.type === 'COMPONENT' || node.type === 'COMPONENT_SET'" />

      <!-- Presets size artboards; an icon is a glyph. -->
      <FramePresetSelect v-if="node.type === 'FRAME' && !readIcon(node)" />

      <IconSection />
      <StickySection />
      <ShapeWithTextSection />
      <ConnectorSection />
      <!-- A connector is placed and shaped by its ends, and styled by its line. -->
      <template v-if="node.type !== 'CONNECTOR'">
        <PositionSection />
        <ConstraintsSection />
        <!-- A sticky note's size follows its text and its scale; Figma leaves W and H read-only. -->
        <LayoutSection v-if="layerResizes(node)" />
      </template>
      <AppearanceSection />
      <template v-if="node.type !== 'CONNECTOR'">
        <MaskSection />
        <!-- A shape with text's typography is its label's, as in Figma. -->
        <TypographySection v-if="node.type === 'TEXT' || node.type === 'SHAPE_WITH_TEXT'" />
        <FillSection />
        <template v-if="strokesAndEffects">
          <StrokeSection />
          <EffectsSection />
        </template>
      </template>
      <SelectionColorsSection />
      <LayoutGridSection v-if="supportsLayoutGuides" />
      <!-- A connector is placed by its ends; it has no interactions of its own. -->
      <PrototypeSection v-if="node.type !== 'CONNECTOR'" />

      <ExportSection />
      <AgentNotesSection />
      <DesignMemorySelectionSection />
      <BrowserNodeSection />
    </div>
  </RetainedPanel>

  <div
    v-if="activeTool !== 'FRAME' && multiCount <= 1 && !node"
    data-test-id="design-panel-empty"
    class="scrollbar-thin flex-1 overflow-x-hidden overflow-y-auto pb-4"
  >
    <PageSection />
    <VariablesSection @open-dialog="openVariablesDialog(store)" />
    <StatusesSection />
    <DesignMemorySection />
    <DocumentSection />
    <ExportSection />
  </div>
</template>
