<script setup lang="ts">
import { computed } from 'vue'

import { primaryAction } from '@pairdraw/core/prototype'
import type {
  OverflowDirection,
  PrototypeConditionalAction,
  PrototypeConditionalBlock,
  PrototypeCubicBezier,
  PrototypeEasingType,
  PrototypeNodeAction,
  PrototypeReaction,
  PrototypeSetVariableAction,
  PrototypeSetVariableModeAction,
  PrototypeSpring,
  PrototypeTransitionType,
  PrototypeTriggerType,
  ScrollBehavior
} from '@pairdraw/scene-graph'
import { DEFAULT_PROTOTYPE_EASING } from '@pairdraw/scene-graph/constants'
import { useI18n } from '@pairdraw/vue/i18n'

import { openVideoExport } from '@/app/document/export/video/open'
import { useEditorStore } from '@/app/editor/active-store'
import { actionChoice, triggerHasDelay, type ActionChoice } from '@/app/editor/prototype/reactions'
import { usePrototype } from '@/app/editor/prototype/use'
import NumberField from '@/components/inputs/NumberField.vue'
import IconButton from '@/components/ui/button/IconButton.vue'
import PanelSection from '@/components/ui/panel/PanelSection.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'

import PrototypeValueEditor from './PrototypeValueEditor.vue'

const { panels } = useI18n()
const store = useEditorStore()
const {
  reactions,
  targets,
  variantTargets,
  scrollTargets,
  inheritedCount,
  selectMain,
  scrolls,
  overflow,
  scrollNeedsClip,
  setOverflow,
  scrollPositionable,
  scrollBehavior,
  setScrollBehavior,
  play,
  add,
  remove,
  setTriggerType,
  setActionChoice,
  setDelay,
  setTarget,
  setTransition,
  setTransitionDuration,
  setTransitionEasing,
  setTransitionCurve,
  setTransitionSpring,
  variables,
  collections,
  setVariableTarget,
  setVariableValue,
  setVariableModeTarget,
  setConditionalCondition,
  setConditionalTarget,
  addConditionalBlock,
  removeConditionalBlock
} = usePrototype()

/** One row per interaction, edited in place; the panel edits its first action, as Figma does. */
const triggerOptions = computed<{ value: PrototypeTriggerType; label: string }[]>(() => [
  { value: 'ON_CLICK', label: panels.value.prototypeTriggerOnClick },
  { value: 'ON_HOVER', label: panels.value.prototypeTriggerWhileHovering },
  { value: 'ON_PRESS', label: panels.value.prototypeTriggerWhilePressing },
  { value: 'MOUSE_ENTER', label: panels.value.prototypeTriggerMouseEnter },
  { value: 'MOUSE_LEAVE', label: panels.value.prototypeTriggerMouseLeave },
  { value: 'AFTER_TIMEOUT', label: panels.value.prototypeTriggerAfterDelay }
])

const actionLabels = computed<Record<ActionChoice, string>>(() => ({
  NAVIGATE: panels.value.prototypeActionNavigate,
  OVERLAY: panels.value.prototypeActionOverlay,
  CHANGE_TO: panels.value.prototypeActionChangeTo,
  SCROLL_TO: panels.value.prototypeActionScrollTo,
  BACK: panels.value.prototypeActionBack,
  CLOSE: panels.value.prototypeActionClose,
  SET_VARIABLE: panels.value.prototypeActionSetVariable,
  SET_VARIABLE_MODE: panels.value.prototypeActionSetVariableMode,
  CONDITIONAL: panels.value.prototypeActionConditional
}))

/**
 * The actions offered for an interaction: Change to on a layer in a variant, Scroll to on a screen
 * with something to scroll to, and one read from a file so it shows.
 */
function actionOptions(reaction: PrototypeReaction): { value: ActionChoice; label: string }[] {
  const current = actionChoice(reaction)
  const choices: ActionChoice[] = [
    'NAVIGATE',
    'OVERLAY',
    'SET_VARIABLE',
    'SET_VARIABLE_MODE',
    'CONDITIONAL',
    'BACK',
    'CLOSE'
  ]
  if (scrollTargets.value.length > 0) choices.splice(2, 0, 'SCROLL_TO')
  if (variantTargets.value.length > 0) choices.splice(2, 0, 'CHANGE_TO')
  if (!choices.includes(current)) choices.splice(2, 0, current)
  return choices.map((value) => ({ value, label: actionLabels.value[value] }))
}

