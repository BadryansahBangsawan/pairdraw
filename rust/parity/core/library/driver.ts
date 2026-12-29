/**
 * Parity driver for the value-level library revision functions (`packages/core/src/library/`):
 * `encodeStoredLibraryRevision`, `decodeStoredLibraryValue`, and the stored schemas. Inputs are
 * the parity markers for `Map` and `Uint8Array`; the functions receive real values and results
 * are encoded back the same way.
 */
import * as v from 'valibot'

import {
  decodeStoredLibraryValue,
  deserializeLibraryRevision,
  encodeStoredLibraryRevision,
  serializeLibraryRevision
} from '../../../../packages/core/src/library/serialization.ts'
import {
  isLibraryRevisionIntegrityError,
  isLibraryRevisionNotFoundError,
  validateLibraryRevision
} from '../../../../packages/core/src/library/validation.ts'
import { diffLibraryManifests } from '../../../../packages/core/src/library/diff.ts'
import { findLibraryDefinition } from '../../../../packages/core/src/library/definitions.ts'
import {
  duplicateLibraryAssetKeys,
  ensureLibraryAssetKeys,
  existingAssetKey,
  publishableLibraryRoots
} from '../../../../packages/core/src/library/asset-keys.ts'
import {
  readSourceLibraryPublication,
  writeSourceLibraryPublication
} from '../../../../packages/core/src/library/source-publication.ts'
import { remapCopiedReferences } from '../../../../packages/core/src/library/copied-references.ts'
import {
  libraryUpdateImpact,
  planLibraryInstanceUpdates,
  summarizeLibraryUpdate
} from '../../../../packages/core/src/library/update.ts'
import {
  libraryAssetKeyForComponent,
  planOutdatedLibraryInstances
} from '../../../../packages/core/src/library/instance-updates.ts'
import {
  copyLibraryTree,
  libraryDependencyRoots,
  materializeLibraryAsset
} from '../../../../packages/core/src/library/materialize.ts'
import {
  createSelectiveLibraryRevision,
  discoverPublishableLibraryChanges
} from '../../../../packages/core/src/library/selective.ts'
import { MemoryLibraryCatalog } from '../../../../packages/core/src/library/registry.ts'
import { publishBasicsLibrary } from '../../../../packages/core/src/library/builtin/basics.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { createLibraryRevision } from '../../../../packages/core/src/library/revision.ts'
import { canonicalLibraryNode } from '../../../../packages/core/src/library/snapshot.ts'
import { checkNode } from '../../scene-graph/types/check.ts'
import {
  librarySummarySchema,
  storedLibraryLatestManifestSchema,
  storedLibraryRevisionSchema
} from '../../../../packages/core/src/library/schema.ts'
import { decode, encode } from '../../scene-graph/core/codec.ts'

type Op = Record<string, unknown>

const DEFAULT_NOW = '2026-01-01T00:00:00.000Z'

async function withPinnedClock<T>(iso: string, run: () => Promise<T>): Promise<T> {
  const RealDate = Date
  const fixed = new RealDate(iso).getTime()
  class PinnedDate extends RealDate {
    constructor() {
      super(fixed)
    }
    static override now(): number {
      return fixed
    }
  }
  globalThis.Date = PinnedDate as DateConstructor
  try {
    return await run()
  } finally {
    globalThis.Date = RealDate
  }
}

function opValue(op: Op, key: string): unknown {
  if (!(key in op)) throw new Error(`"${key}" is required`)
  return decode(op[key])
}

function parse(schema: v.GenericSchema, value: unknown): string {
  const result = v.safeParse(schema, value)
  return encode(result.success ? { success: true, output: result.output } : { success: false })
}

function revisionGraph(value: unknown): SceneGraph {
  const revision = value as { graph?: unknown; manifest?: unknown } | null | undefined
  return deserializeLibraryRevision({ manifest: revision?.manifest ?? {}, graph: revision?.graph } as never)
    .graph
}

