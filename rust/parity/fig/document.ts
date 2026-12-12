// Driver for the document exports whose TS form keeps readers, maps and callbacks: each wraps
// the original into a value the recorder can compare (records in, records out).
import { resolveDocumentBindingReferences as resolveReferences } from '../../../packages/fig/src/document/bindings/references'
import { inheritComponentPropertyDefinitions as inheritDefinitions } from '../../../packages/fig/src/document/property-inheritance'

export function resolveDocumentBindingReferences(changes: unknown): unknown {
  const diagnostics: unknown[] = []
  const out = resolveReferences(changes as never, (diagnostic) => {
    diagnostics.push(diagnostic)
  })
  return { changes: out, diagnostics }
}

export function inheritComponentPropertyDefinitions(changes: unknown, index: unknown): unknown {
  const map = new Map(index as never)
  const owned = structuredClone(changes) as never
  inheritDefinitions(owned, map as never)
  return owned
}
