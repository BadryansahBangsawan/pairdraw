/**
 * Parity driver for `src/app/libraries/**` (lane U9L2): catalogs, preferences, relink, update
 * groups, the service and the review/publish-dialog state, on a real headless TS editor and
 * fake-indexeddb. Each script runs its operations on a fresh context (graph, editor, catalogs,
 * revisions, stores) with the clock pinned to FIXED_NOW, and returns the encoded results array
 * (or `{error, error_type}` when an operation throws).
 */
import 'fake-indexeddb/auto'

// An aborted IndexedDB transaction rejects its `done` promise, which a throwing publish does
// not await; keep the recorder from crashing on that expected rejection.
process.on('unhandledRejection', () => undefined)

import { createEditor } from '../../../packages/core/src/editor/create.ts'
import { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import {
  createLibraryRevision,
  LibraryRevisionIntegrityError,
  materializeLibraryAsset,
  MemoryLibraryCatalog
} from '../../../packages/core/src/library/index.ts'
import { encode, decode } from '../scene-graph/core/codec.ts'
import { InvalidOpError } from '../scene-graph/core.ts'
import { activeStorageLibraryCatalog, restoreLibraryCatalogSource } from '../../../src/app/libraries/catalog/active-storage.ts'
import { cacheUntilRejection, IncludingBuiltinCatalog } from '../../../src/app/libraries/catalog/builtin.ts'
import { LocalLibraryCatalog } from '../../../src/app/libraries/catalog/local.ts'
import { RoutedLibraryCatalog, type LibraryCatalogSource } from '../../../src/app/libraries/catalog/routed.ts'
import { StorageLibraryCatalog } from '../../../src/app/libraries/catalog/storage.ts'
import {
  readLibraryCatalogSource,
  readLibraryPriority,
  writeLibraryCatalogSource,
  writeLibraryPriority
} from '../../../src/app/libraries/preferences.ts'
import { publishLibraryDialogOpen, openPublishLibraryDialog } from '../../../src/app/libraries/publish/dialog.ts'
import {
  findMissingLibraries,
  planLibraryRelink,
  planRelinkedInstances,
  relinkMissingLibrary,
  unlessMissing,
  type LibraryRelinkPlan
} from '../../../src/app/libraries/relink.ts'
import { closeLibraryReview, libraryReviewRequest, openLibraryReview } from '../../../src/app/libraries/review.ts'
import { LibraryService, useLibraryService } from '../../../src/app/libraries/service.ts'
import { pageIdForNode, scopeLibraryUpdateGroups, type LibraryAssetUpdateGroup } from '../../../src/app/libraries/update-groups.ts'
import { harness as storageHarness } from './storage-stub.mjs'

const FIXED_NOW = '2026-06-01T00:00:00.000Z'
let scriptCounter = 0
const writtenPriorityIds = new Set<string>()
const realDate = Date

function pinDate(): void {
  const fixed = new Date(FIXED_NOW).getTime()
  class PinnedDate extends realDate {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(fixed)
      else super(...(args as [number]))
    }
    static override now(): number {
      return fixed
    }
  }
  globalThis.Date = PinnedDate as unknown as DateConstructor
}

type Op = Record<string, any>

function fail(message: string): never {
  throw new InvalidOpError(message)
}

function str(op: Op, key: string): string {
  const value = op[key]
  if (typeof value !== 'string') fail(`"${key}" must be a string`)
  return value
}

function optStr(op: Op, key: string): string | undefined {
  const value = op[key]
  if (value === undefined || value === null) return undefined
  if (typeof value !== 'string') fail(`"${key}" must be a string`)
  return value
}

function boolField(op: Op, key: string, fallback?: boolean): boolean {
  const value = op[key]
  if (value === undefined && fallback !== undefined) return fallback
  if (typeof value !== 'boolean') fail(`"${key}" must be a boolean`)
  return value
}

function strList(op: Op, key: string): string[] {
  const value = op[key]
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'string'))
    fail(`"${key}" must be a list of strings`)
  return value as string[]
}

function optStrList(op: Op, key: string): string[] | undefined {
  return op[key] === undefined ? undefined : strList(op, key)
}

function numberArg(op: Op, key: string): number {
  const value = decode(op[key])
  if (typeof value !== 'number') fail(`"${key}" must be a number`)
  return value
}

function optNumberArg(op: Op, key: string): number | undefined {
  return op[key] === undefined ? undefined : numberArg(op, key)
}

function objectField<T = Record<string, any>>(op: Op, key: string): T {
  const value = op[key]
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    fail(`"${key}" must be an object`)
  return value as T
}

