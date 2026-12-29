/**
 * `ioWriteDocument` of a `.fig` (the script's graph, or an opened one by `opened`) in the E9 driver (`../../e9.ts`): `figFormat.writeDocument`
 * (`exportFigFile`, `io/formats/fig/export/`), which awaits, run on a snapshot of the script's graph
 * taken when the op runs, so the ops after it cannot change what it writes. The result is a
 * placeholder the script's end replaces: the archive's media type and extension and what it
 * decodes to (`parseBufferResult` with `inflatedSchema`), or the error text of a write that
 * throws. ZIP entry times, `meta.json`'s `exported_at` and every compressor's bytes are not
 * compared (ADR-031).
 *
 * The write runs on a snapshot, so what `sceneNodeToKiwi` writes onto live layers (a generated
 * frame's text label) is not seen by the ops after the write, on either side.
 */
import type { SceneGraph } from '../../../../../packages/scene-graph/src/graph.ts'
import { cloneSceneGraphForFigExport } from '../../../../../packages/core/src/kiwi/fig/parse/transfer.ts'
import type { IOFormatAdapter } from '../../../../../packages/core/src/io/types.ts'
import { encode } from '../../../scene-graph/core/codec.ts'
import { type Op, optionalText } from '../../../scene-graph/core.ts'
import { openedNamed } from './open.ts'
import { parseBufferResult } from './io.ts'

export const pendingWrites: Array<Promise<string>> = []

const marker = (index: number) => `"@@fig-write-${index}@@"`

/** A copy of `graph` as the write reads it, sharing no node or table with it. */
function snapshot(graph: SceneGraph): SceneGraph {
  const copy = cloneSceneGraphForFigExport(graph)
  copy.nodes = structuredClone(graph.nodes)
  copy.variables = structuredClone(graph.variables)
  copy.variableCollections = structuredClone(graph.variableCollections)
  copy.annotationCategories = structuredClone(graph.annotationCategories)
  copy.enabledLibraries = structuredClone(graph.enabledLibraries)
  return copy
}

export function deferFigWrite(adapter: IOFormatAdapter, op: Op, graph: SceneGraph): string {
  // `opened` writes a document `figOpenDocument` opened (by name) instead of the script's graph.
  const openedName = optionalText(op, 'opened')
  const copy = snapshot(openedName === undefined ? graph : openedNamed(openedName).graph)
  const documentName = optionalText(op, 'documentName')
  const thumbnailPageId = optionalText(op, 'thumbnailPageId')
  const options = {
    ...(documentName === undefined ? {} : { documentName }),
    ...(thumbnailPageId === undefined ? {} : { thumbnailPageId })
  }
  const index = pendingWrites.length
  pendingWrites.push(
    (async () => {
      try {
        const result = await adapter.writeDocument?.(copy, options)
        if (!result || !(result.data instanceof Uint8Array)) return '{"error":"no data"}'
        return `{"mimeType":${encode(result.mimeType)},"extension":${encode(result.extension)},"archive":${parseBufferResult(result.data, false, true)}}`
      } catch (error) {
        return `{"error":${encode(String(error))}}`
      }
    })()
  )
  return marker(index)
}

/** `out` with every write's placeholder replaced by its result. */
export async function settleFigWrites(out: string): Promise<string> {
  const results = await Promise.all(pendingWrites)
  let text = out
  results.forEach((result, index) => {
    text = text.replace(marker(index), () => result)
  })
  return text
}