function normalizeWithIds(graph: SceneGraph): {
  swap: (value: unknown) => unknown
  serialized: unknown
} {
  const ids = new Map<string, string>()
  let index = 0
  for (const id of graph.nodes.keys()) ids.set(id, `n${index++}`)
  const swap = (value: unknown): unknown => {
    if (typeof value === 'string') return ids.get(value) ?? value
    if (value instanceof Uint8Array) return value
    if (Array.isArray(value)) return value.map(swap)
    if (value instanceof Map)
      return new Map([...value.entries()].map(([key, item]) => [swap(key), swap(item)]))
    if (value instanceof Set) return new Set([...value].map(swap))
    if (value && typeof value === 'object') {
      const out: Record<string, unknown> = {}
      for (const key of Object.keys(value)) {
        const nextKey = swap(key)
        out[typeof nextKey === 'string' ? nextKey : String(nextKey)] = swap(
          (value as Record<string, unknown>)[key]
        )
      }
      return out
    }
    return value
  }
  const serialized = swap(serializeLibraryRevision({ manifest: {} as never, graph }))
  return { swap, serialized }
}

function stripAsset(asset: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const key of Object.keys(asset)) {
    if (key !== 'sourceNodeId') out[key] = asset[key]
  }
  return out
}

function stripManifest(manifest: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const key of Object.keys(manifest)) {
    if (key === 'assets' && Array.isArray(manifest.assets)) {
      out.assets = (manifest.assets as Record<string, unknown>[]).map(stripAsset)
    } else {
      out[key] = manifest[key]
    }
  }
  return out
}

function stripChange(change: Record<string, unknown>): Record<string, unknown> {
  if (change.kind === 'added' || change.kind === 'removed') {
    return {
      kind: change.kind,
      asset: stripAsset(change.asset as Record<string, unknown>)
    }
  }
  return {
    kind: change.kind,
    previous: stripAsset(change.previous as Record<string, unknown>),
    asset: stripAsset(change.asset as Record<string, unknown>)
  }
}

function revisionSummary(revision: { manifest: Record<string, unknown>; graph: SceneGraph }) {
  return {
    manifest: stripManifest(revision.manifest),
    nodeCount: revision.graph.nodes.size,
    imageCount: revision.graph.images.size
  }
}

function revisionFromValue(value: unknown): { manifest: Record<string, unknown>; graph: SceneGraph } {
  const revision = value as { manifest?: Record<string, unknown>; graph?: unknown }
  return {
    manifest: revision?.manifest ?? {},
    graph: revisionGraph(value)
  }
}

function pairsOf(value: unknown): Map<string, string> {
  if (value === undefined || value === null) return new Map()
  if (value instanceof Map) return value as Map<string, string>
  return new Map(value as [string, string][])
}