class MemoryObjects {
  values = new Map<string, Uint8Array>()
  etags = new Map<string, string>()
  version = 0
  fail: string | null = null
  staleEtags = false
  getObjectValue: ((key: string) => Promise<{ bytes: Uint8Array | null; etag: string | null }>) | undefined
  #valueGetter: (key: string) => Promise<{ bytes: Uint8Array | null; etag: string | null }>

  constructor() {
    this.#valueGetter = async (key: string) => {
      if (this.fail) throw new Error(this.fail)
      const bytes = this.values.get(key) ?? null
      return { bytes, etag: this.staleEtags ? null : (this.etags.get(key) ?? null) }
    }
    this.getObjectValue = this.#valueGetter
  }

  async getObject(key: string): Promise<Uint8Array | null> {
    if (this.fail) throw new Error(this.fail)
    return this.values.get(key) ?? null
  }

  setHasGetObjectValue(on: boolean): void {
    this.getObjectValue = on ? this.#valueGetter : undefined
  }

  async putObject(
    key: string,
    bytes: Uint8Array,
    _contentType: string,
    options?: { ifMatch?: string; ifNoneMatch?: '*' }
  ): Promise<void> {
    if (this.fail) throw new Error(this.fail)
    const current = this.etags.get(key)
    if (options?.ifNoneMatch === '*' && current) throw new Error('revision conflict')
    if (options?.ifMatch && options.ifMatch !== current) throw new Error('revision conflict')
    this.values.set(key, new Uint8Array(bytes))
    this.version += 1
    this.etags.set(key, `etag-${this.version}`)
  }

  async listObjects(prefix: string): Promise<{ key: string; size: number; etag: null }[]> {
    if (this.fail) throw new Error(this.fail)
    return [...this.values]
      .filter(([key]) => key.startsWith(prefix))
      .map(([key, value]) => ({ key, size: value.byteLength, etag: null }))
  }
}

interface Ctx {
  graph: SceneGraph
  editor: any
  revisions: Map<string, any>
  catalogs: Map<string, any>
  stores: Map<string, MemoryObjects>
  localDbs: Map<string, SharedLocal>
  services: Map<string, LibraryService>
  plans: Map<string, { plan: LibraryRelinkPlan; revisionId: string }>
  groups: Map<string, LibraryAssetUpdateGroup[]>
  cacheSlots: Map<string, { current?: Promise<unknown> }>
  dbPrefix: string
  dbCounter: number
  sourceCounter: number
}

interface SharedLocal {
  catalog: LocalLibraryCatalog
}

function freshSourceGraph(ctx: Ctx): SceneGraph {
  return new SceneGraph(() => `0:${++ctx.sourceCounter}`)
}

function buildSourceGraph(ctx: Ctx, assets: Op[]): SceneGraph {
  const source = freshSourceGraph(ctx)
  const page = source.getPages()[0]
  for (const asset of assets) {
    const variants = asset.variants
    if (Array.isArray(variants)) {
      const set = source.createNode('COMPONENT_SET', page.id, {
        name: str(asset, 'name'),
        componentKey: str(asset, 'key')
      })
      variants.forEach((variant: Op, index: number) => {
        source.createNode('COMPONENT', set.id, {
          name: str(variant, 'name'),
          y: index * 50,
          componentPropertyValues: variant.values ?? {}
        })
      })
    } else {
      const overrides: Op = {
        name: str(asset, 'name'),
        componentKey: str(asset, 'key')
      }
      if (asset.width !== undefined) overrides.width = numberArg(asset, 'width')
      if (asset.height !== undefined) overrides.height = numberArg(asset, 'height')
      source.createNode('COMPONENT', page.id, overrides)
    }
  }
  return source
}

function normalizeAsset(asset: any): any {
  if (!asset || typeof asset !== 'object') return asset
  const out = structuredClone(asset)
  if ('sourceNodeId' in out) out.sourceNodeId = `asset:${out.key}`
  return out
}

function normalizeChange(change: any): any {
  if (!change || typeof change !== 'object') return change
  const out: any = { kind: change.kind }
  if (change.previous !== undefined) out.previous = normalizeAsset(change.previous)
  if (change.asset !== undefined) out.asset = normalizeAsset(change.asset)
  return out
}

function normalizeManifest(manifest: any): any {
  const out = structuredClone(manifest)
  if (Array.isArray(out.assets)) out.assets = out.assets.map(normalizeAsset)
  return out
}

function normalizeUpdate(update: any): any {
  const out = structuredClone(update)
  if (Array.isArray(out.changes)) out.changes = out.changes.map(normalizeChange)
  return out
}