/**
 * What a node action can point at, and what its empty pick says: frames for a navigation or
 * overlay, variants for Change to, and layers that can scroll into view for Scroll to.
 */
function destinationOptions(reaction: PrototypeReaction) {
  const navigation = node(reaction)?.navigation
  if (navigation === 'CHANGE_TO') return variantTargets.value
  return navigation === 'SCROLL_TO' ? scrollTargets.value : frameOptions.value
}

function destinationPlaceholder(reaction: PrototypeReaction): string {
  const navigation = node(reaction)?.navigation
  if (navigation === 'CHANGE_TO') return panels.value.prototypeVariantPlaceholder
  if (navigation === 'SCROLL_TO') return panels.value.prototypeLayerPlaceholder
  return panels.value.prototypeDestinationPlaceholder
}

const overflowOptions = computed<{ value: OverflowDirection; label: string }[]>(() => [
  { value: 'NONE', label: panels.value.prototypeOverflowNone },
  { value: 'VERTICAL', label: panels.value.prototypeOverflowVertical },
  { value: 'HORIZONTAL', label: panels.value.prototypeOverflowHorizontal },
  { value: 'BOTH', label: panels.value.prototypeOverflowBoth }
])

const scrollBehaviorOptions = computed<{ value: ScrollBehavior; label: string }[]>(() => [
  { value: 'SCROLLS', label: panels.value.prototypeScrollBehaviorScrolls },
  { value: 'FIXED', label: panels.value.prototypeScrollBehaviorFixed },
  { value: 'STICKY_SCROLLS', label: panels.value.prototypeScrollBehaviorSticky }
])

const transitionOptions = computed<{ value: PrototypeTransitionType; label: string }[]>(() => [
  { value: 'INSTANT', label: panels.value.prototypeAnimationInstant },
  { value: 'DISSOLVE', label: panels.value.prototypeAnimationDissolve },
  { value: 'SMART_ANIMATE', label: panels.value.prototypeAnimationSmartAnimate }
])

const easingOptions = computed<{ value: PrototypeEasingType; label: string }[]>(() => [
  { value: 'EASE_OUT', label: panels.value.prototypeEasingEaseOut },
  { value: 'EASE_IN', label: panels.value.prototypeEasingEaseIn },
  { value: 'EASE_IN_AND_OUT', label: panels.value.prototypeEasingEaseInAndOut },
  { value: 'LINEAR', label: panels.value.prototypeEasingLinear },
  { value: 'EASE_IN_BACK', label: panels.value.prototypeEasingEaseInBack },
  { value: 'EASE_OUT_BACK', label: panels.value.prototypeEasingEaseOutBack },
  { value: 'EASE_IN_AND_OUT_BACK', label: panels.value.prototypeEasingEaseInAndOutBack },
  { value: 'GENTLE', label: panels.value.prototypeEasingGentle },
  { value: 'QUICK', label: panels.value.prototypeEasingQuick },
  { value: 'BOUNCY', label: panels.value.prototypeEasingBouncy },
  { value: 'SLOW', label: panels.value.prototypeEasingSlow },
  { value: 'CUSTOM_CUBIC_BEZIER', label: panels.value.prototypeEasingCustomBezier },
  { value: 'CUSTOM_SPRING', label: panels.value.prototypeEasingCustomSpring }
])

function curveFields(reaction: PrototypeReaction): {
  field: keyof PrototypeCubicBezier
  label: string
  value: number
  min?: number
  max?: number
}[] {
  const curve = node(reaction)?.transition.easingCurve
  if (!curve) return []
  return [
    { field: 'x1', label: 'X1', value: curve.x1, min: 0, max: 1 },
    { field: 'y1', label: 'Y1', value: curve.y1 },
    { field: 'x2', label: 'X2', value: curve.x2, min: 0, max: 1 },
    { field: 'y2', label: 'Y2', value: curve.y2 }
  ]
}

function springFields(
  reaction: PrototypeReaction
): { field: keyof PrototypeSpring; label: string; value: number; min?: number }[] {
  const spring = node(reaction)?.transition.easingSpring
  if (!spring) return []
  return [
    { field: 'mass', label: panels.value.prototypeSpringMass, value: spring.mass, min: 0.01 },
    {
      field: 'stiffness',
      label: panels.value.prototypeSpringStiffness,
      value: spring.stiffness,
      min: 0.01
    },
    {
      field: 'damping',
      label: panels.value.prototypeSpringDamping,
      value: spring.damping,
      min: 0.01
    }
  ]
}