export async function runLibraryScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    throw new Error('invalid script JSON')
  }
  if (!Array.isArray(parsed)) throw new Error('script is not a JSON list')
  const results: string[] = []
  for (const raw of parsed) {
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) throw new Error('op is not an object')
    const op = raw as Op
    switch (op.op) {
      case 'deserializeRevision': {
        const revision = opValue(op, 'revision') as never
        deserializeLibraryRevision(revision)
        const input = revision as { graph: Record<string, unknown> }
        const inputGraph = input.graph as {
          rootId: string
          nodes: [string, Record<string, unknown>][]
          images: [string, Uint8Array][]
        }
        results.push(
          encode({
            rootId: inputGraph.rootId,
            nodes: inputGraph.nodes.map(([id, node]) => [
              id,
              {
                type: node.type,
                name: node.name,
                parentId: node.parentId,
                childIds: node.childIds,
                width: node.width,
                height: node.height
              }
            ]),
            images: inputGraph.images.map(([hash, bytes]) => [hash, bytes.byteLength]),
          })
        )
        break
      }
      case 'validateRevision': {
        const revision = opValue(op, 'revision') as never
        const { graph } = deserializeLibraryRevision(revision)
        try {
          await validateLibraryRevision({ manifest: (revision as { manifest: never }).manifest, graph })
          results.push(encode({ ok: true }))
        } catch (error) {
          throw new Error(`LibraryRevisionIntegrityError: ${(error as Error).message}`)
        }
        break
      }
      case 'canonicalCreate': {
        const input = opValue(op, 'input') as {
          graph: never
          assetNodeIds?: string[]
          libraryId: string
          name: string
          previousRevisionId?: string | null
          publishedAt?: string
          description?: string
        }
        const { graph } = deserializeLibraryRevision({ manifest: {}, graph: input.graph } as never)
        const revision = await createLibraryRevision({
          graph,
          assetNodeIds: input.assetNodeIds,
          libraryId: input.libraryId,
          name: input.name,
          previousRevisionId: input.previousRevisionId ?? null,
          publishedAt: input.publishedAt,
          description: input.description
        } as never)
        results.push(
          encode(
            revision.manifest.assets.map((asset) => {
              const node = revision.graph.getNode(asset.sourceNodeId)
              return node ? JSON.stringify(canonicalLibraryNode(revision.graph, node)) : null
            })
          )
        )
        break
      }
      case 'createRevision': {
        const input = opValue(op, 'input') as {
          graph: never
          assetNodeIds?: string[]
          libraryId: string
          name: string
          previousRevisionId?: string | null
          publishedAt?: string
          description?: string
        }
        const { graph } = deserializeLibraryRevision({ manifest: {}, graph: input.graph } as never)
        const revision = await createLibraryRevision({
          graph,
          assetNodeIds: input.assetNodeIds,
          libraryId: input.libraryId,
          name: input.name,
          previousRevisionId: input.previousRevisionId ?? null,
          publishedAt: input.publishedAt,
          description: input.description
        } as never)
        results.push(
          encode({
            manifest: {
              ...revision.manifest,
              assets: revision.manifest.assets.map(
                ({ sourceNodeId: _source, ...asset }) => asset
              )
            },
            nodeCount: revision.graph.nodes.size,
            imageCount: revision.graph.images.size
          })
        )
        break
      }
      case 'republishLibrary': {
        const input = opValue(op, 'input') as Record<string, unknown>
        const first = await createLibraryRevision({
          ...input,
          graph: revisionGraph({ manifest: {}, graph: input.graph })
        } as never)
        const second = await createLibraryRevision({
          ...input,
          graph: first.graph,
          previousRevisionId: first.manifest.revisionId
        } as never)
        results.push(
          encode({
            first: revisionSummary(first),
            second: revisionSummary(second),
            graph: normalizeWithIds(second.graph).serialized
          })
        )
        break
      }
      case 'republishAfterEdit': {
        const firstInput = opValue(op, 'first') as Record<string, unknown>
        const sourceGraph = revisionGraph(opValue(op, 'sourceGraph'))
        const first = await createLibraryRevision({
          ...firstInput,
          graph: revisionGraph({ manifest: {}, graph: firstInput.graph })
        } as never)
        const publishedAt = 'publishedAt' in op ? (opValue(op, 'publishedAt') as string) : undefined
        const description = 'description' in op ? (opValue(op, 'description') as string) : undefined
        const now = 'now' in op ? (opValue(op, 'now') as string) : DEFAULT_NOW
        const selective = await withPinnedClock(now, async () =>
          createSelectiveLibraryRevision({
            previous: first,
            sourceGraph,
            selectedAssetKeys: new Set(opValue(op, 'selectedAssetKeys') as string[]),
            name: opValue(op, 'name') as string,
            description,
            publishedAt
          } as never)
        )
        const republished = await createLibraryRevision({
          graph: selective.graph,
          libraryId: selective.manifest.libraryId,
          name: selective.manifest.name,
          previousRevisionId: selective.manifest.revisionId,
          publishedAt: selective.manifest.publishedAt,
          description: selective.manifest.description,
          assetNodeIds: selective.manifest.assets.map((asset) => asset.sourceNodeId)
        } as never)
        results.push(
          encode({
            first: revisionSummary(first),
            selective: revisionSummary(selective),
            republished: revisionSummary(republished),
            graph: normalizeWithIds(republished.graph).serialized
          })
        )
        break
      }
      case 'roundTripRevision': {
        const revision = opValue(op, 'revision') as {
          graph: { nodes: [string, unknown][] }
        }
        // The typed graph holds only values its field table accepts; the checker rejects the rest
        // with the same error the Rust decoder returns, so both sides throw alike.
        for (const [, node] of revision.graph.nodes) {
          const problem = checkNode(node)
          if (problem) throw new Error(problem)
        }
        results.push(
          encode(serializeLibraryRevision(deserializeLibraryRevision(revision as never)))
        )
        break
      }
      case 'serializeRevision':
        results.push(encode(serializeLibraryRevision(opValue(op, 'revision') as never)))
        break
      case 'encodeStoredRevision':
        results.push(encode(encodeStoredLibraryRevision(opValue(op, 'revision') as never)))
        break
      case 'decodeStoredValue':
        results.push(encode(decodeStoredLibraryValue(opValue(op, 'value'))))
        break
      case 'parseStoredRevisionSchema':
        results.push(parse(storedLibraryRevisionSchema, opValue(op, 'value')))
        break
      case 'parseLibrarySummarySchema':
        results.push(parse(librarySummarySchema, opValue(op, 'value')))
        break
      case 'parseStoredLatestManifestSchema':
        results.push(parse(storedLibraryLatestManifestSchema, opValue(op, 'value')))
        break
      case 'diffLibraryManifests': {
        const previous = opValue(op, 'previous')
        const next = opValue(op, 'next')
        results.push(encode(diffLibraryManifests(previous as never, next as never)))
        break
      }
      case 'summarizeLibraryUpdate': {
        const current = opValue(op, 'current')
        const latest = opValue(op, 'latest')
        results.push(encode(summarizeLibraryUpdate(current as never, latest as never)))
        break
      }
      case 'libraryUpdateImpact': {
        results.push(encode(libraryUpdateImpact(opValue(op, 'updates') as never)))
        break
      }
      case 'planLibraryInstanceUpdates': {
        const graph = revisionGraph(opValue(op, 'graph'))
        const descriptors = opValue(op, 'descriptors')
        results.push(
          encode(
            planLibraryInstanceUpdates(
              graph,
              opValue(op, 'libraryId') as string,
              opValue(op, 'previousRevisionId') as string,
              opValue(op, 'nextRevisionId') as string,
              descriptors as never
            )
          )
        )
        break
      }
      case 'planOutdatedLibraryInstances': {
        const graph = revisionGraph(opValue(op, 'graph'))
        const revision = opValue(op, 'revision')
        const assetKeys = 'assetKeys' in op ? new Set(opValue(op, 'assetKeys') as string[]) : undefined
        const instanceIds =
          'instanceIds' in op ? new Set(opValue(op, 'instanceIds') as string[]) : undefined
        results.push(
          encode(
            planOutdatedLibraryInstances(graph, revision as never, assetKeys, instanceIds)
          )
        )
        break
      }
      case 'libraryAssetKeyForComponent': {
        const graph = revisionGraph(opValue(op, 'graph'))
        results.push(encode(libraryAssetKeyForComponent(graph, opValue(op, 'componentId') as string)))
        break
      }
      case 'findLibraryDefinition': {
        const graph = revisionGraph(opValue(op, 'graph'))
        const node = findLibraryDefinition(
          graph,
          opValue(op, 'libraryId') as string,
          opValue(op, 'assetKey') as string,
          opValue(op, 'revisionId') as string
        )
        results.push(encode(node ? node.id : null))
        break
      }
      case 'libraryDependencyRoots': {
        const revision = revisionFromValue(opValue(op, 'revision'))
        const descriptor = opValue(op, 'descriptor')
        results.push(
          encode(libraryDependencyRoots(revision as never, descriptor as never).map((node) => node.id))
        )
        break
      }
      case 'copyLibraryTree': {
        const source = revisionGraph(opValue(op, 'source'))
        const target = revisionGraph(opValue(op, 'target'))
        const mapped = pairsOf('mapped' in op ? opValue(op, 'mapped') : undefined)
        copyLibraryTree(
          source,
          target,
          opValue(op, 'sourceId') as string,
          opValue(op, 'parentId') as string,
          mapped
        )
        results.push(encode({ graph: normalizeWithIds(target).serialized }))
        break
      }
      case 'remapCopiedReferences': {
        const graph = revisionGraph(opValue(op, 'graph'))
        const mapped = pairsOf('mapped' in op ? opValue(op, 'mapped') : undefined)
        const followTextLinks = 'followTextLinks' in op ? (opValue(op, 'followTextLinks') as boolean) : false
        remapCopiedReferences(graph, mapped, { followTextLinks })
        results.push(encode({ graph: normalizeWithIds(graph).serialized }))
        break
      }
      case 'materializeLibraryAsset': {
        const consumer = revisionGraph(opValue(op, 'consumer'))
        const revision = revisionFromValue(opValue(op, 'revision'))
        const materialized = materializeLibraryAsset(
          consumer,
          revision as never,
          opValue(op, 'assetKey') as string
        )
        const { swap, serialized } = normalizeWithIds(consumer)
        results.push(
          encode({
            result: swap({
              componentId: materialized.componentId,
              componentSetId: materialized.componentSetId,
              pageId: materialized.pageId,
              created: materialized.created
            }),
            graph: serialized,
            enabledLibraries: [...consumer.enabledLibraries]
          })
        )
        break
      }
      case 'publishableLibraryRoots': {
        const graph = revisionGraph(opValue(op, 'graph'))
        results.push(encode(publishableLibraryRoots(graph).map((node) => node.id)))
        break
      }
      case 'existingAssetKey': {
        results.push(encode(existingAssetKey(opValue(op, 'node') as never)))
        break
      }
      case 'ensureLibraryAssetKeys': {
        const graph = revisionGraph(opValue(op, 'graph'))
        const assetNodeIds =
          'assetNodeIds' in op ? (opValue(op, 'assetNodeIds') as string[]) : undefined
        const assignments = ensureLibraryAssetKeys(graph, assetNodeIds)
        const { swap, serialized } = normalizeWithIds(graph)
        results.push(
          encode({
            assignments: swap(assignments),
            graph: serialized
          })
        )
        break
      }
      case 'duplicateLibraryAssetKeys': {
        const graph = revisionGraph(opValue(op, 'graph'))
        results.push(encode(duplicateLibraryAssetKeys(graph)))
        break
      }
      case 'readSourceLibraryPublication': {
        const graph = revisionGraph(opValue(op, 'graph'))
        results.push(encode(readSourceLibraryPublication(graph)))
        break
      }
      case 'writeSourceLibraryPublication': {
        const graph = revisionGraph(opValue(op, 'graph'))
        writeSourceLibraryPublication(graph, opValue(op, 'publication') as never)
        results.push(encode({ graph: normalizeWithIds(graph).serialized }))
        break
      }
      case 'discoverPublishableLibraryChanges': {
        const previous = revisionFromValue(opValue(op, 'previous'))
        const sourceGraph = revisionGraph(opValue(op, 'sourceGraph'))
        const { current, changes } = await discoverPublishableLibraryChanges(
          previous as never,
          sourceGraph
        )
        results.push(
          encode({
            current: revisionSummary(current),
            changes: changes.map((change) => stripChange(change as never))
          })
        )
        break
      }
      case 'createSelectiveLibraryRevision': {
        const previous = revisionFromValue(opValue(op, 'previous'))
        const sourceGraph = revisionGraph(opValue(op, 'sourceGraph'))
        const selectedAssetKeys = new Set(opValue(op, 'selectedAssetKeys') as string[])
        const description = 'description' in op ? (opValue(op, 'description') as string) : undefined
        const publishedAt = 'publishedAt' in op ? (opValue(op, 'publishedAt') as string) : undefined
        const now = 'now' in op ? (opValue(op, 'now') as string) : DEFAULT_NOW
        const revision = await withPinnedClock(now, async () =>
          createSelectiveLibraryRevision({
            previous,
            sourceGraph,
            selectedAssetKeys,
            name: opValue(op, 'name') as string,
            description,
            publishedAt
          } as never)
        )
        results.push(
          encode({
            revision: revisionSummary(revision),
            graph: normalizeWithIds(revision.graph).serialized
          })
        )
        break
      }
      case 'memoryCatalog': {
        const catalog = new MemoryLibraryCatalog()
        const actions = opValue(op, 'actions') as Record<string, unknown>[]
        const now = 'now' in op ? (opValue(op, 'now') as string) : DEFAULT_NOW
        const out: unknown[] = []
        for (const action of actions) {
          try {
            if (action.action === 'list') {
              out.push({ ok: true, value: await catalog.listLibraries() })
            } else if (action.action === 'get') {
              const value = await catalog.getRevision(
                action.libraryId as string,
                action.revisionId as string | undefined
              )
              out.push({ ok: true, value: revisionSummary(value as never) })
            } else if (action.action === 'publish') {
              const input = action.input as Record<string, unknown>
              const revision = await withPinnedClock(now, async () =>
                catalog.publishRevision({
                  ...input,
                  graph: revisionGraph({ manifest: {}, graph: input.graph })
                } as never)
              )
              out.push({ ok: true, value: revisionSummary(revision as never) })
            } else {
              throw new Error(`unknown catalog action ${String(action.action)}`)
            }
          } catch (error) {
            const err = error as Error
            out.push({
              ok: false,
              error: {
                name: err.name,
                message: err.message,
                isNotFound: isLibraryRevisionNotFoundError(error),
                isIntegrity: isLibraryRevisionIntegrityError(error)
              }
            })
          }
        }
        results.push(encode(out))
        break
      }
      case 'publishBasicsLibrary': {
        const catalog = new MemoryLibraryCatalog()
        const publishedAt =
          'publishedAt' in op ? (opValue(op, 'publishedAt') as string) : undefined
        const revision = await publishBasicsLibrary(catalog, publishedAt)
        results.push(
          encode({
            revision: revisionSummary(revision as never),
            catalog: await catalog.listLibraries()
          })
        )
        break
      }
      case 'errorPredicates': {
        const out: unknown[] = []
        const pushError = (error: unknown) => {
          const err = error as Error
          out.push({
            name: err instanceof Error ? err.name : typeof error,
            message: err instanceof Error ? err.message : String(error),
            integrity: isLibraryRevisionIntegrityError(error),
            notFound: isLibraryRevisionNotFoundError(error)
          })
        }
        try {
          const revision = opValue(op, 'revision') as { manifest: unknown }
          const graph = revisionGraph(revision)
          await validateLibraryRevision({ manifest: revision.manifest, graph } as never)
          out.push({ name: null, message: null, integrity: false, notFound: false })
        } catch (error) {
          pushError(error)
        }
        try {
          await new MemoryLibraryCatalog().getRevision('missing')
          out.push({ name: null, message: null, integrity: false, notFound: false })
        } catch (error) {
          pushError(error)
        }
        for (const message of [
          'plain',
          'LibraryRevisionNotFoundError: fake',
          'LibraryRevisionIntegrityError: fake'
        ]) {
          try {
            throw new Error(message)
          } catch (error) {
            pushError(error)
          }
        }
        results.push(encode(out))
        break
      }
      default:
        throw new Error(`unknown op "${String(op.op)}"`)
    }
  }
  return JSON.stringify(results)
}