function manifestClone(revision: any): any {
  return normalizeManifest(revision.manifest)
}

function materializedValue(value: any): any {
  return {
    componentId: value.componentId,
    componentSetId: value.componentSetId ?? null,
    pageId: value.pageId,
    created: value.created
  }
}

function localCatalog(ctx: Ctx, databaseName: string): LocalLibraryCatalog {
  let entry = ctx.localDbs.get(databaseName)
  if (!entry) {
    const dbName = `library-cache-${ctx.dbPrefix}-${++ctx.dbCounter}-${databaseName}`
    const databaseNameCast: NonNullable<ConstructorParameters<typeof LocalLibraryCatalog>[0]> =
      dbName as never
    entry = { catalog: new LocalLibraryCatalog(databaseNameCast) }
    ctx.localDbs.set(databaseName, entry)
  }
  return entry.catalog
}

function catalogOf(ctx: Ctx, name: string): any {
  const catalog = ctx.catalogs.get(name)
  if (!catalog) fail(`no catalog ${name}`)
  return catalog
}

function serviceOf(ctx: Ctx, name: string): LibraryService {
  const service = ctx.services.get(name)
  if (!service) fail(`no service ${name}`)
  return service
}

function revisionOf(ctx: Ctx, name: string): any {
  const revision = ctx.revisions.get(name)
  if (!revision) fail(`no revision ${name}`)
  return revision
}

function valueOf(ctx: Ctx, name: string): any {
  if (!ctx.revisions.has(name)) fail(`no revision ${name}`)
  return ctx.revisions.get(name)
}

function groupsOf(ctx: Ctx, value: unknown): LibraryAssetUpdateGroup[] {
  if (typeof value === 'string') {
    const groups = ctx.groups.get(value)
    if (!groups) fail(`no groups ${value}`)
    return groups
  }
  if (!Array.isArray(value)) fail('"groups" must be a list')
  return value as LibraryAssetUpdateGroup[]
}

function buildPublishInput(ctx: Ctx, op: Op): any {
  const assets = op.assets
  if (!Array.isArray(assets)) fail('"assets" must be a list')
  const graph = buildSourceGraph(ctx, assets as Op[])
  const input: any = {
    libraryId: str(op, 'libraryId'),
    name: optStr(op, 'name') ?? str(op, 'libraryId'),
    graph
  }
  const description = optStr(op, 'description')
  if (description !== undefined) input.description = description
  const previous = optStr(op, 'previousRevisionId')
  if (previous !== undefined) input.previousRevisionId = previous
  const publishedAt = optStr(op, 'publishedAt')
  if (publishedAt !== undefined) input.publishedAt = publishedAt
  else input.publishedAt = FIXED_NOW
  const assetNodeIds = optStrList(op, 'assetNodeIds')
  if (assetNodeIds !== undefined) input.assetNodeIds = assetNodeIds
  return input
}

function historyState(ctx: Ctx): any {
  const undo = ctx.editor.undo
  return {
    canUndo: undo.canUndo,
    canRedo: undo.canRedo,
    undoLabel: undo.undoLabel ?? null,
    redoLabel: undo.redoLabel ?? null
  }
}

function graphState(ctx: Ctx): any {
  const nodes = [...ctx.graph.getAllNodes()].map((node) => ({
    id: node.id,
    type: node.type,
    name: node.name ?? null,
    parentId: node.parentId ?? null,
    width: node.width,
    height: node.height,
    x: node.x,
    y: node.y,
    componentId: node.componentId ?? null,
    componentKey: node.componentKey ?? null,
    librarySource: node.librarySource
      ? {
          libraryId: node.librarySource.identity.libraryId,
          revisionId: node.librarySource.identity.revisionId,
          assetKey: node.librarySource.identity.assetKey,
          readOnly: node.librarySource.readOnly
        }
      : null,
    text: node.text ?? null
  }))
  return {
    nodes,
    enabledLibraries: [...ctx.graph.enabledLibraries.values()],
    currentPageId: ctx.editor.state.currentPageId
  }
}

function serviceState(service: LibraryService): any {
  return {
    catalogSource: service.catalogSource,
    summaries: service.summaries.value,
    enabledAssets: service.enabledAssets.value.map((entry) => ({
      ...entry,
      asset: normalizeAsset(entry.asset)
    })),
    updates: service.updates.value.map(normalizeUpdate),
    updateImpacts: service.updateImpacts.value,
    missing: service.missing.value
  }
}

