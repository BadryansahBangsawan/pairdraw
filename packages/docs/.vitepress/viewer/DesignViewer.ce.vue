<script setup lang="ts">
// oxlint-disable-next-line pairdraw/vue-component-file-pascal-case -- `.ce.vue` keeps its styles in its script (`show.ts`)
import { computed, onMounted, onUnmounted, shallowRef, useTemplateRef, watch } from 'vue'
import IconArrowLeft from '~icons/lucide/arrow-left'
import IconPenTool from '~icons/lucide/pen-tool'
import IconShapes from '~icons/lucide/shapes'
import IconType from '~icons/lucide/type'
import IconWifiOff from '~icons/lucide/wifi-off'

import { around, type Box } from './camera'
import DetailsPanel from './DetailsPanel.ce.vue'
import { kindOf, sizeName, READABLE, type FileKind, type Refusal } from './kind'
import LayerList from './LayerList.ce.vue'
import { boxOf, treeOf, type TreeLayer } from './layers'
import PageCanvas, { type DrawnPart } from './PageCanvas.ce.vue'
import { savePNG, sizeOf } from './picture'
import { FileReaderClient, readerCode, TooHeavyError, type Details } from './reader'
import RefusalStage from './RefusalStage.ce.vue'
import { viewerWords } from './words'

/** A file opened in the tab, to look at. `show.ts` puts it over the page. */
const { file, language, appURL } = defineProps<{ file: File; language: string; appURL: string }>()
const emit = defineEmits<{
  close: []
  tone: ['light' | 'dark']
  settled: [opened: boolean]
  lost: []
}>()

const words = viewerWords(language)
const current = shallowRef(file)
const refusal = shallowRef<Refusal | null>(null)
const pages = shallowRef<readonly { id: string; name: string }[]>([])
const page = shallowRef('')
const tree = shallowRef<readonly TreeLayer[]>([])
const parts = shallowRef<readonly DrawnPart[]>([])
const missing = shallowRef<readonly string[]>([])
const whole = shallowRef<Box | null>(null)
const selected = shallowRef(-1)
const details = shallowRef<Details | null>(null)
const canvas = useTemplateRef<InstanceType<typeof PageCanvas>>('canvas')
const picker = useTemplateRef<HTMLInputElement>('picker')
const back = useTemplateRef<HTMLButtonElement>('back')
const title = computed(() => words.counts(pages.value.length, tree.value.length))

let reader: FileReaderClient | null = null
let kind: FileKind = 'fig'
/** Counts what was asked for, so an answer to an older question is dropped. */
let turn = 0

function clear(): void {
  for (const part of parts.value) URL.revokeObjectURL(part.url)
  parts.value = []
  tree.value = []
  missing.value = []
  whole.value = null
  selected.value = -1
}

function refuse(why: Refusal): void {
  reader?.close()
  reader = null
  clear()
  pages.value = []
  refusal.value = why
  emit('tone', 'dark')
  emit('settled', false)
}

/** Refuses the file that is open for an error its reader gave. */
function fail(error: unknown): void {
  refuse(
    error instanceof TooHeavyError
      ? { reason: 'heavy', size: sizeName(current.value.size) }
      : { reason: 'torn' }
  )
}

async function open(next: File): Promise<void> {
  const now = ++turn
  current.value = next
  refusal.value = null
  clear()
  pages.value = []
  emit('tone', 'light')
  const found = kindOf(next.name, next.size)
  if (typeof found !== 'string') {
    refuse(found)
    return
  }
  kind = found
  try {
    if (kind === 'png') await openPicture(next, now)
    else await openDesign(next, now)
  } catch (error) {
    // A newer file has taken this one's place when `current` is another.
    if (current.value === next) fail(error)
  }
}

async function openPicture(next: File, now: number): Promise<void> {
  const url = URL.createObjectURL(next)
  const size = await sizeOf(url)
  if (now !== turn) {
    URL.revokeObjectURL(url)
    return
  }
  const box = { x: 0, y: 0, ...size }
  pages.value = [{ id: 'picture', name: next.name }]
  tree.value = treeOf([
    {
      id: 'picture',
      name: next.name,
      kind: 'IMAGE',
      depth: 0,
      hidden: false,
      ...size,
      at: [1, 0, 0, 1, 0, 0]
    }
  ])
  parts.value = [{ id: 'picture', url, ...box }]
  whole.value = box
  emit('settled', true)
}

async function openDesign(next: File, now: number): Promise<void> {
  reader?.close()
  reader = null
  // The reader's own code is here before the file is touched; after this line nothing is loaded.
  const code = await readerCode().catch(() => null)
  if (now !== turn) return
  if (!code) {
    emit('lost')
    return
  }
  const mine = new FileReaderClient(code)
  reader = mine
  const bytes = new Uint8Array(await next.arrayBuffer())
  const found = await mine.open(kind, bytes)
  if (now !== turn) return
  if (found.length === 0) throw new Error('A file without pages')
  pages.value = found
  await openPage(found[0].id)
  emit('settled', true)
}

