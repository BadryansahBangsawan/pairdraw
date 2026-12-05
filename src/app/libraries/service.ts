import { markRaw, shallowRef } from 'vue'

import { reapplyInstanceComponentProperties } from '@pairdraw/core'
import {
  materializeLibraryAsset,
  ensureLibraryAssetKeys,
  libraryUpdateImpact,
  libraryAssetKeyForComponent,
  planOutdatedLibraryInstances,
  planLibraryInstanceUpdates,
  summarizeLibraryUpdate,
  createSelectiveLibraryRevision,
  discoverPublishableLibraryChanges,
  readSourceLibraryPublication,
  writeSourceLibraryPublication,
  type ComponentLibraryRevision,
  type LibraryCatalog,
  type LibrarySummary,
  type LibraryUpdateImpact,
  type LibraryUpdateSummary,
  type PublishLibraryInput,
  type LibraryAssetChange
} from '@pairdraw/core/library'
import type {
  ComponentCatalog,
  ComponentCatalogInsertInput,
  ComponentCatalogLibraryAsset
} from '@pairdraw/core/tools'
import type { EnabledLibraryBinding } from '@pairdraw/scene-graph'

import type { EditorStore } from '@/app/editor/session'
import { restoreLibraryCatalogSource } from '@/app/libraries/catalog/active-storage'
import { IncludingBuiltinCatalog } from '@/app/libraries/catalog/builtin'
import { LocalLibraryCatalog } from '@/app/libraries/catalog/local'
import { RoutedLibraryCatalog, type LibraryCatalogSource } from '@/app/libraries/catalog/routed'
import {
  readLibraryPriority,
  writeLibraryCatalogSource,
  writeLibraryPriority
} from '@/app/libraries/preferences'
import {
  findMissingLibraries,
  relinkMissingLibrary,
  unlessMissing,
  type LibraryRelinkResult,
  type MissingLibrary
} from '@/app/libraries/relink'
import { pageIdForNode, type LibraryAssetUpdateGroup } from '@/app/libraries/update-groups'

export type EnabledLibraryAsset = ComponentCatalogLibraryAsset

export class LibraryService implements ComponentCatalog {
  readonly #catalog: LibraryCatalog
  readonly #routedCatalog: RoutedLibraryCatalog | null
  readonly #summaries = shallowRef<LibrarySummary[]>([])
  readonly #enabledAssets = shallowRef<EnabledLibraryAsset[]>([])
  readonly #updates = shallowRef<LibraryUpdateSummary[]>([])
  readonly #updateImpacts = shallowRef(new Map<string, LibraryUpdateImpact>())
  readonly #missing = shallowRef<MissingLibrary[]>([])
  readonly #revisionCache = new Map<string, ComponentLibraryRevision>()
  #activeEditor: EditorStore | null = null

  constructor(catalog?: LibraryCatalog) {
    if (catalog) {
      this.#catalog = markRaw(new IncludingBuiltinCatalog(catalog))
      this.#routedCatalog = catalog instanceof RoutedLibraryCatalog ? catalog : null
    } else {
      const routed = new RoutedLibraryCatalog(new LocalLibraryCatalog())
      this.#catalog = markRaw(new IncludingBuiltinCatalog(routed))
      this.#routedCatalog = routed
    }
  }

  get catalogSource(): LibraryCatalogSource {
    return this.#routedCatalog?.source ?? 'local'
  }

  useLocalCatalog(): void {
    this.#routedCatalog?.useLocal()
    writeLibraryCatalogSource('local')
  }

  useStorageCatalog(catalog: LibraryCatalog): void {
    this.#routedCatalog?.useStorage(catalog)
    writeLibraryCatalogSource('storage')
  }

  get summaries() {
    return this.#summaries
  }

  get enabledAssets() {
    return this.#enabledAssets
  }

  get updates() {
    return this.#updates
  }

  get updateImpacts() {
    return this.#updateImpacts
  }

  /** Enabled libraries the catalog cannot provide, from the last refresh. */
  get missing() {
    return this.#missing
  }

  async listLibraries(): Promise<LibrarySummary[]> {
    this.#summaries.value = await this.#catalog.listLibraries()
    return this.#summaries.value
  }