/** Whether the interaction animates, which gives it a duration and an easing. */
function animates(reaction: PrototypeReaction): boolean {
  const type = node(reaction)?.transition.type
  return type !== undefined && type !== 'INSTANT'
}

const frameOptions = computed(() =>
  targets.value.map((frame) => ({ value: frame.id, label: frame.name }))
)

function node(reaction: PrototypeReaction): PrototypeNodeAction | null {
  const first = primaryAction(reaction)
  return first?.type === 'NODE' ? first : null
}

function variableAction(reaction: PrototypeReaction): PrototypeSetVariableAction | null {
  const first = primaryAction(reaction)
  return first?.type === 'SET_VARIABLE' ? first : null
}

function modeAction(reaction: PrototypeReaction): PrototypeSetVariableModeAction | null {
  const first = primaryAction(reaction)
  return first?.type === 'SET_VARIABLE_MODE' ? first : null
}

function conditional(reaction: PrototypeReaction): PrototypeConditionalAction | null {
  const first = primaryAction(reaction)
  return first?.type === 'CONDITIONAL' ? first : null
}

const variableOptions = computed(() =>
  variables.value.map((variable) => ({ value: variable.id, label: variable.name }))
)

const collectionOptions = computed(() =>
  collections.value.map((collection) => ({ value: collection.id, label: collection.name }))
)

function modeOptions(collectionId: string | null) {
  const collection = collections.value.find((candidate) => candidate.id === collectionId)
  return (collection?.modes ?? []).map((mode) => ({ value: mode.modeId, label: mode.name }))
}

function setCollection(reaction: PrototypeReaction, collectionId: string) {
  const collection = collections.value.find((candidate) => candidate.id === collectionId)
  setVariableModeTarget(reaction.id, collectionId, collection?.modes[0]?.modeId ?? null)
}

function blockLabel(index: number, blocks: readonly PrototypeConditionalBlock[]): string {
  if (index === blocks.length - 1) return panels.value.prototypeElse
  return index === 0 ? panels.value.prototypeIf : panels.value.prototypeElseIf
}

function blockNodeId(block: PrototypeConditionalBlock): string {
  const first = block.actions[0]
  return first?.type === 'NODE' ? (first.nodeId ?? '') : ''
}
</script>