async function openPage(id: string): Promise<void> {
  const from = reader
  if (!from) return
  const now = ++turn
  clear()
  page.value = id
  const answer = await from.page(id)
  if (now !== turn) return
  const layers = treeOf(answer.layers)
  tree.value = layers
  missing.value = answer.missing
  const shown = layers.filter((layer) => layer.parent < 0 && layer.shown)
  whole.value = around(shown.map(boxOf)) ?? { x: 0, y: 0, w: 1, h: 1 }
  // The layers are here to look through while the pictures come one by one.
  drawAll(from, shown, now).catch((error: unknown) => {
    if (now === turn) fail(error)
  })
}

/** Draws the page part by part, those nearest its start first, as each is ready. */
async function drawAll(
  from: FileReaderClient,
  shown: readonly TreeLayer[],
  now: number
): Promise<void> {
  const order = new Map(shown.map((layer, index) => [layer.id, index]))
  for (const layer of shown.toSorted((a, b) => a.at[4] + a.at[5] - b.at[4] - b.at[5])) {
    const picture = await from.picture(layer.id)
    if (now !== turn) return
    if (!picture) continue
    const url = URL.createObjectURL(picture.svg)
    const size = await sizeOf(url).catch(() => null)
    if (now !== turn || !size) {
      URL.revokeObjectURL(url)
      if (now !== turn) return
      continue
    }
    const part = { id: layer.id, url, x: picture.x, y: picture.y, ...size }
    parts.value = [...parts.value, part].toSorted(
      (a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0)
    )
  }
}

async function changePage(id: string): Promise<void> {
  try {
    await openPage(id)
  } catch (error) {
    if (page.value === id) fail(error)
  }
}

watch(selected, async (index) => {
  const layer = tree.value[index]
  if (!layer) {
    details.value = null
    return
  }
  if (!reader) {
    details.value = {
      name: layer.name,
      width: layer.w,
      height: layer.h,
      color: null,
      corners: null,
      css: ''
    }
    return
  }
  const answer = await reader.inspect(layer.id).catch(() => null)
  if (selected.value === index) details.value = answer
})

function chooseInList(index: number): void {
  selected.value = index
  canvas.value?.show(index)
}

async function save(): Promise<void> {
  const layer = tree.value[selected.value]
  if (!layer) return
  if (kind === 'png') {
    await savePNG(URL.createObjectURL(current.value), layer.name.replace(/\.png$/i, ''), 1)
    return
  }
  const picture = await reader?.picture(layer.id)
  if (!picture) return
  const url = URL.createObjectURL(picture.svg)
  await savePNG(url, layer.name || words.noName, 2)
}

function press(event: KeyboardEvent): void {
  // The page underneath has keys of its own.
  event.stopPropagation()
  if (event.key !== 'Escape') return
  event.preventDefault()
  if (selected.value >= 0) selected.value = -1
  else emit('close')
}

function dropped(event: DragEvent): void {
  const next = event.dataTransfer?.files[0]
  if (next) void open(next)
}

function picked(event: Event): void {
  if (!(event.target instanceof HTMLInputElement)) return
  const next = event.target.files?.[0]
  event.target.value = ''
  if (next) void open(next)
}

onMounted(() => {
  back.value?.focus()
  void open(file)
})
onUnmounted(() => {
  turn++
  reader?.close()
  for (const part of parts.value) URL.revokeObjectURL(part.url)
})
</script>

<template>
  <main
    class="viewer site-light"
    :data-refused="refusal ? '' : undefined"
    :aria-label="words.viewer"
    @keydown="press"
    @dragover.prevent
    @drop.prevent="dropped"
  >
    <RefusalStage
      v-if="refusal"
      :key="current.name"
      class="canvas-dots"
      :refusal
      :words
      :appURL="appURL"
      @another="picker?.click()"
    />
    <template v-else>
      <PageCanvas ref="canvas" v-model="selected" :tree :parts :whole :words />
      <aside class="side">
        <header>
          <i aria-hidden="true"><IconShapes /></i>
          <div>
            <h1>{{ current.name }}</h1>
            <p role="status">{{ tree.length > 0 ? title : words.reading }}</p>
          </div>
        </header>
        <select
          v-if="pages.length > 1"
          :aria-label="words.page"
          :value="page"
          @change="changePage(($event.target as HTMLSelectElement).value)"
        >
          <option v-for="one in pages" :key="one.id" :value="one.id">{{ one.name }}</option>
        </select>
        <LayerList :model-value="selected" :tree :words @update:model-value="chooseInList" />
        <p v-if="missing.length > 0" class="note">
          <IconType />{{ words.missing(missing.join(', ')) }}
        </p>
        <p class="note"><IconWifiOff />{{ words.nothingUploaded }}</p>
      </aside>
      <DetailsPanel v-if="details" :details :words :picture="save" />
    </template>
    <div class="bar">
      <button ref="back" type="button" :aria-label="words.back" @click="emit('close')">
        <IconArrowLeft />
      </button>
      <span>{{ refusal ? words.back : words.looking }}</span>
      <a v-if="!refusal" class="on-accent" :href="appURL"><IconPenTool />{{ words.openInApp }}</a>
    </div>
    <input ref="picker" type="file" :accept="READABLE.join(',')" hidden @change="picked" />
  </main>