  async listComponents(input: {
    name?: string
    libraryId?: string
    enabledOnly?: boolean
  }): Promise<EnabledLibraryAsset[]> {
    const normalizedName = input.name?.trim().toLowerCase()
    const libraries = await this.#catalog.listLibraries()
    const assets: EnabledLibraryAsset[] = []
    for (const summary of libraries) {
      if (input.libraryId && input.libraryId !== summary.libraryId) continue
      const revision = await this.#getRevision(summary.libraryId, summary.latestRevisionId)
      const binding = this.#activeEditor?.graph.enabledLibraries.get(summary.libraryId)
      if (input.enabledOnly && !binding?.enabled) continue
      assets.push(
        ...revision.manifest.assets
          .filter((asset) => !normalizedName || asset.name.toLowerCase().includes(normalizedName))
          .map((asset) => ({
            libraryId: summary.libraryId,
            libraryName: summary.name,
            revisionId: revision.manifest.revisionId,
            asset,
            enabled: binding?.enabled ?? false,
            priority: readLibraryPriority(summary.libraryId)
          }))
      )
    }
    return assets.sort((left, right) => right.priority - left.priority)
  }

  setPriority(libraryId: string, priority: number): void {
    writeLibraryPriority(libraryId, priority)
  }

  bindEditor(editor: EditorStore): void {
    this.#activeEditor = editor
  }

  async insertComponent(
    input: ComponentCatalogInsertInput
  ): Promise<{ id: string; componentId: string }> {
    const editor = this.#activeEditor
    if (!editor) throw new Error('No active editor is bound to the library catalog')
    const binding = editor.graph.enabledLibraries.get(input.libraryId)
    const revisionId = input.revisionId ?? (binding?.enabled ? binding.revisionId : undefined)
    if (!revisionId) throw new Error(`Library is not enabled: ${input.libraryId}`)
    const restoreBinding = () => {
      // A pinned revision adds that definition; it does not move the revision the document's
      // library binding names, which later inserts and the update flow read, and it does not
      // re-enable a disabled library. Materialization writes the binding before it can fail, so
      // restore it whether it succeeded or threw.
      if (binding && (binding.revisionId !== revisionId || !binding.enabled)) {
        editor.updateEnabledLibraries((bindings) => bindings.set(input.libraryId, binding))
      }
    }
    const materialized = await this.materialize(
      editor,
      input.libraryId,
      revisionId,
      input.assetKey
    ).finally(restoreBinding)
    let componentId = materialized.componentId
    if (input.variantValues && materialized.componentSetId) {
      const match = editor.findVariantByValues(materialized.componentSetId, input.variantValues)
      if (match) componentId = match.id
    }
    const parentId = input.parentId ?? editor.state.currentPageId
    const id = editor.createInstanceFromComponent(componentId, input.x, input.y, parentId)
    if (!id) throw new Error(`Failed to insert library component: ${input.assetKey}`)
    editor.requestRender()
    return { id, componentId }
  }

