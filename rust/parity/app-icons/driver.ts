/**
 * Parity driver for the icon provider and the icon picker logic (lane CE8, milestone 4).
 *
 * One async entry `runAppIconsScript(script)` runs a JSON script:
 * - provider ops call the real `createIconifyAPIClient`, `createIconifyProvider`,
 *   `createMaterialSymbolsProvider` and `createIconSetsProvider` over stubbed HTTP responses;
 * - picker ops drive the real `useIconSearch()` composable under a virtual clock, with a stubbed
 *   `IconProvider`;
 * - history ops use `src/app/editor/icons/history.ts`;
 * - pickerView ops evaluate the item grouping and footer choice `IconPicker.vue` makes;
 * - icon ops drive the real `useIcon()` composable on a headless editor.
 *
 * The Rust side is `rust/app-icons-rs` on `rust/shared/app-icons` and `core-editor::icons`.
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { createApp, effectScope } from 'vue'

import { createEditor, type Editor } from '../../../packages/core/src/editor/create.ts'
import { createIconifyAPIClient } from '../../../packages/core/src/icons/api.ts'
import { createMaterialSymbolsProvider } from '../../../packages/core/src/icons/material-symbols/provider.ts'
import {
  createIconifyProvider,
  type IconProvider,
  type IconSearchOptions
} from '../../../packages/core/src/icons/provider.ts'
import { createIconSetsProvider } from '../../../packages/core/src/icons/sets.ts'
import type {
  IconCollection,
  IconData,
  IconPath,
  IconSearchResult
} from '../../../packages/core/src/icons/types.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { InvalidOpError, nodeFields, text } from '../scene-graph/core.ts'
import type { IconOptions } from '../../../packages/scene-graph/src/icons/schema.ts'
import { useIcon, useIconSearch } from '../../../packages/vue/src/controls/icon/index.ts'
import { EDITOR_KEY } from '../../../packages/vue/src/editor/context/index.ts'
import * as history from '../../../src/app/editor/icons/history.ts'

type Json = Record<string, unknown>

interface IconRun {
  editor: Editor
  graph: SceneGraph
  config: MockProviderConfig
  scopes: Array<ReturnType<typeof effectScope>>
}

const HERE = import.meta.dirname
const REPO_ROOT = resolve(HERE, '../../..')

const str = (value: unknown, fallback = ''): string =>
  typeof value === 'string' ? value : fallback
const num = (value: unknown, fallback = 0): number =>
  typeof value === 'number' ? value : fallback
const isObject = (value: unknown): value is Json =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const NODE_TYPES: ReadonlySet<string> = new Set([
  'CANVAS',
  'FRAME',
  'RECTANGLE',
  'ROUNDED_RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'LINE',
  'STAR',
  'POLYGON',
  'VECTOR',
  'BOOLEAN_OPERATION',
  'GROUP',
  'SECTION',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE',
  'CONNECTOR',
  'SHAPE_WITH_TEXT',
  'STICKY',
  'SLICE',
  'SCRIPT'
])

// ---------------------------------------------------------------------------------------------
// Stubbed HTTP

interface ResponseSpec {
  status?: number
  body?: string
  file?: string
  bytes?: number[]
  contentType?: string
  throw?: string
  sequence?: ResponseSpec[]
}

function bytesOf(spec: ResponseSpec): Uint8Array {
  if (spec.bytes !== undefined) {
    return Uint8Array.from(spec.bytes.map((value) => value & 0xff))
  }
  if (spec.file !== undefined) {
    return new Uint8Array(readFileSync(resolve(REPO_ROOT, spec.file)))
  }
  return new TextEncoder().encode(spec.body ?? '')
}

function stubFetch(responses: Record<string, ResponseSpec>): typeof fetch {
  const counts = new Map<string, number>()
  return (async (input: string | URL | Request) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    let spec = responses[url]
    if (spec !== undefined && Array.isArray(spec.sequence)) {
      const count = counts.get(url) ?? 0
      counts.set(url, count + 1)
      const sequence = spec.sequence
      spec = sequence[Math.min(count, sequence.length - 1)]
    }
    if (spec === undefined) return new Response('', { status: 404 })
    if (spec.throw !== undefined) throw new Error(spec.throw)
    const status = spec.status ?? 200
    return new Response(bytesOf(spec), {
      status,
      headers: { 'content-type': spec.contentType ?? 'application/json' }
    })
  }) as typeof fetch
}

// ---------------------------------------------------------------------------------------------
// Provider values as the driver spells them

function numberJson(value: number): number | null {
  return Number.isFinite(value) ? value : null
}

function networkJson(network: {
  vertices: ReadonlyArray<{ x: number; y: number }>
  segments: ReadonlyArray<{
    start: number
    end: number
    tangentStart: { x: number; y: number }
    tangentEnd: { x: number; y: number }
  }>
  regions: ReadonlyArray<{ loops: number[][]; windingRule: string }>
}): Json {
  return {
    vertices: network.vertices.map((v) => ({ x: numberJson(v.x), y: numberJson(v.y) })),
    segments: network.segments.map((s) => ({
      start: numberJson(s.start),
      end: numberJson(s.end),
      tangentStart: { x: numberJson(s.tangentStart.x), y: numberJson(s.tangentStart.y) },
      tangentEnd: { x: numberJson(s.tangentEnd.x), y: numberJson(s.tangentEnd.y) }
    })),
    regions: network.regions.map((r) => ({
      loops: r.loops.map((loop) => loop.map(numberJson)),
      windingRule: r.windingRule
    }))
  }
}

function pathJson(path: IconPath): Json {
  return {
    fill: path.fill ?? null,
    stroke: path.stroke ?? null,
    strokeWidth: numberJson(path.strokeWidth),
    strokeCap: path.strokeCap,
    strokeJoin: path.strokeJoin,
    network: networkJson(path.vectorNetwork)
  }
}

function optionsJson(options: IconOptions | undefined): Json | null {
  return options === undefined || options === null ? null : { ...options }
}

function iconJson(icon: IconData): Json {
  return {
    prefix: icon.prefix,
    name: icon.name,
    width: numberJson(icon.width),
    height: numberJson(icon.height),
    options: optionsJson(icon.options),
    paths: icon.paths.map(pathJson)
  }
}

function optionsListJson(collection: IconCollection): Json {
  const out: Json = {
    prefix: collection.prefix,
    name: collection.name,
    total: numberJson(collection.total),
    category: collection.category ?? null,
    license: collection.license ?? null,
    multicolor: collection.multicolor
  }
  if (collection.options !== undefined) {
    out.options = collection.options.map((option) =>
      'min' in option
        ? {
            key: option.key,
            name: option.name,
            min: numberJson(option.min),
            max: numberJson(option.max),
            default: numberJson(option.default),
            step: numberJson(option.step)
          }
        : { key: option.key, name: option.name, values: [...option.values], default: option.default }
    )
  }
  return out
}

function searchOptions(op: Json): IconSearchOptions {
  const options: IconSearchOptions = {}
  if (typeof op.limit === 'number') options.limit = op.limit
  if (typeof op.prefix === 'string') options.prefix = op.prefix
  return options
}

// ---------------------------------------------------------------------------------------------
// Picker provider stub and virtual clock

interface Spec<T> {
  value?: T
  reject?: string
  delay?: number
}

interface MockProviderConfig {
  search?: Record<string, Spec<IconSearchResult>>
  browse?: Record<string, Spec<string[]>>
  collections?: Spec<IconCollection[]>
  previews?: { svg?: Record<string, string>; fail?: string; delay?: number }
}

function collectionFromJson(value: unknown): IconCollection {
  const object = isObject(value) ? value : {}
  const collection: IconCollection = {
    prefix: str(object.prefix),
    name: str(object.name),
    total: num(object.total),
    category: typeof object.category === 'string' ? object.category : null,
    license: typeof object.license === 'string' ? object.license : null,
    multicolor: object.multicolor === true
  }
  if (Array.isArray(object.options)) {
    collection.options = object.options.map((option) => {
      const entry = isObject(option) ? option : {}
      if (typeof entry.values !== 'undefined' && Array.isArray(entry.values)) {
        return {
          key: str(entry.key),
          name: str(entry.name),
          values: entry.values.map((v) => str(v)),
          default: str(entry.default)
        }
      }
      return {
        key: str(entry.key),
        name: str(entry.name),
        min: num(entry.min),
        max: num(entry.max),
        default: num(entry.default),
        step: num(entry.step)
      }
    })
  }
  return collection
}

function searchResultFromJson(value: unknown): IconSearchResult {
  const object = isObject(value) ? value : {}
  const icons = Array.isArray(object.icons) ? object.icons.map((v) => str(v)) : []
  const collections = isObject(object.collections) ? object.collections : {}
  return { icons, total: num(object.total), collections: collections as never }
}

function mockProvider(config: MockProviderConfig): IconProvider {
  const answer = <T,>(spec: Spec<T> | undefined, fallback: T): Promise<T> =>
    new Promise<T>((resolvePromise, reject) => {
      const run = () => {
        if (spec?.reject !== undefined) reject(new Error(spec.reject))
        else resolvePromise(spec?.value ?? fallback)
      }
      if (spec?.delay !== undefined && spec.delay > 0) setTimeout(run, spec.delay)
      else run()
    })
  return {
    search(query, options) {
      const spec = config.search?.[query]
      const limit = options?.limit
      let value = searchResultFromJson(spec?.value)
      if (spec?.value === undefined) value = { icons: [], total: 0, collections: {} }
      if (typeof limit === 'number') {
        value = { ...value, icons: value.icons.slice(0, limit) }
      }
      return answer({ ...spec, value }, value)
    },
    icons() {
      return Promise.resolve(new Map<string, IconData>())
    },
    previews(names) {
      const spec = config.previews
      return new Promise((resolvePromise, reject) => {
        const run = () => {
          if (spec?.fail !== undefined) {
            reject(new Error(spec.fail))
            return
          }
          const found = new Map<string, string>()
          for (const name of names) {
            const svg = spec?.svg?.[name]
            if (svg !== undefined) found.set(name, svg)
          }
          resolvePromise(found)
        }
        if (spec?.delay !== undefined && spec.delay > 0) setTimeout(run, spec.delay)
        else run()
      })
    },
    collections() {
      const spec = config.collections
      const value = Array.isArray(spec?.value)
        ? spec.value.map(collectionFromJson)
        : []
      return answer({ ...spec, value }, value)
    },
    browse(prefix) {
      const spec = config.browse?.[prefix]
      const value = Array.isArray(spec?.value) ? spec.value.map((v) => str(v)) : []
      return answer({ ...spec, value }, value)
    }
  }
}

class VirtualClock {
  private now = 0
  private seq = 0
  private timers: { id: number; seq: number; at: number; run: () => void }[] = []
  private nextId = 1
  private savedSet: typeof setTimeout | undefined
  private savedClear: typeof clearTimeout | undefined

  install(): void {
    if (this.savedSet !== undefined) return
    this.savedSet = globalThis.setTimeout
    this.savedClear = globalThis.clearTimeout
    globalThis.setTimeout = ((handler: unknown, timeout?: number, ...args: unknown[]) => {
      const id = this.nextId++
      const run = (): void => {
        if (typeof handler === 'function') (handler as (...a: unknown[]) => void)(...args)
      }
      this.timers.push({ id, seq: this.seq++, at: this.now + (timeout ?? 0), run })
      return id
    }) as typeof setTimeout
    globalThis.clearTimeout = ((id: unknown) => {
      this.timers = this.timers.filter((timer) => timer.id !== id)
    }) as typeof clearTimeout
  }

  restore(): void {
    if (this.savedSet !== undefined) {
      globalThis.setTimeout = this.savedSet
      this.savedSet = undefined
    }
    if (this.savedClear !== undefined) {
      globalThis.clearTimeout = this.savedClear
      this.savedClear = undefined
    }
  }

  async advance(ms: number): Promise<void> {
    const target = this.now + ms
    for (;;) {
      const due = this.timers
        .filter((timer) => timer.at <= target)
        .sort((a, b) => a.at - b.at || a.seq - b.seq)[0]
      if (due === undefined) break
      this.timers = this.timers.filter((timer) => timer.id !== due.id)
      this.now = due.at
      due.run()
      await flushMicrotasks()
    }
    this.now = target
    await flushMicrotasks()
  }
}

async function flushMicrotasks(): Promise<void> {
  for (let i = 0; i < 30; i++) await Promise.resolve()
}

// ---------------------------------------------------------------------------------------------
// IconPicker.vue's grouping and footer choice, as data

function setNameFor(name: string, setNames: Map<string, string>): string {
  const prefix = name.slice(0, name.indexOf(':'))
  return setNames.get(prefix) ?? prefix
}

function pickerView(input: Json): Json {
  const query = str(input.query)
  const set = typeof input.set === 'string' ? input.set : null
  const results = Array.isArray(input.results) ? input.results.map((v) => str(v)) : []
  const shown = typeof input.shown === 'number' ? input.shown : 96
  const visible = results.slice(0, shown)
  const placed = Array.isArray(input.placed) ? input.placed.map((v) => str(v)) : []
  const recent = Array.isArray(input.recent) ? input.recent.map((v) => str(v)) : []
  const sets = (Array.isArray(input.sets) ? input.sets : []).map(collectionFromJson)
  const setNames = new Map<string, string>()
  for (const info of sets) setNames.set(info.prefix, info.name)
  if (Array.isArray(input.setNames)) {
    for (const entry of input.setNames) {
      if (Array.isArray(entry) && entry.length === 2) setNames.set(str(entry[0]), str(entry[1]))
    }
  }
  const item = (name: string, group: string | undefined) => ({
    value: name,
    label: name.slice(name.indexOf(':') + 1),
    description: setNameFor(name, setNames),
    group: group === undefined ? null : group
  })
  const inSet = (name: string) => !set || name.startsWith(`${set}:`)
  const inFile = placed.filter(inSet)
  const recentInSet = recent.filter((name) => inSet(name) && !inFile.includes(name))
  const shownSet = new Set([...inFile, ...recentInSet])
  const rest = visible.filter((name) => !shownSet.has(name))
  const named = [inFile, recentInSet, rest].filter((group) => group.length > 0).length > 1
  const setLabel = named && set ? setNameFor(`${set}:`, setNames) : undefined
  const FILE = '__iconsInFile__'
  const RECENT = '__recentIcons__'
  const rawItems = !query.trim()
    ? [
        ...inFile.map((name) => item(name, FILE)),
        ...recentInSet.map((name) => item(name, RECENT)),
        ...rest.map((name) => item(name, setLabel))
      ]
    : visible.map((name) => item(name, undefined))
  const items = rawItems.map((entry) => ({
    ...entry,
    group:
      entry.group === null
        ? null
        : entry.group === FILE
          ? { kind: 'iconsInFile' }
          : entry.group === RECENT
            ? { kind: 'recentIcons' }
            : { kind: 'set', name: entry.group }
  }))

  const found = results.length
  const loading = input.loading === true
  const capped = input.capped === true
  const failed = input.failed === true
  let summary: Json
  if (query.trim()) {
    if (loading) summary = { kind: 'blank' }
    else if (capped) summary = { kind: 'resultCountCapped', count: found }
    else summary = { kind: 'resultCount', count: found }
  } else {
    const info = set ? sets.find((entry) => entry.prefix === set) : undefined
    if (info) {
      summary = { kind: 'setInfo', name: info.name, license: info.license ?? null, total: info.total }
    } else {
      summary = { kind: 'hint' }
    }
  }
  let details: Json | null = null
  if (typeof input.highlighted === 'string' && input.highlighted !== '') {
    const name = input.highlighted
    const prefix = name.slice(0, name.indexOf(':'))
    const info = sets.find((entry) => entry.prefix === prefix)
    details = {
      setName: setNameFor(name, setNames),
      license: info?.license ?? null
    }
  }
  let emptyLabel: Json
  if (failed) emptyLabel = { kind: 'failed' }
  else if (loading)
    emptyLabel = {
      kind: query.trim() ? 'searchingIcons' : 'loadingIcons'
    }
  else if (query.trim() || set) emptyLabel = { kind: 'noIconsFound' }
  else emptyLabel = { kind: 'hint' }
  return { items, summary, details, emptyLabel }
}

// ---------------------------------------------------------------------------------------------
// The script runner

function providerFrom(kind: string, fetcher: ReturnType<typeof stubFetch>): IconProvider | null {
  if (kind === 'iconify') return createIconifyProvider(createIconifyAPIClient(fetcher as never))
  if (kind === 'material') return createMaterialSymbolsProvider(fetcher as never)
  return null
}

async function runScript(script: Json): Promise<Json> {
  const responses = isObject(script.responses)
    ? (script.responses as Record<string, ResponseSpec>)
    : {}
  const fetcher = stubFetch(responses)
  const clients = new Map<
    string,
    ReturnType<typeof createIconifyAPIClient>
  >()
  const providers = new Map<string, IconProvider>()
  const results: Json[] = []

  interface PickerRun {
    search: ReturnType<typeof useIconSearch>
    scope: ReturnType<typeof effectScope>
    config: MockProviderConfig
  }
  let picker: PickerRun | null = null
  let iconRun: IconRun | null = null
  const clock = new VirtualClock()

  const ops = Array.isArray(script.ops) ? script.ops : []

  const providerOfOp = (id: unknown): IconProvider => {
    const found = providers.get(str(id))
    if (!found) throw new Error(`unknown provider "${str(id)}"`)
    return found
  }

  try {
    for (const raw of ops) {
      if (!isObject(raw)) {
        results.push({ error: 'an operation must be an object' })
        continue
      }
      const op = raw
      const name = str(op.op)
      try {
        switch (name) {
          case 'client.create': {
            const baseURL = typeof op.baseURL === 'string' ? op.baseURL : undefined
            clients.set(
              str(op.id),
              createIconifyAPIClient(fetcher as never, baseURL) as ReturnType<
                typeof createIconifyAPIClient
              >
            )
            results.push({ ok: null })
            break
          }
          case 'provider.create': {
            const kind = str(op.kind)
            if (kind === 'sets') {
              const sourceSpecs = Array.isArray(op.sources) ? op.sources : []
              const sources = sourceSpecs.map((entry) => {
                const spec = isObject(entry) ? entry : {}
                const provider = providerFrom(str(spec.kind), fetcher)
                if (!provider) throw new Error(`unknown provider kind "${str(spec.kind)}"`)
                return {
                  prefixes: Array.isArray(spec.prefixes)
                    ? spec.prefixes.map((p) => str(p))
                    : [],
                  provider
                }
              })
              const fallback = providerFrom(str(op.fallbackKind ?? 'iconify'), fetcher)
              if (!fallback) throw new Error(`unknown provider kind "${str(op.fallbackKind)}"`)
              const replaced = Array.isArray(op.replaced) ? op.replaced.map((p) => str(p)) : []
              providers.set(
                str(op.id),
                createIconSetsProvider({ sources, fallback, replaced })
              )
            } else {
              const provider = providerFrom(kind, fetcher)
              if (!provider) throw new Error(`unknown provider kind "${kind}"`)
              providers.set(str(op.id), provider)
            }
            results.push({ ok: null })
            break
          }
          case 'client.collections': {
            const client = clients.get(str(op.id))
            if (!client) throw new Error(`unknown client "${str(op.id)}"`)
            const list = await client.collections()
            results.push({ ok: list.map(optionsListJson) })
            break
          }
          case 'client.collectionIcons': {
            const client = clients.get(str(op.id))
            if (!client) throw new Error(`unknown client "${str(op.id)}"`)
            results.push({ ok: await client.collectionIcons(str(op.prefix)) })
            break
          }
          case 'client.search': {
            const client = clients.get(str(op.id))
            if (!client) throw new Error(`unknown client "${str(op.id)}"`)
            const found = await client.search(str(op.query), searchOptions(op))
            results.push({
              ok: { icons: found.icons, total: found.total, collections: found.collections }
            })
            break
          }
          case 'provider.search': {
            const provider = providerOfOp(op.id)
            const found = await provider.search(str(op.query), searchOptions(op))
            results.push({
              ok: { icons: found.icons, total: found.total, collections: found.collections }
            })
            break
          }
          case 'provider.icons': {
            const provider = providerOfOp(op.id)
            const names = Array.isArray(op.names) ? op.names.map((v) => str(v)) : []
            const size = num(op.size, NaN)
            const options = isObject(op.options) ? (op.options as IconOptions) : undefined
            const found = await provider.icons(names, size, options)
            results.push({
              ok: [...found.entries()].map(([key, value]) => [key, iconJson(value)])
            })
            break
          }
          case 'provider.previews': {
            const provider = providerOfOp(op.id)
            const names = Array.isArray(op.names) ? op.names.map((v) => str(v)) : []
            const found = await provider.previews(names)
            results.push({ ok: [...found.entries()] })
            break
          }
          case 'provider.collections': {
            const provider = providerOfOp(op.id)
            const list = await provider.collections()
            results.push({ ok: list.map(optionsListJson) })
            break
          }
          case 'provider.browse': {
            const provider = providerOfOp(op.id)
            results.push({ ok: await provider.browse(str(op.prefix)) })
            break
          }
          case 'picker.create': {
            const config = isObject(op.provider)
              ? (op.provider as MockProviderConfig)
              : {}
            const provider = mockProvider(config)
            const editor = { iconProvider: provider } as unknown as Editor
            const app = createApp({ render: () => null })
            app.provide(EDITOR_KEY, editor)
            clock.install()
            const scope = effectScope()
            const search = app.runWithContext(() => scope.run(() => useIconSearch()))
            if (!search) throw new Error('useIconSearch failed')
            picker = { search, scope, config }
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.query': {
            if (!picker) throw new Error('no picker')
            picker.search.query.value = str(op.value)
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.set': {
            if (!picker) throw new Error('no picker')
            picker.search.set.value =
              typeof op.value === 'string' && op.value !== '' ? op.value : null
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.advance': {
            if (!picker) throw new Error('no picker')
            await clock.advance(num(op.ms))
            results.push({ ok: null })
            break
          }
          case 'picker.loadSets': {
            if (!picker) throw new Error('no picker')
            void picker.search.loadSets()
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.loadMore': {
            if (!picker) throw new Error('no picker')
            picker.search.loadMore()
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.want': {
            if (!picker) throw new Error('no picker')
            const names = Array.isArray(op.names) ? op.names.map((v) => str(v)) : []
            picker.search.want(names)
            await flushMicrotasks()
            results.push({ ok: null })
            break
          }
          case 'picker.read': {
            if (!picker) throw new Error('no picker')
            const { search } = picker
            const probes = Array.isArray(op.names) ? op.names.map((v) => str(v)) : []
            results.push({
              ok: {
                query: search.query.value,
                set: search.set.value,
                found: search.found.value,
                capped: search.capped.value,
                visible: [...search.visible.value],
                hasMore: search.hasMore.value,
                loading: search.loading.value,
                failed: search.failed.value,
                sets: search.sets.value.map(optionsListJson),
                setsLoading: search.setsLoading.value,
                names: probes.map((probe) => search.setName(probe)),
                previews: [...search.previews.value.entries()]
              }
            })
            break
          }
          case 'history.remember': {
            const names = Array.isArray(op.names) ? op.names.map((v) => str(v)) : []
            history.recentIcons.value = []
            for (const item of names) history.rememberIcon(item)
            results.push({ ok: [...history.recentIcons.value] })
            break
          }
          case 'history.set': {
            history.lastIconSet.value = str(op.value)
            results.push({ ok: history.lastIconSet.value })
            break
          }
          case 'pickerView': {
            results.push({ ok: pickerView(isObject(op.input) ? op.input : {}) })
            break
          }
          case 'icon.create': {
            const config = isObject(op.provider)
              ? (op.provider as MockProviderConfig)
              : {}
            const provider = mockProvider(config)
            clock.install()
            let graphCounter = 0
            const graph = new SceneGraph(() => `0:${++graphCounter}`)
            const editor = createEditor({ graph: graph as never, icons: provider })
            iconRun = { editor, graph, config, scopes: [] }
            results.push({ ok: null })
            break
          }
          case 'icon.createNode': {
            if (!iconRun) throw new Error('no icon run')
            const type = text(op, 'type')
            if (!NODE_TYPES.has(type)) throw new InvalidOpError('unsupported node type')
            const overrides = nodeFields(op, 'overrides') as Record<string, unknown>
            const id = iconRun.graph.createNode(
              type,
              str(op.parent),
              overrides as never
            )
            results.push({ ok: id.id })
            break
          }
          case 'icon.select': {
            if (!iconRun) throw new Error('no icon run')
            const ids = Array.isArray(op.ids) ? op.ids.map((v) => str(v)) : []
            iconRun.editor.select(ids, false)
            results.push({ ok: null })
            break
          }
          case 'icon.read': {
            if (!iconRun) throw new Error('no icon run')
            const scope = effectScope()
            const state = appLikeRun(iconRun.editor, scope, useIcon)
            if (!state) throw new Error('useIcon failed')
            await flushMicrotasks()
            const probe = state.optionControls.value.map((option) => option.key)
            results.push({
              ok: {
                frameId: state.frameId.value,
                name: state.name.value,
                color: state.color.value,
                preview: state.preview.value,
                setName: state.setName.value,
                modified: state.modified.value,
                optionKeys: probe,
                options: { ...state.options.value }
              }
            })
            scope.stop()
            break
          }
          case 'icon.setColorPicking': {
            if (!iconRun) throw new Error('no icon run')
            const scope = effectScope()
            const state = appLikeRun(iconRun.editor, scope, useIcon)
            if (!state) throw new Error('useIcon failed')
            await flushMicrotasks()
            state.setColorPicking(op.open === true)
            results.push({ ok: { picking: op.open === true } })
            scope.stop()
            break
          }
          default:
            throw new Error(`unknown operation "${name}"`)
        }
      } catch (error) {
        results.push({
          error: error instanceof Error ? error.message : String(error)
        })
      }
    }
  } finally {
    picker?.scope.stop()
    if (iconRun) for (const scope of iconRun.scopes) scope.stop()
    clock.restore()
  }
  return { results }
}

function appLikeRun<T>(
  editor: Editor,
  scope: ReturnType<typeof effectScope>,
  composable: () => T
): T | undefined {
  const app = createApp({ render: () => null })
  app.provide(EDITOR_KEY, editor as never)
  return app.runWithContext(() => scope.run(composable))
}

export async function runAppIconsScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script) as unknown
  } catch {
    return '{"error":"script is not a JSON object"}'
  }
  if (!isObject(parsed)) return '{"error":"script is not a JSON object"}'
  const output = await runScript(parsed)
  return JSON.stringify(output)
}