</template>

<style scoped>
.viewer {
  position: fixed;
  inset: 0;
  z-index: 30;
  overflow: hidden;
  background: var(--pd-canvas);
  color: var(--pd-ink);
  font: 500 15px var(--pd-body);
}

.viewer[data-refused] {
  --pd-canvas: #141512;
  --pd-dot: #2a2b25;
}

.viewer :focus-visible {
  outline: 3px solid var(--pd-accent);
  outline-offset: 3px;
}

.side {
  position: absolute;
  top: 108px;
  bottom: 144px;
  left: 32px;
  z-index: 2;
  display: flex;
  flex-direction: column;
  gap: 4px;
  box-sizing: border-box;
  border-radius: 34px;
  padding: 14px;
  width: 280px;
  max-height: 648px;
  background: #fff;
  box-shadow: var(--pd-shadow);
}

header {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 8px;
  padding: 0 6px;
  height: 56px;
}

header i {
  display: grid;
  flex: none;
  place-items: center;
  border-radius: 15px;
  width: 44px;
  height: 44px;
  background: #1f3d2e;
  color: #f6efe2;
}

header svg {
  width: 22px;
  height: 22px;
}

header div {
  min-width: 0;
}

h1 {
  overflow: hidden;
  margin: 0;
  font: 600 16px/20px var(--pd-body);
  text-overflow: ellipsis;
  white-space: nowrap;
}

header p {
  margin: 0;
  color: var(--pd-text-2);
  font-size: 13px;
  line-height: 17px;
}

select {
  flex: none;
  border: 0;
  border-radius: 14px;
  margin-bottom: 4px;
  padding: 0 10px;
  width: 100%;
  height: 42px;
  background: var(--pd-inset);
  color: var(--pd-ink);
  font: 600 15px var(--pd-body);
}

.note {
  display: flex;
  flex: none;
  align-items: center;
  gap: 12px;
  box-sizing: border-box;
  margin: 4px 0 0;
  border-radius: 24px;
  padding: 12px 16px;
  min-height: 64px;
  background: var(--pd-inset);
  font-size: 14px;
  font-weight: 600;
  line-height: 19px;
  overflow-wrap: anywhere;
}

.note svg {
  flex: none;
  width: 20px;
  height: 20px;
}

.bar {
  position: absolute;
  bottom: 28px;
  left: 50%;
  z-index: 4;
  display: flex;
  align-items: center;
  gap: 8px;
  box-sizing: border-box;
  border-radius: 35px;
  padding: 8px;
  width: max-content;
  min-width: 656px;
  max-width: calc(100% - 64px);
  min-height: 70px;
  background: #141512;
  color: #f2f1ec;
  font-size: 16px;
  font-weight: 600;
  transform: translateX(-50%);
}

[data-refused] .bar {
  min-width: 0;
  padding-right: 26px;
  background: #2b2c26;
}

.bar button {
  display: grid;
  flex: none;
  place-items: center;
  border: 0;
  border-radius: 27px;
  width: 54px;
  height: 54px;
  background: #2b2c26;
  color: inherit;
  cursor: pointer;
}

.bar button:hover,
[data-refused] .bar button {
  background: #3a3b34;
}

.bar svg {
  width: 20px;
  height: 20px;
}

.bar span {
  white-space: nowrap;
}

.bar a {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-left: auto;
  border-radius: 27px;
  padding: 0 26px 0 22px;
  height: 54px;
  background: var(--pd-accent);
  color: #141512;
  font-size: 15px;
  font-weight: 700;
  white-space: nowrap;
  text-decoration: none;
}

.bar a:focus-visible {
  outline-color: #f2f1ec;
}

@media (max-width: 900px) {
  .side {
    top: 84px;
    right: 16px;
    bottom: auto;
    left: 16px;
    width: auto;
    max-height: 34dvh;
    border-radius: 24px;
    padding: 10px;
  }

  .note {
    min-height: 0;
    padding: 9px 14px;
    font-size: 13px;
  }

  .bar {
    bottom: 16px;
    min-width: 0;
    width: calc(100% - 32px);
    max-width: none;
  }

  .bar span {
    flex: 1;
    font-size: 14px;
    line-height: 18px;
    white-space: normal;
  }

  .bar a {
    margin-left: 0;
    padding: 0 18px;
  }

  .bar a svg {
    display: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .viewer * {
    transition: none !important;
    animation: none !important;
  }
}
</style>