  async refresh(editor: EditorStore): Promise<void> {
    this.#activeEditor = editor
    this.#summaries.value = await this.#catalog.listLibraries()
    const available = new Set<string>()
    const assets: EnabledLibraryAsset[] = []
    for (const binding of editor.graph.enabledLibraries.values()) {
      if (!binding.enabled) continue
      // A library, or the revision this document uses, that no catalog can read is missing.
      const revision = await unlessMissing(this.#getRevision(binding.libraryId, binding.revisionId))
      if (!revision) continue
      available.add(binding.libraryId)
      assets.push(
        ...revision.manifest.assets.map((asset) => ({
          libraryId: binding.libraryId,
          libraryName: revision.manifest.name,
          revisionId: binding.revisionId,
          asset,
          enabled: true,
          priority: readLibraryPriority(binding.libraryId)
        }))
      )
    }
    this.#enabledAssets.value = assets
    this.#missing.value = findMissingLibraries(editor.graph, available)
    await this.refreshUpdates(editor)
  }

  async refreshUpdates(editor: EditorStore): Promise<void> {
    const summariesById = new Map(
      this.#summaries.value.map((summary) => [summary.libraryId, summary])
    )
    const updates: LibraryUpdateSummary[] = []
    const impacts = new Map<string, LibraryUpdateImpact>()
    const missing = new Set(this.#missing.value.map((library) => library.libraryId))
    for (const binding of editor.graph.enabledLibraries.values()) {
      if (!binding.enabled || missing.has(binding.libraryId)) continue
      const latestId = summariesById.get(binding.libraryId)?.latestRevisionId
      if (!latestId || latestId === binding.revisionId) continue
      const current = await this.#getRevision(binding.libraryId, binding.revisionId)
      const latest = await this.#getRevision(binding.libraryId, latestId)
      const summary = summarizeLibraryUpdate(current, latest)
      if (summary) {
        updates.push(summary)
        const commonAssets = latest.manifest.assets.filter((asset) =>
          current.manifest.assets.some((previous) => previous.key === asset.key)
        )
        const plans = planLibraryInstanceUpdates(
          editor.graph,
          binding.libraryId,
          binding.revisionId,
          latestId,
          commonAssets
        )
        impacts.set(binding.libraryId, libraryUpdateImpact(plans))
      }
    }
    this.#updates.value = updates
    this.#updateImpacts.value = impacts
  }

  async applyUpdate(editor: EditorStore, libraryId: string): Promise<void> {
    const update = this.#updates.value.find((item) => item.libraryId === libraryId)
    if (!update) return
    const current = await this.#getRevision(libraryId, update.currentRevisionId)
    const latest = await this.#getRevision(libraryId, update.latestRevisionId)
    const previousAssetKeys = new Set(current.manifest.assets.map((asset) => asset.key))
    const updatable = latest.manifest.assets.filter((asset) => previousAssetKeys.has(asset.key))
    const previousBinding = editor.graph.enabledLibraries.get(libraryId)

    let appliedPlans: ReturnType<typeof planLibraryInstanceUpdates> = []
    let createdRootIds: string[] = []
    const applyRevision = () => {
      createdRootIds = this.#materializeAssets(
        editor,
        latest,
        updatable.map((asset) => asset.key)
      )
      appliedPlans = planLibraryInstanceUpdates(
        editor.graph,
        libraryId,
        update.currentRevisionId,
        update.latestRevisionId,
        updatable
      )
      for (const plan of appliedPlans) {
        editor.graph.swapInstanceComponent(plan.instanceId, plan.componentId)
        reapplyInstanceComponentProperties(editor, plan.instanceId)
      }
      editor.updateEnabledLibraries((bindings) =>
        bindings.set(libraryId, { libraryId, revisionId: update.latestRevisionId, enabled: true })
      )
      editor.requestRender()
    }
    const restorePrevious = () => {
      for (const plan of appliedPlans) {
        editor.graph.swapInstanceComponent(plan.instanceId, plan.previousComponentId)
        reapplyInstanceComponentProperties(editor, plan.instanceId)
      }
      for (const rootId of createdRootIds) {
        if (editor.graph.getNode(rootId)) editor.graph.deleteNode(rootId)
      }
      editor.updateEnabledLibraries((bindings) => {
        if (previousBinding) bindings.set(libraryId, previousBinding)
        else bindings.delete(libraryId)
      })
      editor.requestRender()
    }

    applyRevision()
    editor.pushUndoEntry({
      label: 'Update library',
      forward: applyRevision,
      inverse: restorePrevious
    })
    await this.refresh(editor)
  }

  /**
   * Points a missing library's assets at the chosen library's latest revision, as one undoable
   * step; see `relinkMissingLibrary`.
   */
  async relink(
    editor: EditorStore,
    fromLibraryId: string,
    toLibraryId: string
  ): Promise<LibraryRelinkResult> {
    const revision = await this.#getRevision(toLibraryId)
    const result = relinkMissingLibrary({
      editor,
      fromLibraryId,
      revision,
      materialize: (assetKeys) => this.#materializeAssets(editor, revision, assetKeys)
    })
    await this.refresh(editor)
    return result
  }

  async applyInstanceUpdate(editor: EditorStore, instanceId: string): Promise<void> {
    const instance = editor.graph.getNode(instanceId)
    const component =
      instance?.type === 'INSTANCE' && instance.componentId
        ? editor.graph.getNode(instance.componentId)
        : null
    const identity = component?.librarySource?.identity
    if (!identity) return
    const summary = this.#summaries.value.find((item) => item.libraryId === identity.libraryId)
    if (!summary || summary.latestRevisionId === identity.revisionId) return
    const latest = await this.#getRevision(identity.libraryId, summary.latestRevisionId)
    this.#materializeUpdatedAsset(editor, latest, identity.assetKey)
    const plans = planOutdatedLibraryInstances(
      editor.graph,
      latest,
      new Set([identity.assetKey]),
      new Set([instanceId])
    )
    if (plans.length === 0) return
    await this.#applyPlans(editor, plans, `Update ${component.name}`, [identity.libraryId])
    await this.refresh(editor)
  }

  async getRevision(libraryId: string, revisionId?: string): Promise<ComponentLibraryRevision> {
    return this.#getRevision(libraryId, revisionId)
  }

  async getUpdateGroups(editor: EditorStore): Promise<LibraryAssetUpdateGroup[]> {
    const groups: LibraryAssetUpdateGroup[] = []
    for (const summary of this.#summaries.value) {
      const latest = await this.#getRevision(summary.libraryId, summary.latestRevisionId)
      const assets = new Map(latest.manifest.assets.map((asset) => [asset.key, asset]))
      const previousAssetsByRevision = new Map<string, Map<string, string>>()
      const instancesByAsset = new Map<string, string[]>()
      for (const node of editor.graph.getAllNodes()) {
        if (node.type !== 'INSTANCE' || !node.componentId) continue
        const component = editor.graph.getNode(node.componentId)
        const identity = component?.librarySource?.identity
        if (!component || identity?.libraryId !== summary.libraryId) continue
        if (identity.revisionId === summary.latestRevisionId) continue
        const assetKey = libraryAssetKeyForComponent(editor.graph, component.id)
        const latestAsset = assetKey ? assets.get(assetKey) : undefined
        if (!assetKey || !latestAsset) continue
        let previousAssets = previousAssetsByRevision.get(identity.revisionId)
        if (!previousAssets) {
          previousAssets = await this.#assetHashes(summary.libraryId, identity.revisionId)
          previousAssetsByRevision.set(identity.revisionId, previousAssets)
        }
        if (previousAssets.get(assetKey) === latestAsset.contentHash) continue
        const ids = instancesByAsset.get(assetKey) ?? []
        ids.push(node.id)
        instancesByAsset.set(assetKey, ids)
      }
      for (const [assetKey, instanceIds] of instancesByAsset) {
        const asset = assets.get(assetKey)
        if (!asset) continue
        groups.push({
          libraryId: summary.libraryId,
          assetKey,
          name: asset.name,
          instanceIds,
          currentPageCount: instanceIds.filter(
            (instanceId) => pageIdForNode(editor, instanceId) === editor.state.currentPageId
          ).length,
          allPagesCount: instanceIds.length
        })
      }
    }
    return groups
  }

  async #plansForGroups(
    editor: EditorStore,
    groups: LibraryAssetUpdateGroup[]
  ): Promise<ReturnType<typeof planOutdatedLibraryInstances>> {
    const plans: ReturnType<typeof planOutdatedLibraryInstances> = []
    for (const group of groups) {
      const latest = await this.#getRevision(group.libraryId)
      this.#materializeUpdatedAsset(editor, latest, group.assetKey)
      plans.push(
        ...planOutdatedLibraryInstances(
          editor.graph,
          latest,
          new Set([group.assetKey]),
          new Set(group.instanceIds)
        )
      )
    }
    return plans
  }

