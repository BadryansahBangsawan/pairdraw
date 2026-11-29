<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import type { SharedStyleKind, SceneNode } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { getSharedStyles } from '@pairdraw/scene-graph/shared-styles'
import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'
import ColorInput from '@/components/ColorPicker/ColorInput.vue'
import IconButton from '@/components/ui/button/IconButton.vue'
import AppInput from '@/components/ui/input/AppInput.vue'
import AppTextarea from '@/components/ui/input/AppTextarea.vue'

const { kind, styleId } = defineProps<{ kind: SharedStyleKind; styleId: string }>()
const emit = defineEmits<{ close: [] }>()
const store = useEditorStore()
const { panels, common } = useI18n()

const node = computed(() => {
  const style = getSharedStyles(store.graph, kind).find((entry) => entry.id === styleId)
  return style ? store.graph.getNode(style.nodeId) : undefined
})
const name = ref('')
const description = ref('')
const color = ref<Color | null>(null)
const number = ref('')

function paintField(nodeValue: SceneNode | undefined) {
  if (!nodeValue) return []
  if (kind === 'fill') return nodeValue.fills
  if (kind === 'stroke') return nodeValue.strokes
  return []
}

function reset() {
  name.value = node.value?.name ?? ''
  description.value = node.value?.symbolDescription ?? ''
  const paint = paintField(node.value).find((entry) => entry.type === 'SOLID')
  color.value = paint && 'color' in paint ? paint.color : null
  if (kind === 'effect')
    number.value = String(
      node.value?.effects[0]?.type
        ? ((node.value.effects[0] as { radius?: number }).radius ?? '')
        : ''
    )
  if (kind === 'text') number.value = String(node.value?.fontSize ?? '')
  if (kind === 'grid') number.value = String(node.value?.layoutGrids[0]?.count ?? '')
}
watch(() => [styleId, node.value?.id, node.value?.name], reset, { immediate: true })

function commitMeta() {
  if (!node.value) return
  store.updateSharedStyle(styleId, kind, {
    name: name.value,
    symbolDescription: description.value
  })
}

function commitNumber() {
  const value = Number(number.value)
  if (!node.value || number.value.trim() === '' || !Number.isFinite(value)) return
  if (kind === 'text') store.updateSharedStyle(styleId, kind, { fontSize: value })
  if (kind === 'grid') {
    const grids = [...node.value.layoutGrids]
    const first = grids[0]
    if (!first) return
    grids[0] = { ...first, count: value }
    store.updateSharedStyle(styleId, kind, { layoutGrids: grids })
  }
  if (kind === 'effect') {
    const effects = [...node.value.effects]
    const first = effects[0]
    if (!first || !('radius' in first)) return
    effects[0] = { ...first, radius: value }
    store.updateSharedStyle(styleId, kind, { effects })
  }
}

function draftColor(next: Color) {
  color.value = next
}

function commitColor() {
  if (!node.value || !color.value) return
  if (kind === 'fill') {
    const fills = [...node.value.fills]
    const index = fills.findIndex((entry) => entry.type === 'SOLID')
    const paint = fills[index]
    if (!paint || paint.type !== 'SOLID') return
    fills[index] = { ...paint, color: color.value }
    store.updateSharedStyle(styleId, 'fill', { fills })
    return
  }
  if (kind !== 'stroke') return
  const strokes = [...node.value.strokes]
  const index = strokes.findIndex((entry) => entry.type === 'SOLID')
  const paint = strokes[index]
  if (!paint || paint.type !== 'SOLID') return
  strokes[index] = { ...paint, color: color.value }
  store.updateSharedStyle(styleId, 'stroke', { strokes })
}
</script>

<template>
  <div
    :id="`style-definition-${kind}`"
    class="mt-1.5 flex flex-col gap-2 rounded-md border border-border p-2"
    data-test-id="style-definition-editor"
  >
    <div class="flex items-center justify-between gap-2">
      <span class="text-[11px] font-medium text-muted">{{ panels.editStyle }}</span>
      <IconButton :label="common.close" @click="emit('close')">
        <icon-lucide-x class="size-3.5" />
      </IconButton>
    </div>
    <p
      v-if="color || kind === 'effect' || kind === 'text' || kind === 'grid'"
      class="text-[11px] text-muted"
    >
      {{ panels.styleEditScope }}
    </p>
    <AppInput
      v-model="name"
      :label="panels.createStyleName"
      :aria-label="panels.createStyleName"
      size="sm"
      tone="panel"
      @blur="commitMeta"
      @enter="commitMeta"
    />
    <AppTextarea
      v-model="description"
      :rows="2"
      :placeholder="panels.description"
      :aria-label="panels.description"
      @blur="commitMeta"
    />
    <ColorInput
      v-if="color"
      :color="color"
      editable
      @update="draftColor"
      @open-change="(open) => !open && commitColor()"
      @focusout="commitColor"
    />
    <AppInput
      v-if="kind === 'effect' || kind === 'text' || kind === 'grid'"
      v-model="number"
      type="number"
      size="sm"
      tone="panel"
      :label="
        kind === 'text' ? panels.fontSize : kind === 'grid' ? panels.gridCount : panels.radius
      "
      :aria-label="
        kind === 'text' ? panels.fontSize : kind === 'grid' ? panels.gridCount : panels.radius
      "
      @blur="commitNumber"
      @enter="commitNumber"
    />
  </div>
</template>