function resolveRefs(value: unknown, results: unknown[]): unknown {
  if (typeof value === 'string') {
    const match = /^\$r(\d+)(?:\.([A-Za-z0-9_]+))?$/.exec(value)
    if (!match) return value
    const index = Number(match[1])
    if (index >= results.length) fail(`no result ${index}`)
    const base = results[index]
    if (!match[2]) return base
    return base && typeof base === 'object' ? (base as Record<string, unknown>)[match[2]] : undefined
  }
  if (Array.isArray(value)) return value.map((item) => resolveRefs(item, results))
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {}
    for (const [key, item] of Object.entries(value)) out[key] = resolveRefs(item, results)
    return out
  }
  return value
}

async function insertComponentOp(ctx: Ctx, op: Op): Promise<unknown> {
  const service = serviceOf(ctx, str(op, 'service'))
  const input = objectField(op, 'input')
  const insert: any = {
    libraryId: str(input, 'libraryId'),
    assetKey: str(input, 'assetKey')
  }
  const revisionId = optStr(input, 'revisionId')
  if (revisionId !== undefined) insert.revisionId = revisionId
  const parentId = optStr(input, 'parentId')
  if (parentId !== undefined) insert.parentId = parentId
  const x = optNumberArg(input, 'x')
  if (x !== undefined) insert.x = x
  const y = optNumberArg(input, 'y')
  if (y !== undefined) insert.y = y
  if (input.variantValues !== undefined)
    insert.variantValues = objectField(input, 'variantValues')
  return service.insertComponent(insert)
}

async function runScript(script: Op): Promise<any> {
  const ops = script.ops
  if (!Array.isArray(ops)) fail('"ops" must be a list')
  const cycle = ++scriptCounter
  pinDate()
  // Reset the shared preferences and UI state for this script.
  writeLibraryCatalogSource('local')
  for (const id of writtenPriorityIds) {
    try {
      writeLibraryPriority(id, 0)
    } catch {
      // an id with a non-number priority is left as is; the next write replaces it
    }
  }
  closeLibraryReview()
  publishLibraryDialogOpen.value = false
  storageHarness.providerId = ''
  storageHarness.complete = false
  storageHarness.adapterAvailable = true
  storageHarness.objects = null

  let idCounter = 0
  const graph = new SceneGraph(() => `0:${++idCounter}`)
  const editor = createEditor({ graph })
  const ctx: Ctx = {
    graph,
    editor,
    revisions: new Map(),
    catalogs: new Map(),
    stores: new Map(),
    localDbs: new Map(),
    services: new Map(),
    plans: new Map(),
    groups: new Map(),
    cacheSlots: new Map(),
    dbPrefix: `case${cycle}`,
    dbCounter: 0,
    sourceCounter: 0
  }

  const results: unknown[] = []
  for (const op of ops as Op[]) {
    if (typeof op !== 'object' || op === null || Array.isArray(op))
      fail('an operation must be an object')
    const resolved = resolveRefs(op, results) as Op
    const name = str(resolved, 'op')
    results.push(await runOp(ctx, name, resolved, cycle))
  }
  return results
}

