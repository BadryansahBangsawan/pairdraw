<script setup lang="ts">
import { ref } from 'vue'

import type { Effect, Fill, ShadowEffect, ShaderEffect } from '@pairdraw/scene-graph'
import { colorToHexRaw } from '@pairdraw/scene-graph/color'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { useColorBindingProvider } from '@pairdraw/vue/controls/binding-provider'
import { useEffectsControls } from '@pairdraw/vue/controls/effects'
import { effectBindingPath } from '@pairdraw/vue/controls/number-variable-binding'
import { useI18n } from '@pairdraw/vue/i18n'
import { useSceneComputed } from '@pairdraw/vue/internal/scene-computed'
import {
  BindableValueRoot,
  type BindableValueActions
} from '@pairdraw/vue/primitives/BindableValue'

import { useEditorStore } from '@/app/editor/active-store'
import { EFFECT_OVERRIDE_FIELDS } from '@/app/editor/overrides/field-groups'
import ColorInput from '@/components/ColorPicker/ColorInput.vue'
import NumberField from '@/components/inputs/NumberField.vue'
import VariableBindingPicker from '@/components/properties/binding/VariableBindingPicker.vue'
import {
  commitDiscretePropertyListChange,
  useBlendModeGroups
} from '@/components/properties/blend-mode/use'
import NoiseSettings from '@/components/properties/effects/NoiseSettings.vue'
import TextureSettings from '@/components/properties/effects/TextureSettings.vue'
import PropertyItemRow from '@/components/properties/item-list/PropertyItemRow.vue'
import OverriddenMarker from '@/components/properties/OverriddenMarker.vue'
import PropertyListRoot from '@/components/properties/PropertyListRoot.vue'
import ShaderEffectEditor from '@/components/properties/shader-effect/ShaderEffectEditor.vue'
import StyleNameRow from '@/components/properties/shared-style/StyleNameRow.vue'
import { useSharedStylePicker } from '@/components/properties/shared-style/useSharedStylePicker'
import { useStyleCreation } from '@/components/properties/shared-style/useStyleCreation'
import VariableNumberField from '@/components/properties/VariableNumberField.vue'
import IconButton from '@/components/ui/button/IconButton.vue'
import Tip from '@/components/ui/overlay/Tip.vue'
import FillSwatch from '@/components/ui/paint/FillSwatch.vue'
import PanelFieldGroup from '@/components/ui/panel/PanelFieldGroup.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'

const effectsCtx = useEffectsControls()
const colorProvider = useColorBindingProvider()

/** Every selected layer's shadow colour, for the same bind affordance a fill swatch has. */
function shadowColorTargets(nodeIds: readonly string[], index: number) {
  return nodeIds.map((nodeId) => ({ nodeId, path: `effects/${index}/color` }))
}

function updateShadowColor(
  binding: BindableValueActions<Color>,
  patch: (index: number, changes: Partial<Effect>) => void,
  index: number,
  color: Color
) {
  if (!binding.beginMutation('edit')) return
  effectsCtx.updateColor(patch, index, color)
  binding.commitMutation()
}
const { panels, common } = useI18n()
const blendModeGroups = useBlendModeGroups()
const store = useEditorStore()
/** The variables a shader effect's inputs may follow. */
const shaderVariables = useSceneComputed(() => store.graph.getLiveVariables())
const {
  visible: stylesVisible,
  hasStyle,
  value: styleValue,
  options: styleOptions,
  update: updateStyle,
  defaultName: styleDefaultName,
  create: createStyle,
  canCreate: canCreateStyle
} = useSharedStylePicker('effect')

const {
  creating: creatingStyle,
  name: styleName,
  start: startCreateStyle,
  confirm: confirmCreateStyle,
  cancel: cancelCreateStyle
} = useStyleCreation({
  defaultName: styleDefaultName,
  create: createStyle,
  returnFocus: () => createButton.value?.focus()
})

const createButton = ref<InstanceType<typeof IconButton> | null>(null)

function effectPreview(effect: ShadowEffect): Fill {
  return {
    type: 'SOLID',
    color: effect.color,
    opacity: 1,
    visible: effect.visible
  }
}
</script>

