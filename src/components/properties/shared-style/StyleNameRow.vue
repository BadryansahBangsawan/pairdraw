<script setup lang="ts">
import { onMounted, ref } from 'vue'

defineProps<{ label: string; placeholder: string; confirmLabel: string; cancelLabel: string }>()
const name = defineModel<string>({ required: true })
const emit = defineEmits<{ confirm: []; cancel: [] }>()
const field = ref<HTMLInputElement | null>(null)

onMounted(() => field.value?.select())
</script>

<template>
  <form
    class="mb-1.5 flex items-center gap-2 rounded border border-border px-2 py-1"
    @submit.prevent="emit('confirm')"
  >
    <input
      ref="field"
      v-model="name"
      type="text"
      :aria-label="label"
      :placeholder="placeholder"
      class="min-w-0 flex-1 bg-transparent text-xs text-surface outline-none placeholder:text-muted"
      data-test-id="style-create-name"
      @keydown.esc.stop="emit('cancel')"
    />
    <button
      type="submit"
      class="shrink-0 rounded px-1.5 py-0.5 text-xs text-accent hover:bg-panel-field"
      data-test-id="style-create-confirm"
    >
      {{ confirmLabel }}
    </button>
    <button
      type="button"
      class="shrink-0 text-xs text-muted hover:text-surface"
      data-test-id="style-create-cancel"
      @click="emit('cancel')"
    >
      {{ cancelLabel }}
    </button>
  </form>
</template>
