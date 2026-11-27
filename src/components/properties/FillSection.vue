<script setup lang="ts">
import type { Fill, SceneNode } from '@pairdraw/scene-graph'
import { colorToHexRaw } from '@pairdraw/scene-graph/color'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { isShaderSourcePaint, shaderOfPaint } from '@pairdraw/scene-graph/shaders'
import { useColorBindingProvider } from '@pairdraw/vue/controls/binding-provider'
import { useFillControls } from '@pairdraw/vue/controls/fill'
import { useOkHCL } from '@pairdraw/vue/controls/okhcl'
import { useI18n } from '@pairdraw/vue/i18n'
import { useSceneComputed } from '@pairdraw/vue/internal/scene-computed'
import {
  BindableValueRoot,
  type BindableValueActions
} from '@pairdraw/vue/primitives/BindableValue'

import { useEditorStore } from '@/app/editor/active-store'
import FillPicker from '@/components/fill-picker/FillPicker.vue'
import PaintField from '@/components/inputs/PaintField.vue'
import VariableBindingPicker from '@/components/properties/binding/VariableBindingPicker.vue'
import {
  commitDiscretePropertyListChange,
  useBlendModeGroups
} from '@/components/properties/blend-mode/use'
import { fillLabel } from '@/components/properties/fill-label'
import PropertyItemRow from '@/components/properties/item-list/PropertyItemRow.vue'
import {
  applyPaintMutation,
  cancelPaintMutation,
  commitPaintMutation,
  paintBindingTargets
} from '@/components/properties/paint/binding'
import { useGradientEditing } from '@/components/properties/paint/gradient-edit'
import { createFillOkhclAdapter } from '@/components/properties/paint/okhcl'
import PaintValue from '@/components/properties/paint/PaintValue.vue'
import PropertyListRoot from '@/components/properties/PropertyListRoot.vue'
import StyleNameRow from '@/components/properties/shared-style/StyleNameRow.vue'
import { useSharedStylePicker } from '@/components/properties/shared-style/useSharedStylePicker'
import { useStyleCreation } from '@/components/properties/shared-style/useStyleCreation'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelFieldGroup from '@/components/ui/panel/PanelFieldGroup.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'

const fillCtx = useFillControls()
const store = useEditorStore()
/** Every variable a shader input may follow, in the order the binding picker lists them. */
const shaderVariables = useSceneComputed(() => store.graph.getLiveVariables())
const okhcl = useOkHCL()
const gradients = useGradientEditing()

/** Opening a paint's picker shows its gradient handles on the canvas; closing commits the edit. */
function onPickerOpenChange(
  nodeIds: readonly string[],
  index: number,
  open: boolean,
  binding: BindableValueActions<Color>
) {
  gradients.setOpen(gradients.target(nodeIds, 'fills', index), open)
  if (!open) commitPaintMutation(binding)
}
const colorProvider = useColorBindingProvider()
const { panels, common } = useI18n()
const blendModeGroups = useBlendModeGroups()
const {
  visible: stylesVisible,
  hasStyle,
  value: styleValue,
  options: styleOptions,
  update: updateStyle,
  defaultName: styleDefaultName,
  create: createStyle
} = useSharedStylePicker('fill')

const {
  creating: creatingStyle,
  name: styleName,
  start: startCreateStyle,
  confirm: confirmCreateStyle,
  cancel: cancelCreateStyle
} = useStyleCreation({ defaultName: styleDefaultName, create: createStyle })

/** The shader a fill of the layer the panel shows draws, if it draws one. */
function fillShader(node: SceneNode | null, fill: Fill) {
  return node ? shaderOfPaint(node, fill) : null
}

/** What stops the shader on `fill` from compiling, when the user wrote its code. */
function fillShaderError(node: SceneNode | null, fill: Fill): string | null {
  const shader = fillShader(node, fill)
  return shader && isShaderSourcePaint(shader) ? store.shaderCodeError(shader.source) : null
}