async function runOp(ctx: Ctx, name: string, op: Op, _cycle: number): Promise<unknown> {
  switch (name) {
    case 'createNode': {
      const type = str(op, 'type')
      const parent = optStr(op, 'parent') ?? ctx.graph.getPages()[0].id
      const overrides = op.overrides === undefined ? {} : objectField(op, 'overrides')
      const node = ctx.graph.createNode(type as never, parent, overrides as never)
      return node.id
    }
    case 'updateNode': {
      const id = str(op, 'id')
      ctx.graph.updateNode(id, objectField(op, 'changes') as never)
      return undefined
    }
    case 'graphState':
      return graphState(ctx)
    case 'historyState':
      return historyState(ctx)
    case 'undo': {
      ctx.editor.undo.undo()
      await new Promise((resolve) => setTimeout(resolve, 15))
      return undefined
    }
    case 'redo': {
      ctx.editor.undo.redo()
      await new Promise((resolve) => setTimeout(resolve, 15))
      return undefined
    }
    case 'createRevision': {
      const as = str(op, 'as')
      const assets = op.assets
      if (!Array.isArray(assets)) fail('"assets" must be a list')
      const graph = buildSourceGraph(ctx, assets as Op[])
      const input: any = {
        libraryId: str(op, 'libraryId'),
        name: optStr(op, 'name') ?? str(op, 'libraryId'),
        graph,
        publishedAt: optStr(op, 'publishedAt') ?? FIXED_NOW
      }
      const description = optStr(op, 'description')
      if (description !== undefined) input.description = description
      const previous = optStr(op, 'previousRevisionId')
      if (previous !== undefined) input.previousRevisionId = previous
      const revision = await createLibraryRevision(input)
      ctx.revisions.set(as, revision)
      return manifestClone(revision)
    }
    case 'memoryCatalogCreate': {
      ctx.catalogs.set(str(op, 'as'), new MemoryLibraryCatalog())
      return undefined
    }
    case 'localCatalogCreate': {
      const ctx2 = ctx
      ctx2.catalogs.set(str(op, 'as'), localCatalog(ctx, optStr(op, 'databaseName') ?? 'pairdraw-libraries'))
      return undefined
    }
    case 'storageCatalogCreate': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      ctx.catalogs.set(str(op, 'as'), new StorageLibraryCatalog(store as never))
      return undefined
    }
    case 'routedCreate': {
      const local = localCatalog(ctx, optStr(op, 'databaseName') ?? 'pairdraw-libraries')
      ctx.catalogs.set(str(op, 'as'), new RoutedLibraryCatalog(local))
      return undefined
    }
    case 'objectStoreCreate': {
      ctx.stores.set(str(op, 'as'), new MemoryObjects())
      return undefined
    }
    case 'storeConfig': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      if ('fail' in op) store.fail = op.fail === null ? null : str(op, 'fail')
      if ('staleEtags' in op) store.staleEtags = boolField(op, 'staleEtags')
      if ('hasGetObjectValue' in op) store.setHasGetObjectValue(boolField(op, 'hasGetObjectValue'))
      return undefined
    }
    case 'storePutRaw': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      store.values.set(str(op, 'key'), new TextEncoder().encode(str(op, 'text')))
      return undefined
    }
    case 'storeCorrupt': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      const key = str(op, 'key')
      const bytes = store.values.get(key)
      if (!bytes) return false
      const before = new TextDecoder().decode(bytes)
      const after = before.replace(str(op, 'find'), str(op, 'replace'))
      store.values.set(key, new TextEncoder().encode(after))
      return before !== after
    }
    case 'storePutRevisionRaw': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      const key = `pairdraw/libraries/${str(op, 'libraryId')}/revisions/${str(op, 'revisionId')}.json`
      store.values.set(key, new TextEncoder().encode(str(op, 'text')))
      return undefined
    }
    case 'storeCorruptRevision': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      const key = `pairdraw/libraries/${str(op, 'libraryId')}/revisions/${str(op, 'revisionId')}.json`
      const bytes = store.values.get(key)
      if (!bytes) return false
      const before = new TextDecoder().decode(bytes)
      const after = before.replace(str(op, 'find'), str(op, 'replace'))
      store.values.set(key, new TextEncoder().encode(after))
      return before !== after
    }
    case 'storePutOversizeRevision': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      const key = `pairdraw/libraries/${str(op, 'libraryId')}/revisions/${str(op, 'revisionId')}.json`
      store.values.set(key, new Uint8Array(50 * 1024 * 1024 + 1))
      return undefined
    }
    case 'storeObjects': {
      const store = ctx.stores.get(str(op, 'store'))
      if (!store) fail('no store')
      return [...store.values.keys()]
    }
    case 'catalogList': {
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      return catalog.listLibraries()
    }
    case 'catalogGet': {
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      const revisionId = optStr(op, 'revisionId')
      const revision = await catalog.getRevision(str(op, 'libraryId'), revisionId)
      return manifestClone(revision)
    }
    case 'catalogPublish': {
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      const input = buildPublishInput(ctx, op)
      const revision = await catalog.publishRevision(input)
      const as = optStr(op, 'as')
      if (as) ctx.revisions.set(as, revision)
      return manifestClone(revision)
    }
    case 'localCacheRevision': {
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      if (!(catalog instanceof LocalLibraryCatalog)) fail('catalog is not local')
      const revision = revisionOf(ctx, str(op, 'revision'))
      const updateLatest = boolField(op, 'updateLatest', true)
      await catalog.cacheRevision(revision, updateLatest)
      return undefined
    }
    case 'routedSource': {
      const catalog = catalogOf(ctx, str(op, 'routed'))
      if (!(catalog instanceof RoutedLibraryCatalog)) fail('catalog is not routed')
      return catalog.source
    }
    case 'routedUseLocal': {
      const catalog = catalogOf(ctx, str(op, 'routed'))
      if (!(catalog instanceof RoutedLibraryCatalog)) fail('catalog is not routed')
      catalog.useLocal()
      return undefined
    }
    case 'routedUseStorage': {
      const catalog = catalogOf(ctx, str(op, 'routed'))
      if (!(catalog instanceof RoutedLibraryCatalog)) fail('catalog is not routed')
      catalog.useStorage(catalogOf(ctx, str(op, 'remote')))
      return undefined
    }
    case 'cacheUntilRejection': {
      const slotName = str(op, 'slot')
      let slot = ctx.cacheSlots.get(slotName)
      if (!slot) {
        slot = {}
        ctx.cacheSlots.set(slotName, slot)
      }
      const steps = op.steps
      if (!Array.isArray(steps)) fail('"steps" must be a list')
      const out: unknown[] = []
      for (const step of steps as Op[]) {
        const load = () =>
          step.error !== undefined
            ? Promise.reject(new Error(str(step, 'error')))
            : Promise.resolve(step.value)
        try {
          out.push({ ok: await cacheUntilRejection(slot, load) })
        } catch (error) {
          out.push({
            error: error instanceof Error ? error.message : String(error),
            error_type: error instanceof Error && error.name ? error.name : 'Error'
          })
        }
      }
      return out
    }
    case 'readLibraryCatalogSource':
      return readLibraryCatalogSource()
    case 'writeLibraryCatalogSource': {
      const source = str(op, 'source')
      writeLibraryCatalogSource(source as LibraryCatalogSource)
      return undefined
    }
    case 'readLibraryPriority':
      return readLibraryPriority(str(op, 'libraryId'))
    case 'writeLibraryPriority': {
      const libraryId = str(op, 'libraryId')
      const priority = numberArg(op, 'priority')
      writeLibraryPriority(libraryId, priority)
      writtenPriorityIds.add(libraryId)
      return undefined
    }
    case 'activeStorageLibraryCatalog': {
      storageHarness.providerId = optStr(op, 'providerId') ?? ''
      storageHarness.complete = boolField(op, 'complete', false)
      storageHarness.adapterAvailable = boolField(op, 'adapterAvailable', true)
      const store = ctx.stores.get(optStr(op, 'objects') ?? '')
      storageHarness.objects = store ?? null
      const catalog = activeStorageLibraryCatalog()
      const as = optStr(op, 'as')
      if (as) ctx.catalogs.set(as, catalog)
      return catalog.constructor.name
    }
    case 'restoreCatalogSource': {
      const service = serviceOf(ctx, str(op, 'service'))
      const source = str(op, 'source') as LibraryCatalogSource
      const factory = op.factory
      restoreLibraryCatalogSource(
        service,
        source,
        () => {
          if (factory && typeof factory === 'object' && factory.error !== undefined)
            throw new Error(str(factory, 'error'))
          return catalogOf(ctx, str(factory, 'catalog'))
        }
      )
      return service.catalogSource
    }
    case 'serviceCreate': {
      const as = str(op, 'as')
      const catalogName = optStr(op, 'catalog')
      const service = catalogName
        ? new LibraryService(catalogOf(ctx, catalogName))
        : new LibraryService()
      ctx.services.set(as, service)
      return undefined
    }
    case 'useLibraryService': {
      const service = useLibraryService()
      return { catalogSource: service.catalogSource }
    }
    case 'serviceBindEditor': {
      const service = serviceOf(ctx, str(op, 'service'))
      service.bindEditor(ctx.editor as never)
      return undefined
    }
    case 'serviceCatalogSource':
      return serviceOf(ctx, str(op, 'service')).catalogSource
    case 'serviceUseLocal': {
      serviceOf(ctx, str(op, 'service')).useLocalCatalog()
      return undefined
    }
    case 'serviceUseStorage': {
      const service = serviceOf(ctx, str(op, 'service'))
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      service.useStorageCatalog(catalog)
      return undefined
    }
    case 'serviceListLibraries':
      return serviceOf(ctx, str(op, 'service')).listLibraries()
    case 'serviceListComponents': {
      const service = serviceOf(ctx, str(op, 'service'))
      const input: any = {}
      const nameValue = optStr(op, 'name')
      if (nameValue !== undefined) input.name = nameValue
      const libraryId = optStr(op, 'libraryId')
      if (libraryId !== undefined) input.libraryId = libraryId
      if (op.enabledOnly !== undefined) input.enabledOnly = boolField(op, 'enabledOnly')
      const assets = await service.listComponents(input)
      return assets.map((entry) => ({ ...entry, asset: normalizeAsset(entry.asset) }))
    }
    case 'serviceSetPriority': {
      const service = serviceOf(ctx, str(op, 'service'))
      const libraryId = str(op, 'libraryId')
      service.setPriority(libraryId, numberArg(op, 'priority'))
      writtenPriorityIds.add(libraryId)
      return undefined
    }
    case 'serviceInsert':
      return insertComponentOp(ctx, op)
    case 'serviceInsertOutcome':
      try {
        return { ok: await insertComponentOp(ctx, op) }
      } catch (error) {
        return { error: error instanceof Error ? error.message : String(error), error_type: errorType(error) }
      }
    case 'serviceRefresh': {
      await serviceOf(ctx, str(op, 'service')).refresh(ctx.editor as never)
      return undefined
    }
    case 'serviceRefreshUpdates': {
      await serviceOf(ctx, str(op, 'service')).refreshUpdates(ctx.editor as never)
      return undefined
    }
    case 'serviceEnable': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.enable(ctx.editor as never, str(op, 'libraryId'), optStr(op, 'revisionId'))
      return undefined
    }
    case 'serviceDisable': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.disable(ctx.editor as never, str(op, 'libraryId'))
      return undefined
    }
    case 'serviceMaterialize': {
      const service = serviceOf(ctx, str(op, 'service'))
      const result = await service.materialize(
        ctx.editor as never,
        str(op, 'libraryId'),
        str(op, 'revisionId'),
        str(op, 'assetKey')
      )
      return materializedValue(result)
    }
    case 'serviceGetRevision': {
      const service = serviceOf(ctx, str(op, 'service'))
      const revision = await service.getRevision(str(op, 'libraryId'), optStr(op, 'revisionId'))
      return manifestClone(revision)
    }
    case 'serviceApplyUpdate': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyUpdate(ctx.editor as never, str(op, 'libraryId'))
      return undefined
    }
    case 'serviceApplyInstanceUpdate': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyInstanceUpdate(ctx.editor as never, str(op, 'instanceId'))
      return undefined
    }
    case 'serviceGetUpdateGroups': {
      const service = serviceOf(ctx, str(op, 'service'))
      const groups = await service.getUpdateGroups(ctx.editor as never)
      const as = optStr(op, 'as')
      if (as) ctx.groups.set(as, groups)
      return groups
    }
    case 'serviceScopeGroups': {
      const service = serviceOf(ctx, str(op, 'service'))
      const groups = scopeLibraryUpdateGroups(ctx.editor as never, groupsOf(ctx, op.groups), boolField(op, 'allPages', false))
      const as = optStr(op, 'as')
      if (as) ctx.groups.set(as, groups)
      return groups
    }
    case 'serviceApplyAllUpdates': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyAllUpdates(ctx.editor as never)
      return undefined
    }
    case 'serviceApplyUpdateGroups': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyUpdateGroups(ctx.editor as never, groupsOf(ctx, op.groups), optStr(op, 'label'))
      return undefined
    }
    case 'serviceApplyInstanceIdsUpdate': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyInstanceIdsUpdate(
        ctx.editor as never,
        str(op, 'libraryId'),
        str(op, 'assetKey'),
        strList(op, 'instanceIds'),
        optStr(op, 'label')
      )
      return undefined
    }
    case 'serviceApplyAssetUpdate': {
      const service = serviceOf(ctx, str(op, 'service'))
      await service.applyAssetUpdate(ctx.editor as never, str(op, 'libraryId'), str(op, 'assetKey'))
      return undefined
    }
    case 'serviceRelink': {
      const service = serviceOf(ctx, str(op, 'service'))
      return service.relink(ctx.editor as never, str(op, 'fromLibraryId'), str(op, 'toLibraryId'))
    }
    case 'serviceDiscoverPublication': {
      const service = serviceOf(ctx, str(op, 'service'))
      const result = await service.discoverPublicationChanges(ctx.editor as never)
      return {
        publication: result.publication,
        changes: result.changes.map(normalizeChange)
      }
    }
    case 'servicePublishSelected': {
      const service = serviceOf(ctx, str(op, 'service'))
      const input: any = {
        libraryId: str(op, 'libraryId'),
        name: str(op, 'name'),
        selectedAssetKeys: new Set(strList(op, 'selectedAssetKeys'))
      }
      const description = optStr(op, 'description')
      if (description !== undefined) input.description = description
      return manifestClone(await service.publishSelected(ctx.editor as never, input))
    }
    case 'servicePublish': {
      const service = serviceOf(ctx, str(op, 'service'))
      let assetNodeIds = optStrList(op, 'assetNodeIds')
      const selectKeys = optStrList(op, 'selectKeys')
      if (selectKeys !== undefined) {
        const selected = new Set(selectKeys)
        assetNodeIds = [...ctx.graph.getAllNodes()]
          .filter((node) => selected.has(node.id) || selected.has(node.componentKey ?? ''))
          .map((node) => node.id)
      }
      const input: any = {
        libraryId: str(op, 'libraryId'),
        name: str(op, 'name'),
        graph: ctx.graph
      }
      if (assetNodeIds !== undefined) input.assetNodeIds = assetNodeIds
      const description = optStr(op, 'description')
      if (description !== undefined) input.description = description
      const previous = optStr(op, 'previousRevisionId')
      if (previous !== undefined) input.previousRevisionId = previous
      const publishedAt = optStr(op, 'publishedAt')
      if (publishedAt !== undefined) input.publishedAt = publishedAt
      return manifestClone(await service.publish(input))
    }
    case 'serviceState': {
      const service = serviceOf(ctx, str(op, 'service'))
      return serviceState(service)
    }
    case 'materializeFixture': {
      const revision = revisionOf(ctx, str(op, 'revision'))
      const result = materializeLibraryAsset(ctx.graph, revision, str(op, 'assetKey'))
      return materializedValue(result)
    }
    case 'findMissingLibraries':
      return findMissingLibraries(ctx.graph, new Set(strList(op, 'available')))
    case 'planLibraryRelink': {
      const revision = revisionOf(ctx, str(op, 'targetRevision'))
      const plan = planLibraryRelink(ctx.graph, str(op, 'fromLibraryId'), revision.manifest)
      const as = optStr(op, 'as')
      if (as) ctx.plans.set(as, { plan, revisionId: revision.manifest.revisionId })
      return plan
    }
    case 'planRelinkedInstances': {
      const entry = ctx.plans.get(str(op, 'plan'))
      if (!entry) fail('no plan')
      const revisionId = optStr(op, 'revisionId') ?? entry.revisionId
      return planRelinkedInstances(ctx.graph, entry.plan, revisionId)
    }
    case 'relinkMissingLibrary': {
      const revision = revisionOf(ctx, str(op, 'targetRevision'))
      const result = relinkMissingLibrary({
        editor: ctx.editor as never,
        fromLibraryId: str(op, 'fromLibraryId'),
        revision,
        materialize: (assetKeys: string[]) => {
          const before = new Set(ctx.graph.nodes.keys())
          for (const key of assetKeys) materializeLibraryAsset(ctx.graph, revision, key)
          return [...ctx.graph.getAllNodes()]
            .filter((node) => {
              if (before.has(node.id)) return false
              const parent = node.parentId ? ctx.graph.getNode(node.parentId) : undefined
              return !parent || before.has(parent.id)
            })
            .map((node) => node.id)
        }
      })
      return result
    }
    case 'unlessMissing': {
      const catalog = catalogOf(ctx, str(op, 'catalog'))
      const libraryId = str(op, 'libraryId')
      const revisionId = optStr(op, 'revisionId')
      return unlessMissing(
        catalog.getRevision(libraryId, revisionId).then((revision: any) => manifestClone(revision))
      )
    }
    case 'pageIdForNode':
      return pageIdForNode(ctx.editor as never, str(op, 'nodeId'))
    case 'scopeLibraryUpdateGroups':
      return scopeLibraryUpdateGroups(
        ctx.editor as never,
        groupsOf(ctx, op.groups),
        boolField(op, 'allPages', false)
      )
    case 'openLibraryReview': {
      openLibraryReview({
        libraryId: str(op, 'libraryId'),
        assetKey: str(op, 'assetKey'),
        instanceIds: strList(op, 'instanceIds'),
        initialInstanceId: str(op, 'initialInstanceId')
      })
      return undefined
    }
    case 'libraryReviewRequest':
      return libraryReviewRequest.value
    case 'closeLibraryReview':
      closeLibraryReview()
      return undefined
    case 'openPublishLibraryDialog':
      openPublishLibraryDialog()
      return undefined
    case 'publishLibraryDialogOpen':
      return publishLibraryDialogOpen.value
    default:
      fail(`unknown op ${name}`)
  }
}

function errorType(error: unknown): string {
  return error instanceof Error && error.name ? error.name : 'Error'
}

export async function runAppLibrariesScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script', error_type: 'SyntaxError' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed))
    return JSON.stringify({ error: 'invalid script', error_type: 'SyntaxError' })
  try {
    const results = await runScript(parsed as Op)
    return encode(results)
  } catch (error) {
    return JSON.stringify({
      error: error instanceof Error ? error.message : String(error),
      error_type: errorType(error)
    })
  }
}