<template>
  <PropertyListRoot
    v-slot="{ items, isMixed, activeNode, selectedNodeIds, flush, actions }"
    prop-key="effects"
    :label="panels.effects"
  >
    <PanelSection :label="panels.effects" :empty="!isMixed && items.length === 0">
      <template #actions>
        <OverriddenMarker :node-id="activeNode?.id" :fields="EFFECT_OVERRIDE_FIELDS" />
        <AppSelect
          v-if="stylesVisible && !hasStyle"
          :model-value="styleValue"
          :options="styleOptions"
          @update:model-value="updateStyle"
        >
          <template #trigger
            ><IconButton :label="panels.effectStyle" data-property="effect-style"
              ><icon-lucide-layout-grid class="size-3.5" /></IconButton
          ></template>
        </AppSelect>
        <IconButton
          ref="createButton"
          :label="panels.createStyle"
          data-test-id="effect-style-create"
          :disabled="!canCreateStyle"
          @click="startCreateStyle"
        >
          <icon-lucide-bookmark-plus class="size-3.5" />
        </IconButton>
        <IconButton
          :label="panels.addEffect"
          @click="actions.add(effectsCtx.createDefaultEffect())"
        >
          <icon-lucide-plus class="size-3.5" />
        </IconButton>
        <StyleNameRow
          v-if="creatingStyle"
          v-model="styleName"
          :label="panels.createStyleName"
          :placeholder="panels.createStyleName"
          :confirm-label="panels.createStyleConfirm"
          :cancel-label="common.cancel"
          class="w-56"
          @confirm="confirmCreateStyle"
          @cancel="cancelCreateStyle"
        />
      </template>

      <AppSelect
        v-if="stylesVisible && hasStyle"
        :model-value="styleValue"
        :options="styleOptions"
        :label="panels.effectStyle"
        data-property="effect-style"
        class="mb-1.5"
        @update:model-value="updateStyle"
      />

      <p v-if="isMixed" class="text-[11px] text-muted">{{ panels.mixedEffectsHelp }}</p>

      <div
        v-for="(effect, index) in items"
        :key="`${index}:${effect.visible ? 'visible' : 'hidden'}`"
        :data-effect-index="index"
        data-effect-group
      >
        <PropertyItemRow
          prop-key="effects"
          :index="index"
          :visibility-label="panels.toggleVisibility"
          :remove-label="panels.removeEffect"
          class="items-start"
          @remove="effectsCtx.adjustExpandedAfterRemove(index)"
        >
          <div class="flex min-w-0 flex-1 flex-col">
            <div class="flex min-w-0 items-center gap-1.5">
              <Tip
                :label="
                  effectsCtx.expandedIndex.value === index
                    ? panels.collapseEffectSettings
                    : panels.expandEffectSettings
                "
              >
                <button
                  type="button"
                  :aria-expanded="effectsCtx.expandedIndex.value === index"
                  :aria-label="
                    effectsCtx.expandedIndex.value === index
                      ? panels.collapseEffectSettings
                      : panels.expandEffectSettings
                  "
                  data-property="effect-expand"
                  class="flex size-5 shrink-0 cursor-pointer items-center justify-center overflow-hidden rounded border border-border bg-input p-0"
                  @click="effectsCtx.toggleExpand(index)"
                >
                  <FillSwatch
                    v-if="effectsCtx.isShadowEffect(effect)"
                    :fill="effectPreview(effect)"
                    class="size-full border-0"
                  />
                  <icon-lucide-blend v-else class="size-3 text-muted" />
                </button>
              </Tip>

              <AppSelect
                class="min-w-0 flex-1"
                :model-value="effect.type"
                :options="effectsCtx.effectOptions"
                :label="panels.effects"
                data-property="effect-type"
                @update:model-value="
                  effectsCtx.updateType(actions.patch, activeNode, index, $event as Effect['type'])
                "
              />
            </div>
          </div>
        </PropertyItemRow>

        <div
          v-if="effectsCtx.expandedIndex.value === index"
          class="flex flex-col gap-1.5 py-2"
          data-slot="effect-settings"
        >
          <PanelFieldGroup :label="panels.blendMode">
            <AppSelect
              :model-value="effect.blendMode ?? 'NORMAL'"
              :groups="blendModeGroups"
              :label="panels.blendMode"
              data-property="effect-blend-mode"
              @update:model-value="
                commitDiscretePropertyListChange(flush, () =>
                  actions.patch(index, { blendMode: $event as Effect['blendMode'] })
                )
              "
            />
          </PanelFieldGroup>
          <ShaderEffectEditor
            v-if="effect.type === 'SHADER'"
            :effect="effect"
            :variables="shaderVariables"
            :code-error="store.shaderCodeError(effect.source)"
            @patch="
              (changes: Partial<ShaderEffect>) =>
                commitDiscretePropertyListChange(flush, () => actions.patch(index, changes))
            "
          />
          <NoiseSettings
            v-else-if="effect.type === 'NOISE'"
            :effect="effect"
            @scrub="effectsCtx.scrubEffect(index, $event)"
            @commit="effectsCtx.commitEffect(index, $event)"
          />
          <TextureSettings
            v-else-if="effect.type === 'TEXTURE'"
            :effect="effect"
            @scrub="effectsCtx.scrubEffect(index, $event)"
            @commit="effectsCtx.commitEffect(index, $event)"
          />
          <template v-else-if="effect.type === 'DROP_SHADOW' || effect.type === 'INNER_SHADOW'">
            <div class="flex items-center gap-1.5">
              <Tip :label="panels.xAxis">
                <VariableNumberField
                  icon="X"
                  :model-value="effect.offset.x"
                  :node-id="activeNode.id"
                  v-if="activeNode"
                  :binding-path="effectBindingPath(index, 'offsetX')"
                  data-property="effect-offset-x"
                  @update:model-value="
                    effectsCtx.scrubEffect(index, {
                      offset: { ...effect.offset, x: $event }
                    })
                  "
                  @commit="
                    effectsCtx.commitEffect(index, {
                      offset: { ...effect.offset, x: $event }
                    })
                  "
                />
              </Tip>
              <Tip :label="panels.yAxis">
                <VariableNumberField
                  icon="Y"
                  :model-value="effect.offset.y"
                  :node-id="activeNode.id"
                  v-if="activeNode"
                  :binding-path="effectBindingPath(index, 'offsetY')"
                  data-property="effect-offset-y"
                  @update:model-value="
                    effectsCtx.scrubEffect(index, {
                      offset: { ...effect.offset, y: $event }
                    })
                  "
                  @commit="
                    effectsCtx.commitEffect(index, {
                      offset: { ...effect.offset, y: $event }
                    })
                  "
                />
              </Tip>
            </div>

            <div class="flex items-center gap-1.5">
              <Tip :label="panels.radius">
                <VariableNumberField
                  icon="B"
                  :model-value="effect.radius"
                  :min="0"
                  :node-id="activeNode.id"
                  v-if="activeNode"
                  :binding-path="effectBindingPath(index, 'radius')"
                  data-property="effect-radius"
                  @update:model-value="effectsCtx.scrubEffect(index, { radius: $event })"
                  @commit="effectsCtx.commitEffect(index, { radius: $event })"
                />
              </Tip>
              <Tip :label="panels.spread">
                <VariableNumberField
                  icon="S"
                  :model-value="effect.spread"
                  :node-id="activeNode.id"
                  v-if="activeNode"
                  :binding-path="effectBindingPath(index, 'spread')"
                  data-property="effect-spread"
                  @update:model-value="effectsCtx.scrubEffect(index, { spread: $event })"
                  @commit="effectsCtx.commitEffect(index, { spread: $event })"
                />
              </Tip>
            </div>

            <div class="flex items-center gap-1.5">
              <BindableValueRoot
                v-slot="shadowBinding"
                class="min-w-0 flex-1"
                :provider="colorProvider"
                :targets="shadowColorTargets(selectedNodeIds, index)"
                :value="effect.color"
                :batch-label="panels.changeShadowColor"
              >
                <div class="flex min-w-0 flex-1 items-center gap-1">
                  <ColorInput
                    class="min-w-0 flex-1"
                    :color="shadowBinding.resolvedValue ?? effect.color"
                    editable
                    @update="updateShadowColor(shadowBinding.actions, actions.patch, index, $event)"
                  />
                  <VariableBindingPicker
                    :trigger-label="panels.applyVariable"
                    :search-placeholder="common.search"
                    :empty-label="panels.noVariablesFound"
                    :detach-label="panels.detachVariable"
                    :create-label="
                      panels.createColorVariable({ value: `#${colorToHexRaw(effect.color)}` })
                    "
                    :create-name-placeholder="panels.variableName"
                    :create-submit-label="panels.create"
                  />
                </div>
              </BindableValueRoot>
              <Tip :label="panels.opacity">
                <NumberField
                  class="w-14"
                  suffix="%"
                  :model-value="Math.round(effect.color.a * 100)"
                  :min="0"
                  :max="100"
                  data-property="effect-opacity"
                  @update:model-value="
                    effectsCtx.scrubEffect(index, {
                      color: { ...effect.color, a: Math.max(0, Math.min(1, $event / 100)) }
                    })
                  "
                  @commit="
                    effectsCtx.commitEffect(index, {
                      color: { ...effect.color, a: Math.max(0, Math.min(1, $event / 100)) }
                    })
                  "
                />
              </Tip>
            </div>
          </template>

          <NumberField
            v-else
            class="w-24 flex-none"
            icon="B"
            :model-value="effect.radius"
            :min="0"
            data-property="effect-radius"
            @update:model-value="effectsCtx.scrubEffect(index, { radius: $event })"
            @commit="effectsCtx.commitEffect(index, { radius: $event })"
          />
        </div>
      </div>
    </PanelSection>
  </PropertyListRoot>
</template>