<template>
  <PanelSection :label="panels.prototype" :empty="reactions.length === 0" class="pt-1">
    <template #actions>
      <IconButton
        v-if="targets.length > 0"
        :label="panels.prototypePlay"
        data-property="prototype-play"
        @click="play"
      >
        <icon-lucide-play class="size-3.5" />
      </IconButton>
      <IconButton
        v-if="targets.length > 0"
        :label="panels.prototypeExportVideo"
        data-property="prototype-export-video"
        @click="openVideoExport(store)"
      >
        <icon-lucide-clapperboard class="size-3.5" />
      </IconButton>
      <IconButton
        :label="panels.prototypeAddInteraction"
        data-property="prototype-add"
        @click="add"
      >
        <icon-lucide-plus class="size-3.5" />
      </IconButton>
    </template>

    <div v-if="scrolls" class="flex flex-col gap-1 pb-1.5">
      <div class="flex min-w-0 items-center gap-1.5">
        <span class="shrink-0 px-2 text-[11px] text-muted">{{ panels.prototypeOverflow }}</span>
        <AppSelect
          :model-value="overflow"
          :options="overflowOptions"
          :label="panels.prototypeOverflow"
          data-property="prototype-overflow"
          class="min-w-0 flex-1"
          @update:model-value="(value: OverflowDirection) => setOverflow(value)"
        />
      </div>
      <p v-if="scrollNeedsClip" class="px-2 text-[11px] text-muted">
        {{ panels.prototypeOverflowNeedsClip }}
      </p>
    </div>

    <div v-if="scrollPositionable" class="flex min-w-0 items-center gap-1.5 pb-1.5">
      <span class="shrink-0 px-2 text-[11px] text-muted">
        {{ panels.prototypeScrollBehavior }}
      </span>
      <AppSelect
        :model-value="scrollBehavior"
        :options="scrollBehaviorOptions"
        :label="panels.prototypeScrollBehavior"
        data-property="prototype-scroll-behavior"
        class="min-w-0 flex-1"
        @update:model-value="(value: ScrollBehavior) => setScrollBehavior(value)"
      />
    </div>

    <button
      v-if="inheritedCount > 0"
      type="button"
      class="flex min-w-0 items-center gap-1.5 rounded px-2 py-1 text-left text-[11px] text-muted hover:bg-hover hover:text-surface"
      data-property="prototype-inherited"
      @click="selectMain"
    >
      <icon-lucide-component class="size-3.5 shrink-0" />
      <span class="truncate">{{ panels.prototypeInheritedInteractions(inheritedCount) }}</span>
    </button>

    <div
      v-for="(reaction, index) in reactions"
      :key="reaction.id"
      data-property="prototype-reaction"
      :data-index="index"
      class="flex flex-col gap-1.5 border-b border-border py-1.5 last:border-b-0"
    >
      <div class="flex min-w-0 items-center gap-1.5">
        <AppSelect
          :model-value="reaction.trigger.type"
          :options="triggerOptions"
          :label="panels.prototypeTrigger"
          data-property="prototype-trigger"
          class="min-w-0 flex-1"
          @update:model-value="(type: PrototypeTriggerType) => setTriggerType(reaction.id, type)"
        />
        <NumberField
          v-if="triggerHasDelay(reaction.trigger.type)"
          :model-value="reaction.trigger.delay"
          :min="0"
          :step="0.1"
          :label="panels.prototypeDelay"
          suffix="s"
          data-property="prototype-delay"
          @commit="(delay: number) => setDelay(reaction.id, delay)"
        />
        <IconButton
          :label="panels.prototypeRemoveInteraction"
          data-property="prototype-remove"
          class="ml-auto"
          @click="remove(reaction.id)"
        >
          <icon-lucide-minus class="size-3.5" />
        </IconButton>
      </div>

      <AppSelect
        :model-value="actionChoice(reaction)"
        :options="actionOptions(reaction)"
        :label="panels.prototypeAction"
        data-property="prototype-action"
        @update:model-value="(value: ActionChoice) => setActionChoice(reaction.id, value)"
      />

      <template v-if="variableAction(reaction)">
        <AppSelect
          :model-value="variableAction(reaction)?.variableId ?? ''"
          :options="variableOptions"
          :placeholder="panels.prototypeVariablePlaceholder"
          :label="panels.prototypeVariable"
          data-property="prototype-variable"
          @update:model-value="(id: string) => setVariableTarget(reaction.id, id)"
        />
        <PrototypeValueEditor
          :model-value="variableAction(reaction)?.value ?? { kind: 'number', value: 0 }"
          :variables="variables"
          :label="panels.prototypeValue"
          @update:model-value="(value) => setVariableValue(reaction.id, value)"
        />
      </template>
      <template v-else-if="modeAction(reaction)">
        <AppSelect
          :model-value="modeAction(reaction)?.collectionId ?? ''"
          :options="collectionOptions"
          :placeholder="panels.prototypeCollectionPlaceholder"
          :label="panels.prototypeCollection"
          data-property="prototype-collection"
          @update:model-value="(id: string) => setCollection(reaction, id)"
        />
        <AppSelect
          :model-value="modeAction(reaction)?.modeId ?? ''"
          :options="modeOptions(modeAction(reaction)?.collectionId ?? null)"
          :placeholder="panels.prototypeModePlaceholder"
          :label="panels.prototypeMode"
          data-property="prototype-mode"
          @update:model-value="
            (modeId: string) =>
              setVariableModeTarget(reaction.id, modeAction(reaction)?.collectionId ?? null, modeId)
          "
        />
      </template>
      <template v-else-if="conditional(reaction)">
        <div
          v-for="(block, index) in conditional(reaction)?.blocks ?? []"
          :key="index"
          class="flex flex-col gap-1 rounded border border-border p-1.5"
          data-property="prototype-conditional-block"
        >
          <div class="flex min-w-0 items-center gap-1.5">
            <span class="shrink-0 px-1 text-[11px] text-muted">
              {{ blockLabel(index, conditional(reaction)?.blocks ?? []) }}
            </span>
            <IconButton
              v-if="index < (conditional(reaction)?.blocks.length ?? 0) - 1"
              :label="panels.prototypeRemoveCondition"
              data-property="prototype-remove-condition"
              class="ml-auto"
              @click="removeConditionalBlock(reaction.id, index)"
            >
              <icon-lucide-minus class="size-3.5" />
            </IconButton>
          </div>
          <PrototypeValueEditor
            v-if="block.condition"
            :model-value="block.condition"
            :variables="variables"
            :label="panels.prototypeCondition"
            @update:model-value="(value) => setConditionalCondition(reaction.id, index, value)"
          />
          <p v-else class="px-1 text-[11px] text-muted">{{ panels.prototypeElse }}</p>
          <AppSelect
            :model-value="blockNodeId(block)"
            :options="frameOptions"
            :placeholder="panels.prototypeDestinationPlaceholder"
            :label="panels.prototypeDestination"
            data-property="prototype-conditional-destination"
            @update:model-value="(id: string) => setConditionalTarget(reaction.id, index, id)"
          />
        </div>
        <button
          type="button"
          class="flex min-w-0 items-center gap-1.5 rounded px-2 py-1 text-left text-[11px] text-muted hover:bg-hover hover:text-surface"
          data-property="prototype-add-condition"
          @click="addConditionalBlock(reaction.id)"
        >
          <icon-lucide-plus class="size-3.5 shrink-0" />
          <span class="truncate">{{ panels.prototypeAddCondition }}</span>
        </button>
      </template>
      <template v-else-if="node(reaction)">
        <AppSelect
          :model-value="node(reaction)?.nodeId ?? ''"
          :options="destinationOptions(reaction)"
          :placeholder="destinationPlaceholder(reaction)"
          :label="panels.prototypeDestination"
          data-property="prototype-destination"
          @update:model-value="(id: string) => setTarget(reaction.id, id)"
        />
        <div class="flex min-w-0 items-center gap-1.5">
          <AppSelect
            :model-value="node(reaction)?.transition.type ?? 'INSTANT'"
            :options="transitionOptions"
            :label="panels.prototypeAnimation"
            data-property="prototype-animation"
            class="min-w-0 flex-1"
            @update:model-value="
              (type: PrototypeTransitionType) => setTransition(reaction.id, type)
            "
          />
          <NumberField
            v-if="animates(reaction)"
            :model-value="node(reaction)?.transition.duration ?? 0.3"
            :min="0"
            :step="0.1"
            :label="panels.prototypeDuration"
            suffix="s"
            data-property="prototype-duration"
            @commit="(seconds: number) => setTransitionDuration(reaction.id, seconds)"
          />
        </div>
        <AppSelect
          v-if="animates(reaction)"
          :model-value="node(reaction)?.transition.easing ?? DEFAULT_PROTOTYPE_EASING"
          :options="easingOptions"
          :label="panels.prototypeEasing"
          data-property="prototype-easing"
          @update:model-value="
            (easing: PrototypeEasingType) => setTransitionEasing(reaction.id, easing)
          "
        />
        <div
          v-if="animates(reaction) && node(reaction)?.transition.easing === 'CUSTOM_CUBIC_BEZIER'"
          class="grid grid-cols-4 gap-1"
        >
          <NumberField
            v-for="field in curveFields(reaction)"
            :key="field.field"
            :model-value="field.value"
            :step="0.01"
            :min="field.min"
            :max="field.max"
            :label="field.label"
            data-property="prototype-bezier"
            @commit="(value: number) => setTransitionCurve(reaction.id, field.field, value)"
          />
        </div>
        <div
          v-if="animates(reaction) && node(reaction)?.transition.easing === 'CUSTOM_SPRING'"
          class="grid grid-cols-3 gap-1"
        >
          <NumberField
            v-for="field in springFields(reaction)"
            :key="field.field"
            :model-value="field.value"
            :step="1"
            :min="field.min"
            :label="field.label"
            data-property="prototype-spring"
            @commit="(value: number) => setTransitionSpring(reaction.id, field.field, value)"
          />
        </div>
      </template>
    </div>

    <template #emptyAction>
      <button
        type="button"
        class="flex min-w-0 items-center gap-1.5 rounded px-2 py-1.5 text-left text-[11px] text-muted hover:bg-hover hover:text-surface"
        data-property="prototype-add"
        @click="add"
      >
        <icon-lucide-plus class="size-3.5 shrink-0" />
        <span class="truncate">{{ panels.prototypeAddInteraction }}</span>
      </button>
    </template>

    <p v-if="targets.length === 0" class="px-2 pb-1.5 text-[11px] text-muted">
      {{ panels.prototypeNoFrames }}
    </p>
  </PanelSection>
</template>
