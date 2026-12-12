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
} from '../../../packages/core/src/library/serialization.ts'
import { validateLibraryRevision } from '../../../packages/core/src/library/validation.ts'
import { createLibraryRevision } from '../../../packages/core/src/library/revision.ts'
import { canonicalLibraryNode } from '../../../packages/core/src/library/snapshot.ts'
import { checkNode } from '../scene-graph/types/check.ts'
import {
  librarySummarySchema,
  storedLibraryLatestManifestSchema,
  storedLibraryRevisionSchema
} from '../../../packages/core/src/library/schema.ts'
import { decode, encode } from '../scene-graph/core/codec.ts'

type Op = Record<string, unknown>

function opValue(op: Op, key: string): unknown {
  if (!(key in op)) throw new Error(`"${key}" is required`)
  return decode(op[key])
}

function parse(schema: v.GenericSchema, value: unknown): string {
  const result = v.safeParse(schema, value)
  return encode(result.success ? { success: true, output: result.output } : { success: false })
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
      default:
        throw new Error(`unknown op "${String(op.op)}"`)
    }
  }
  return JSON.stringify(results)
}
