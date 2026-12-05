<script setup lang="ts">
import { tv } from 'tailwind-variants'
import { onMounted, onUpdated, ref, useId, useTemplateRef } from 'vue'

import theme from '@/theme/settings/layout'

import SettingsResetButton from './SettingsResetButton.vue'

const LABELABLE_SELECTOR = 'button, input:not([type="hidden"]), select, textarea'

/**
 * One line of a `SettingsGroup`: a label, an optional description, and its control on the right.
 * As a `label`, clicking the text works the control, as a switch row does. A `modified` row offers
 * Reset to default before its control, emitting `reset`.
 */
const {
  label,
  description,
  as = 'div',
  modified = false
} = defineProps<{
  label?: string
  description?: string
  as?: 'div' | 'label'
  /** The setting differs from its default. */
  modified?: boolean
}>()
const emit = defineEmits<{ reset: [] }>()
const styles = tv(theme)()
const fallbackId = useId()
const controlId = ref<string | undefined>(undefined)
const controlHost = useTemplateRef<HTMLElement>('controlHost')

function syncControlId() {
  if (as !== 'label') {
    controlId.value = undefined
    return
  }
  const target = controlHost.value?.querySelector<HTMLElement>(LABELABLE_SELECTOR)
  if (!target) {
    controlId.value = undefined
    return
  }
  if (!target.id) target.id = fallbackId
  controlId.value = target.id
}

onMounted(syncControlId)
onUpdated(syncControlId)
</script>

<template>
  <div :class="styles.row()" data-slot="settings-row">
    <component
      :is="as === 'label' ? 'label' : 'span'"
      :for="as === 'label' ? controlId : undefined"
      :class="styles.rowText()"
    >
      <span :class="styles.rowLabel()"
        ><slot name="label">{{ label }}</slot></span
      >
      <span v-if="description" :class="styles.rowDescription()">{{ description }}</span>
      <slot name="description" />
    </component>
    <span :class="styles.rowControl()">
      <SettingsResetButton v-if="modified" @reset="emit('reset')" />
      <span v-if="as === 'label'" ref="controlHost" class="contents"><slot /></span>
      <slot v-else />
    </span>
  </div>
</template>
