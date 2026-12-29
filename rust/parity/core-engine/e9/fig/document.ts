/**
 * `figDocumentRead` of the E9 driver (`./io.ts`): `createArchiveDocumentReader` over a file,
 * summed up as the pages, the binding diagnostics, the dependency closure, the prepared records,
 * each page read through the interpreter and the component plan of the pages read. Records and
 * occurrences cross as short hashes; a read that throws is its error text.
 */
import { createHash } from 'node:crypto'

import { createArchiveDocumentReader } from '../../../../../packages/fig/src/document/read.ts'
import { encode } from '../../../scene-graph/core/codec.ts'
import { InvalidOpError } from '../../../scene-graph/core.ts'

const shortHash = (value: unknown) =>
  createHash('sha256').update(encode(value)).digest('hex').slice(0, 12)

/** What `fn` returns, or the text of what it throws. */
function attempt<T>(fn: () => T): T | string {
  try {
    return fn()
  } catch (error) {
    return String(error)
  }
}

export function readDocument(bytes: Uint8Array, pageIdsValue: unknown): string {
  let pageIds: Set<string> | undefined
  if (pageIdsValue !== undefined) {
    if (!Array.isArray(pageIdsValue) || !pageIdsValue.every((id) => typeof id === 'string'))
      throw new InvalidOpError('"pageIds" must be a list of strings')
    pageIds = new Set(pageIdsValue)
  }
  const { reader, records } = createArchiveDocumentReader(bytes.slice().buffer, pageIds)
  const closure = reader.dependencyClosure
  const result: Record<string, unknown> = {
    recordCount: records.length,
    pages: reader.pages,
    bindingDiagnostics: reader.bindingDiagnostics,
    closure: {
      contentIds: [...closure.contentIds],
      ancestorIds: [...closure.ancestorIds],
      missingIds: [...closure.missingIds],
      missingComponentIds: [...closure.missingComponentIds],
      missingSlotContentIds: [...closure.missingSlotContentIds],
      externalPreferredKeys: [...closure.externalPreferredKeys]
    },
    documentRecord: attempt(() => {
      const document = reader.documentRecord
      return document ? shortHash(document) : null
    }),
    resources: attempt(() => reader.resources.map(shortHash)),
    sourceRecords: attempt(() => reader.sourceRecords.map(shortHash))
  }
  const roots: ReturnType<typeof reader.readPage>[] = []
  result.pageReads = reader.pages.map((page) => ({
    id: page.id,
    occurrence: attempt(() => {
      const occurrence = reader.readPage(page.id)
      if (!page.internalOnly) roots.push(occurrence)
      return shortHash(occurrence)
    })
  }))
  result.components = attempt(() =>
    reader.planComponents(roots).map((item) => ({
      sourceId: item.sourceId,
      parentSourceId: item.parentSourceId,
      pageSourceId: item.pageSourceId,
      occurrence: shortHash(item.occurrence)
    }))
  )
  return encode(result)
}