function displayFill(fill: Fill, resolvedColor: Color | undefined): Fill {
  return fill.type === 'SOLID' && resolvedColor ? { ...fill, color: resolvedColor } : fill
}

function updatePickerFill(
  binding: BindableValueActions<Color>,
  flush: () => void,
  nextFill: Fill,
  update: (fill: Fill) => void
) {
  applyPaintMutation(binding, flush, () => update(nextFill))
}

function updateSolidColor(
  binding: BindableValueActions<Color>,
  flush: () => void,
  fill: Fill,
  color: Color,
  update: (fill: Fill) => void
) {
  if (fill.type !== 'SOLID') return
  if (applyPaintMutation(binding, flush, () => update({ ...fill, color })))
    commitPaintMutation(binding)
}
</script>

<template>
  <PropertyListRoot
    v-slot="{ items, isMixed, activeNode, selectedNodeIds, flush, actions }"
    prop-key="fills"
    :label="panels.fill"
  >
    <PanelSection :label="panels.fill" :empty="!isMixed && items.length === 0">
      <template #actions>
        <IconButton
          :label="panels.createStyle"
          data-test-id="fill-style-create"
          @click="startCreateStyle"
        >
          <icon-lucide-bookmark-plus class="size-3.5" />
        </IconButton>
        <AppSelect
          v-if="stylesVisible && !hasStyle"
          :model-value="styleValue"
          :options="styleOptions"
          @update:model-value="updateStyle"
        >
          <template #trigger>
            <IconButton :label="panels.fillStyle" data-property="fill-style"
              ><icon-lucide-layout-grid class="size-3.5"
            /></IconButton>
          </template>
        </AppSelect>
        <IconButton
          :label="panels.createStyle"
          data-test-id="fill-style-create"
          @click="startCreateStyle"
        >
          <icon-lucide-bookmark-plus class="size-3.5" />
        </IconButton>
        <IconButton :label="panels.addFill" @click="actions.add({ ...fillCtx.defaultFill })">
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
        :label="panels.fillStyle"
        data-property="fill-style"
        class="mb-1.5"
        @update:model-value="updateStyle"
      />

      <form
        v-if="creatingStyle"
        class="mb-1.5 flex items-center gap-2 rounded border border-border px-2 py-1"
        @submit.prevent="confirmCreateStyle"
      >
        <input
          ref="styleNameField"
          v-model="styleName"
          type="text"
          :aria-label="panels.createStyleName"
          :placeholder="panels.createStyleName"
          class="min-w-0 flex-1 bg-transparent text-xs text-surface outline-none placeholder:text-muted"
          data-test-id="style-create-name"
          @keydown.esc.stop="creatingStyle = false"
        />
        <button
          type="submit"
          class="shrink-0 rounded px-1.5 py-0.5 text-xs text-accent hover:bg-panel-field"
          data-test-id="style-create-confirm"
        >
          {{ panels.createStyleConfirm }}
        </button>
        <button
          type="button"
          class="shrink-0 text-xs text-muted hover:text-surface"
          @click="creatingStyle = false"
        >
          {{ common.cancel }}
        </button>
      </form>

      <p v-if="isMixed" class="text-[11px] text-muted">
        {{ panels.mixedFillsHelp }}
      </p>

      <div v-for="(fill, index) in items" :key="`${index}:${fill.visible ? 'visible' : 'hidden'}`">
        <PropertyItemRow
          class="items-start"
          prop-key="fills"
          :index="index"
          :visibility-label="panels.toggleVisibility"
          :remove-label="panels.removeFill"
        >
          <BindableValueRoot
            v-slot="binding"
            :provider="colorProvider"
            :targets="paintBindingTargets(selectedNodeIds, 'fills', index)"
            :value="fill.color"
            :batch-label="panels.changeFillColor"
          >
            <PaintField
              class="w-full flex-none"
              :opacity="fill.opacity"
              :opacity-label="panels.opacity"
              @update:opacity="actions.patch(index, { opacity: $event })"
            >
              <template #preview>
                <FillPicker
                  :fill="displayFill(fill, binding.resolvedValue)"
                  :okhcl="createFillOkhclAdapter(okhcl, activeNode, index)"
                  :shader="fillShader(activeNode, fill)"
                  :shader-code-error="fillShaderError(activeNode, fill)"
                  :shader-variables="shaderVariables"
                  :layer-size="selectedNodeIds.length === 1 ? activeNode : null"
                  :fill-index="index"
                  :keep-open="gradients.pressesHandle"
                  :active-stop="gradients.stop(gradients.target(selectedNodeIds, 'fills', index))"
                  @update:active-stop="
                    gradients.setStop(gradients.target(selectedNodeIds, 'fills', index), $event)
                  "
                  @update="
                    updatePickerFill(binding.actions, flush, $event, (next) =>
                      actions.update(index, next)
                    )
                  "
                  @update-shader="store.setShaderPaint(selectedNodeIds, 'fills', index, $event)"
                  @update-shader-source="
                    store.setShaderSource(selectedNodeIds, 'fills', index, $event)
                  "
                  @set-shader-uniform="
                    (name, value) =>
                      store.setShaderUniform(selectedNodeIds, 'fills', index, name, value)
                  "
                  @bind-shader-uniform="
                    (name, id) =>
                      store.setShaderUniformBinding(selectedNodeIds, 'fills', index, name, id)
                  "
                  @open-shader-mode="
                    store.startShaderMode({
                      nodeId: activeNode?.id,
                      image: $event
                    })
                  "
                  @open-change="onPickerOpenChange(selectedNodeIds, index, $event, binding.actions)"
                  @cancel="cancelPaintMutation(binding.actions)"
                  @commit="commitPaintMutation(binding.actions)"
                />
              </template>

              <template #value>
                <PaintValue
                  v-if="fill.type === 'SOLID'"
                  :color="fill.color"
                  :resolved-color="binding.resolvedValue"
                  :variable-name="binding.variable?.name ?? binding.bindingId"
                  :deleted="binding.variable?.deleted === true"
                  :deleted-label="
                    binding.variable?.deleted
                      ? panels.variableDeleted({ name: binding.variable.name })
                      : undefined
                  "
                  :unavailable-label="
                    binding.state === 'unresolved' ? panels.unresolvedVariable : undefined
                  "
                  :label="panels.fill"
                  @update="
                    updateSolidColor(binding.actions, flush, fill, $event, (next) =>
                      actions.update(index, next)
                    )
                  "
                />
                <span v-else class="min-w-0 flex-1 truncate font-mono text-xs text-surface">
                  {{
                    fillLabel(
                      fill,
                      undefined,
                      fillShader(activeNode, fill),
                      panels.shaderCode,
                      store.graph.documentColorSpace
                    )
                  }}
                </span>
              </template>

              <template v-if="fill.type === 'SOLID'" #binding>
                <VariableBindingPicker
                  :trigger-label="panels.applyVariable"
                  :search-placeholder="common.search"
                  :empty-label="panels.noVariablesFound"
                  :detach-label="panels.detachVariable"
                  :create-label="
                    panels.createColorVariable({
                      value: `#${colorToHexRaw(fill.color)}`
                    })
                  "
                  :create-name-placeholder="panels.variableName"
                  :create-submit-label="panels.create"
                />
              </template>
            </PaintField>
          </BindableValueRoot>

          <template #details>
            <PanelFieldGroup :label="panels.blendMode">
              <AppSelect
                :model-value="fill.blendMode ?? 'NORMAL'"
                :groups="blendModeGroups"
                :label="panels.blendMode"
                data-property="fill-blend-mode"
                @update:model-value="
                  commitDiscretePropertyListChange(flush, () =>
                    actions.patch(index, {
                      blendMode: $event as Fill['blendMode']
                    })
                  )
                "
              />
            </PanelFieldGroup>
          </template>
        </PropertyItemRow>
      </div>
    </PanelSection>
  </PropertyListRoot>
</template>
