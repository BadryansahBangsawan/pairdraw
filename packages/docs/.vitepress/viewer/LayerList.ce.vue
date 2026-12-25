<script setup lang="ts">
// oxlint-disable-next-line pairdraw/vue-component-file-pascal-case -- `.ce.vue` keeps its styles in its script (`show.ts`)
import { computed, nextTick, shallowRef, useTemplateRef, watch } from 'vue'
import IconBox from '~icons/lucide/box'
import IconCircle from '~icons/lucide/circle'
import IconComponent from '~icons/lucide/component'
import IconFrame from '~icons/lucide/frame'
import IconGroup from '~icons/lucide/group'
import IconImage from '~icons/lucide/image'
import IconSpline from '~icons/lucide/spline'
import IconSquare from '~icons/lucide/square'
import IconType from '~icons/lucide/type'

import { chainOf, rowsOf, type TreeLayer } from './layers'
import type { ViewerWords } from './words'

/** The page's layers, of which only the rows in sight exist: a file may hold thousands. */
const { tree, words } = defineProps<{ tree: readonly TreeLayer[]; words: ViewerWords }>()
const selected = defineModel<number>({ required: true })

const ROW = 46
const EXTRA = 6
const ICONS: Partial<Record<string, typeof IconBox>> = {
  FRAME: IconFrame,
  SECTION: IconFrame,
  GROUP: IconGroup,
  COMPONENT: IconComponent,
  COMPONENT_SET: IconComponent,
  INSTANCE: IconComponent,
  TEXT: IconType,
  RECTANGLE: IconSquare,
  ELLIPSE: IconCircle,
  VECTOR: IconSpline,
  LINE: IconSpline,
  IMAGE: IconImage
}

const list = useTemplateRef<HTMLDivElement>('list')
const open = shallowRef<ReadonlySet<number>>(new Set())
const top = shallowRef(0)
const height = shallowRef(600)
const rows = computed(() => rowsOf(tree, open.value))
const from = computed(() => Math.max(0, Math.floor(top.value / ROW) - EXTRA))
const seen = computed(() =>
  rows.value.slice(from.value, from.value + Math.ceil(height.value / ROW) + EXTRA * 2)
)
const active = computed(() => (selected.value >= 0 ? `layer-${selected.value}` : undefined))

function look(): void {
  if (!list.value) return
  top.value = list.value.scrollTop
  height.value = list.value.clientHeight
}

function setOpen(index: number, on: boolean): void {
  const next = new Set(open.value)
  if (on) next.add(index)
  else next.delete(index)
  open.value = next
}

const holdsLayers = (index: number): boolean => tree[index].end > index + 1

function choose(index: number): void {
  if (holdsLayers(index)) setOpen(index, selected.value !== index || !open.value.has(index))
  selected.value = index
}

function press(event: KeyboardEvent): void {
  if (event.ctrlKey || event.metaKey || event.altKey) return
  const at = rows.value.indexOf(selected.value)
  const last = rows.value.length - 1
  const step = (to: number): void => {
    selected.value = rows.value[Math.min(last, Math.max(0, to))] ?? -1
  }
  const moves: Record<string, () => void> = {
    ArrowDown: () => step(at + 1),
    ArrowUp: () => step(at === -1 ? last : at - 1),
    Home: () => step(0),
    End: () => step(last),
    ArrowRight: () => {
      if (at === -1) step(0)
      else if (holdsLayers(selected.value) && !open.value.has(selected.value))
        setOpen(selected.value, true)
      else if (holdsLayers(selected.value)) step(at + 1)
    },
    ArrowLeft: () => {
      if (open.value.has(selected.value)) setOpen(selected.value, false)
      else if (at !== -1 && tree[selected.value].parent >= 0)
        selected.value = tree[selected.value].parent
    }
  }
  const move = moves[event.key]
  if (!move) return
  event.preventDefault()
  move()
}

watch(
  () => tree,
  () => {
    open.value = new Set()
    if (list.value) list.value.scrollTop = 0
    look()
  }
)

/** A layer chosen on the page opens the way to its row and brings the row into sight. */
watch(selected, async (index) => {
  if (index < 0) return
  const way = chainOf(tree, index).slice(0, -1)
  if (way.some((step) => !open.value.has(step))) open.value = new Set([...open.value, ...way])
  await nextTick()
  const box = list.value
  const row = rows.value.indexOf(index) * ROW
  if (!box || row < 0) return
  if (row < box.scrollTop) box.scrollTop = row
  else if (row + ROW > box.scrollTop + box.clientHeight)
    box.scrollTop = row + ROW - box.clientHeight
  look()
})
</script>

<template>
  <div
    ref="list"
    class="layers"
    role="tree"
    tabindex="0"
    :aria-label="words.layers"
    :aria-activedescendant="active"
    @scroll.passive="look"
    @keydown="press"
    @vue:mounted="look"
  >
    <div class="all" :style="{ height: `${rows.length * ROW}px` }">
      <div
        v-for="(index, place) in seen"
        :id="`layer-${index}`"
        :key="tree[index].id"
        class="row"
        role="treeitem"
        :aria-level="tree[index].depth + 1"
        :aria-posinset="tree[index].position"
        :aria-setsize="tree[index].siblings"
        :aria-selected="index === selected"
        :aria-expanded="tree[index].end > index + 1 ? open.has(index) : undefined"
        :data-hidden="tree[index].shown ? undefined : ''"
        :style="{
          top: `${(from + place) * ROW}px`,
          paddingLeft: `${12 + Math.min(tree[index].depth, 6) * 18}px`
        }"
        @click="choose(index)"
      >
        <component :is="ICONS[tree[index].kind] ?? IconBox" />
        <span>{{ tree[index].name || words.noName }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.layers {
  position: relative;
  flex: 1;
  overflow-y: auto;
  min-height: 0;
  border-radius: 14px;
  scrollbar-width: thin;
}

.all {
  position: relative;
}

.row {
  position: absolute;
  right: 0;
  left: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  box-sizing: border-box;
  border-radius: 14px;
  padding-right: 12px;
  height: 42px;
  font-size: 15px;
  font-weight: 500;
  cursor: pointer;
}

.row:hover {
  background: var(--pd-inset);
}

.row[aria-selected='true'] {
  background: #e4e3db;
  font-weight: 600;
}

.row[data-hidden] {
  color: var(--pd-text-2);
  font-style: italic;
}

.row svg {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--pd-text-2);
}

.row span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
