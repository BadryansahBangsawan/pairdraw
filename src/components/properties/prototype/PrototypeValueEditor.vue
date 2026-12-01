<script setup lang="ts">
import { computed } from 'vue'

import type { PrototypeVariableValue } from '@pairdraw/scene-graph'
import { BLACK } from '@pairdraw/scene-graph/constants'
import { useI18n } from '@pairdraw/vue/i18n'

import NumberField from '@/components/inputs/NumberField.vue'
import AppInput from '@/components/ui/input/AppInput.vue'
import AppSelect from '@/components/ui/select/AppSelect.vue'

const { panels } = useI18n()

const {
  modelValue,
  variables,
  label = '',
  depth = 0
} = defineProps<{
  modelValue: PrototypeVariableValue
  variables: readonly { id: string; name: string }[]
  label?: string
  /** How deep an expression this editor is inside; nested expressions stop at two. */
  depth?: number
}>()

const emit = defineEmits<{ 'update:modelValue': [value: PrototypeVariableValue] }>()

defineOptions({ name: 'PrototypeValueEditor' })

type ValueKind = PrototypeVariableValue['kind']

const colorChannels = ['r', 'g', 'b', 'a'] as const

const kinds = computed<{ value: ValueKind; label: string }[]>(() => {
  const options: { value: ValueKind; label: string }[] = [
    { value: 'number', label: panels.value.prototypeValueNumber },
    { value: 'string', label: panels.value.prototypeValueText },
    { value: 'boolean', label: panels.value.prototypeValueBoolean },
    { value: 'alias', label: panels.value.prototypeValueVariable },
    { value: 'color', label: panels.value.prototypeValueColor }
  ]
  // The model round-trips expressions from a file; only this editor stops nesting.
  if (depth < 2 || modelValue.kind === 'expression')
    options.push({ value: 'expression', label: panels.value.prototypeValueExpression })
  return options
})

/** What each expression function takes: its arity, and the defaults a new one starts with. */
const EXPRESSION_ARITY: Record<string, number> = {
  ADDITION: 2,
  SUBTRACTION: 2,
  MULTIPLY: 2,
  DIVIDE: 2,
  EQUALS: 2,
  NOT_EQUAL: 2,
  LESS_THAN: 2,
  LESS_THAN_OR_EQUAL: 2,
  GREATER_THAN: 2,
  GREATER_THAN_OR_EQUAL: 2,
  AND: 2,
  OR: 2,
  NOT: 1,
  NEGATE: 1,
  STRINGIFY: 1,
  IS_TRUTHY: 1,
  TERNARY: 3,
  COMPOSE_COLOR: 2
}

const functions = Object.keys(EXPRESSION_ARITY)

/** The operations offered, keeping one an imported file names that this build cannot compute. */
const functionOptions = computed(() => {
  const options = functions.map((fn) => ({ value: fn, label: fn }))
  if (modelValue.kind !== 'expression') return options
  const current = String(modelValue.fn)
  return functions.includes(current) ? options : [{ value: current, label: current }, ...options]
})

function defaultOperand(): PrototypeVariableValue {
  return { kind: 'number', value: 0 }
}

function newValue(kind: ValueKind): PrototypeVariableValue {
  if (kind === 'boolean') return { kind, value: false }
  if (kind === 'string') return { kind, value: '' }
  if (kind === 'color') return { kind, value: BLACK }
  if (kind === 'alias') return { kind, variableId: variables[0]?.id ?? '' }
  if (kind === 'expression')
    return { kind, fn: 'ADDITION', args: [defaultOperand(), defaultOperand()] }
  return { kind: 'number', value: 0 }
}

function setKind(kind: string): void {
  if (kind === modelValue.kind) return
  emit('update:modelValue', newValue(kind as ValueKind))
}

const aliasOptions = computed(() =>
  variables.map((variable) => ({ value: variable.id, label: variable.name }))
)

const booleanOptions = computed(() => [
  { value: 'true', label: panels.value.prototypeValueTrue },
  { value: 'false', label: panels.value.prototypeValueFalse }
])

function setFunction(fn: string): void {
  if (modelValue.kind !== 'expression' || modelValue.fn === fn) return
  const arity = EXPRESSION_ARITY[fn] ?? 2
  const args = Array.from({ length: arity }, defaultOperand)
  emit('update:modelValue', { kind: 'expression', fn, args })
}

function setArgument(index: number, value: PrototypeVariableValue): void {
  if (modelValue.kind !== 'expression') return
  const args = modelValue.args.map((argument, at) => (at === index ? value : argument))
  emit('update:modelValue', { kind: 'expression', fn: modelValue.fn, args })
}

function setColor(channel: 'r' | 'g' | 'b' | 'a', value: number): void {
  if (modelValue.kind !== 'color') return
  emit('update:modelValue', {
    kind: 'color',
    value: { ...modelValue.value, [channel]: value }
  })
}
</script>

<template>
  <div class="flex min-w-0 flex-col gap-1" data-property="prototype-value">
    <AppSelect
      :model-value="modelValue.kind"
      :options="kinds"
      :label="label || panels.prototypeValue"
      :size="'xs'"
      data-property="prototype-value-kind"
      @update:model-value="setKind"
    />
    <NumberField
      v-if="modelValue.kind === 'number'"
      :model-value="modelValue.value"
      :step="1"
      :label="panels.prototypeValueNumber"
      data-property="prototype-value-number"
      @commit="(value: number) => emit('update:modelValue', { kind: 'number', value })"
    />
    <AppInput
      v-else-if="modelValue.kind === 'string'"
      :model-value="modelValue.value"
      :aria-label="panels.prototypeValueText"
      :placeholder="panels.prototypeValueText"
      data-property="prototype-value-text"
      @update:model-value="
        (value: string | number) =>
          emit('update:modelValue', { kind: 'string', value: String(value) })
      "
    />
    <AppSelect
      v-else-if="modelValue.kind === 'boolean'"
      :model-value="String(modelValue.value)"
      :options="booleanOptions"
      :label="panels.prototypeValueBoolean"
      data-property="prototype-value-boolean"
      @update:model-value="
        (value: string) => emit('update:modelValue', { kind: 'boolean', value: value === 'true' })
      "
    />
    <AppSelect
      v-else-if="modelValue.kind === 'alias'"
      :model-value="modelValue.variableId"
      :options="aliasOptions"
      :label="panels.prototypeValueVariable"
      :placeholder="panels.prototypeVariablePlaceholder"
      data-property="prototype-value-alias"
      @update:model-value="
        (value: string) => emit('update:modelValue', { kind: 'alias', variableId: value })
      "
    />
    <div v-else-if="modelValue.kind === 'color'" class="grid grid-cols-4 gap-1">
      <NumberField
        v-for="channel in colorChannels"
        :key="channel"
        :model-value="modelValue.value[channel] ?? 1"
        :min="0"
        :max="1"
        :step="0.01"
        :label="channel.toUpperCase()"
        data-property="prototype-value-color"
        @commit="(value: number) => setColor(channel, value)"
      />
    </div>
    <template v-else-if="modelValue.kind === 'expression'">
      <AppSelect
        :model-value="String(modelValue.fn)"
        :options="functionOptions"
        :label="panels.prototypeExpressionFunction"
        data-property="prototype-expression-function"
        @update:model-value="setFunction"
      />
      <PrototypeValueEditor
        v-for="(argument, index) in modelValue.args"
        :key="index"
        :model-value="argument"
        :variables="variables"
        :depth="depth + 1"
        data-property="prototype-expression-argument"
        @update:model-value="(value) => setArgument(index, value)"
      />
    </template>
  </div>
</template>
