<script lang="ts">
import type { ComponentUI } from '@/components/ui/types'
import type { SwitchTheme } from '@/theme/toggle/switch'

export type AppSwitchUI = ComponentUI<SwitchTheme>

export interface AppSwitchProps {
  label: string
  size?: keyof SwitchTheme['variants']['size']
  state?: keyof SwitchTheme['variants']['state']
  disabled?: boolean
  ui?: AppSwitchUI
}
</script>

<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from 'reka-ui'
import { tv } from 'tailwind-variants'
import { computed } from 'vue'

import theme from '@/theme/toggle/switch'

const { label, size = 'sm', state = 'idle', disabled = false, ui } = defineProps<AppSwitchProps>()
const modelValue = defineModel<boolean>({ required: true })
const styles = computed(() => tv(theme)({ size, state }))
</script>

<template>
  <SwitchRoot
    v-model="modelValue"
    :aria-label="label"
    :disabled="disabled"
    v-bind="state === 'mixed' ? { 'aria-checked': 'mixed' } : {}"
    :data-mixed="state === 'mixed' || undefined"
    :class="styles.root({ class: ui?.root })"
  >
    <SwitchThumb :class="styles.thumb({ class: ui?.thumb })" />
  </SwitchRoot>
</template>