  async applyAllUpdates(editor: EditorStore): Promise<void> {
    const groups = await this.getUpdateGroups(editor)
    const plans = await this.#plansForGroups(editor, groups)
    if (plans.length === 0) return
    await this.#applyPlans(
      editor,
      plans,
      'Update all library assets',
      groups.map((group) => group.libraryId)
    )
    await this.refresh(editor)
  }

  async applyUpdateGroups(
    editor: EditorStore,
    groups: LibraryAssetUpdateGroup[],
    label = 'Update library assets'
  ): Promise<void> {
    const plans = await this.#plansForGroups(editor, groups)
    if (plans.length === 0) return
    await this.#applyPlans(
      editor,
      plans,
      label,
      groups.map((group) => group.libraryId)
    )
    await this.refresh(editor)
  }

  async applyInstanceIdsUpdate(
    editor: EditorStore,
    libraryId: string,
    assetKey: string,
    instanceIds: string[],
    label = 'Update library instances'
  ): Promise<void> {
    const latest = await this.#getRevision(libraryId)
    this.#materializeUpdatedAsset(editor, latest, assetKey)
    const plans = planOutdatedLibraryInstances(
      editor.graph,
      latest,
      new Set([assetKey]),
      new Set(instanceIds)
    )
    if (plans.length === 0) return
    await this.#applyPlans(editor, plans, label, [libraryId])
    await this.refresh(editor)
  }

  async applyAssetUpdate(editor: EditorStore, libraryId: string, assetKey: string): Promise<void> {
    const summary = this.#summaries.value.find((item) => item.libraryId === libraryId)
    if (!summary) return
    const latest = await this.#getRevision(libraryId, summary.latestRevisionId)
    this.#materializeUpdatedAsset(editor, latest, assetKey)
    const plans = planOutdatedLibraryInstances(editor.graph, latest, new Set([assetKey]))
    if (plans.length === 0) return
    await this.#applyPlans(editor, plans, 'Update library asset', [libraryId])
    await this.refresh(editor)
  }

  /**
   * Swaps outdated instances to their new components as one undoable step. A library's revision
   * binding moves to the latest revision only once no instance of it is left outdated, so a
   * partial update keeps the rest of the library update on offer. Undo and Redo move the
   * binding together with the instances.
   */
  async #applyPlans(
    editor: EditorStore,
    plans: ReturnType<typeof planOutdatedLibraryInstances>,
    label: string,
    libraryIds: string[]
  ): Promise<void> {
    const planned = new Set(plans.map((plan) => plan.instanceId))
    const groups = await this.getUpdateGroups(editor)
    const bindings: {
      libraryId: string
      before: EnabledLibraryBinding
      after: EnabledLibraryBinding
    }[] = []
    for (const libraryId of new Set(libraryIds)) {
      const before = editor.graph.enabledLibraries.get(libraryId)
      const latestId = this.#summaries.value.find(
        (item) => item.libraryId === libraryId
      )?.latestRevisionId
      if (!before || !latestId || before.revisionId === latestId) continue
      const outdatedRemains = groups.some(
        (group) =>
          group.libraryId === libraryId &&
          group.instanceIds.some((instanceId) => !planned.has(instanceId))
      )
      if (!outdatedRemains)
        bindings.push({ libraryId, before, after: { ...before, revisionId: latestId } })
    }
    const setBindings = (key: 'before' | 'after') => {
      editor.updateEnabledLibraries((enabled) => {
        for (const binding of bindings) enabled.set(binding.libraryId, binding[key])
      })
    }
    const apply = () => {
      for (const plan of plans) {
        editor.graph.swapInstanceComponent(plan.instanceId, plan.componentId)
        reapplyInstanceComponentProperties(editor, plan.instanceId)
      }
      setBindings('after')
      editor.requestRender()
    }
    const restore = () => {
      for (const plan of plans) {
        editor.graph.swapInstanceComponent(plan.instanceId, plan.previousComponentId)
        reapplyInstanceComponentProperties(editor, plan.instanceId)
      }
      setBindings('before')
      editor.requestRender()
    }
    apply()
    editor.pushUndoEntry({ label, forward: apply, inverse: restore })
  }

  async discoverPublicationChanges(editor: EditorStore): Promise<{
    publication: ReturnType<typeof readSourceLibraryPublication>
    changes: LibraryAssetChange[]
  }> {
    const publication = readSourceLibraryPublication(editor.graph)
    if (!publication) return { publication: null, changes: [] }
    const previous = await this.#getRevision(publication.libraryId, publication.revisionId)
    const { changes } = await discoverPublishableLibraryChanges(previous, editor.graph)
    return { publication, changes }
  }

  async publishSelected(
    editor: EditorStore,
    input: {
      libraryId: string
      name: string
      description?: string
      selectedAssetKeys: ReadonlySet<string>
    }
  ): Promise<ComponentLibraryRevision> {
    const publication = readSourceLibraryPublication(editor.graph)
    let revision: ComponentLibraryRevision
    if (publication) {
      const previous = await this.#getRevision(publication.libraryId, publication.revisionId)
      revision = await createSelectiveLibraryRevision({
        previous,
        sourceGraph: editor.graph,
        selectedAssetKeys: input.selectedAssetKeys,
        name: input.name,
        description: input.description
      })
      revision = await this.#catalog.publishRevision({
        libraryId: revision.manifest.libraryId,
        name: revision.manifest.name,
        graph: revision.graph,
        assetNodeIds: revision.manifest.assets.map((asset) => asset.sourceNodeId),
        previousRevisionId: revision.manifest.previousRevisionId,
        description: revision.manifest.description,
        publishedAt: revision.manifest.publishedAt
      })
    } else {
      revision = await this.publish({
        libraryId: input.libraryId,
        name: input.name,
        graph: editor.graph,
        description: input.description,
        assetNodeIds: [...editor.graph.getAllNodes()]
          .filter(
            (node) =>
              input.selectedAssetKeys.has(node.id) ||
              input.selectedAssetKeys.has(node.componentKey ?? '')
          )
          .map((node) => node.id)
      })
    }
    writeSourceLibraryPublication(editor.graph, {
      libraryId: revision.manifest.libraryId,
      revisionId: revision.manifest.revisionId,
      name: revision.manifest.name,
      catalogSource: this.catalogSource
    })
    this.#revisionCache.set(
      this.#revisionCacheKey(revision.manifest.libraryId, revision.manifest.revisionId),
      revision
    )
    this.#summaries.value = await this.#catalog.listLibraries()
    return revision
  }

  async publish(input: PublishLibraryInput): Promise<ComponentLibraryRevision> {
    ensureLibraryAssetKeys(input.graph, input.assetNodeIds)
    const revision = await this.#catalog.publishRevision(input)
    this.#revisionCache.set(
      this.#revisionCacheKey(input.libraryId, revision.manifest.revisionId),
      revision
    )
    this.#summaries.value = await this.#catalog.listLibraries()
    return revision
  }

  async enable(editor: EditorStore, libraryId: string, revisionId?: string): Promise<void> {
    const revision = await this.#getRevision(libraryId, revisionId)
    editor.updateEnabledLibraries((bindings) =>
      bindings.set(libraryId, {
        libraryId,
        revisionId: revision.manifest.revisionId,
        enabled: true
      })
    )
    await this.refresh(editor)
  }

  async disable(editor: EditorStore, libraryId: string): Promise<void> {
    editor.updateEnabledLibraries((bindings) => {
      const binding = bindings.get(libraryId)
      if (binding) bindings.set(libraryId, { ...binding, enabled: false })
    })
    await this.refresh(editor)
  }

  async materialize(editor: EditorStore, libraryId: string, revisionId: string, assetKey: string) {
    const revision = await this.#getRevision(libraryId, revisionId)
    const result = this.#materializeAsset(editor, revision, assetKey)
    editor.requestRender()
    return result
  }

  /**
   * Each asset's content hash in a revision. A revision the catalog no longer has has none, so
   * its assets' latest versions are offered as updates.
   */
  async #assetHashes(libraryId: string, revisionId: string): Promise<Map<string, string>> {
    const revision = await unlessMissing(this.#getRevision(libraryId, revisionId))
    return new Map(revision?.manifest.assets.map((asset) => [asset.key, asset.contentHash]))
  }

  /** Copies a revision's assets into the document and returns the roots it created. */
  #materializeAssets(
    editor: EditorStore,
    revision: ComponentLibraryRevision,
    assetKeys: string[]
  ): string[] {
    const existingNodeIds = new Set(editor.graph.nodes.keys())
    for (const assetKey of assetKeys) this.#materializeAsset(editor, revision, assetKey)
    return [...editor.graph.getAllNodes()]
      .filter((node) => {
        if (existingNodeIds.has(node.id)) return false
        const parent = node.parentId ? editor.graph.getNode(node.parentId) : undefined
        return !parent || existingNodeIds.has(parent.id)
      })
      .map((node) => node.id)
  }

  /** Copies a library asset into the document, which enables its library, and announces that. */
  #materializeAsset(
    editor: EditorStore,
    revision: Parameters<typeof materializeLibraryAsset>[1],
    assetKey: string
  ) {
    return editor.updateEnabledLibraries(() =>
      materializeLibraryAsset(editor.graph, revision, assetKey)
    )
  }

  /**
   * Copies a newer revision's asset into the document for an update, leaving the library's
   * binding where it is until `#applyPlans` decides whether the whole library is up to date.
   */
  #materializeUpdatedAsset(
    editor: EditorStore,
    revision: Parameters<typeof materializeLibraryAsset>[1],
    assetKey: string
  ) {
    const { libraryId } = revision.manifest
    const binding = editor.graph.enabledLibraries.get(libraryId)
    const result = this.#materializeAsset(editor, revision, assetKey)
    if (binding) editor.updateEnabledLibraries((bindings) => bindings.set(libraryId, binding))
    return result
  }

  #revisionCacheKey(libraryId: string, revisionId: string): string {
    return `${libraryId}\u0000${revisionId}`
  }

  async #getRevision(libraryId: string, revisionId?: string): Promise<ComponentLibraryRevision> {
    if (revisionId) {
      const cached = this.#revisionCache.get(this.#revisionCacheKey(libraryId, revisionId))
      if (cached) return cached
    }
    const revision = await this.#catalog.getRevision(libraryId, revisionId)
    this.#revisionCache.set(
      this.#revisionCacheKey(libraryId, revision.manifest.revisionId),
      revision
    )
    return revision
  }
}

let service: LibraryService | undefined

export function useLibraryService(): LibraryService {
  if (!service) {
    service = new LibraryService()
    restoreLibraryCatalogSource(service)
  }
  return service
}
