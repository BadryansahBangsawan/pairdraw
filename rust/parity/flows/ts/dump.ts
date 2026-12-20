/**
 * The canonical document dump (`flows/SCHEMA.md`, "Canonical document dump").
 *
 * Both sides feed `canonicalDump` the `tree` and `node` RPC results (`pairdraw tree --json`,
 * `pairdraw node --json`) plus the selected node ids, and compare the returned bytes.
 */

export interface TreeEntry {
  id: string
  name: string
  type: string
  x: number
  y: number
  width: number
  height: number
  children?: TreeEntry[]
}

export interface NodeDetail {
  id: string
  [key: string]: unknown
}

/** A document comment thread reduced to deterministic fields for the canonical dump. */
export interface CommentSummary {
  pageId: string
  nodeId: string | null
  x: number
  y: number
  offsetX: number
  offsetY: number
  resolved: boolean
  text: string
  replies: string[]
}

export interface RawDocument {
  page: { id: string; name: string; type?: string }
  tree: TreeEntry[]
  nodes: NodeDetail[]
  selection?: string[]
  comments?: CommentSummary[]
}

const FLOAT_SCALE = 1e4

/** Dates and clock fields a loader or writer stamps; never part of the document's content. */
const TIMESTAMP_KEYS: Record<string, true> = {
  createdAt: true,
  created_at: true,
  updatedAt: true,
  updated_at: true,
  modifiedAt: true,
  modified_at: true,
  exportedAt: true,
  exported_at: true,
  savedAt: true,
  saved_at: true,
  lastModified: true,
  lastModifiedAt: true,
  timestamp: true
}

/** Reference keys whose string value is a node id and is rewritten through the id map. */
const ID_KEYS: Record<string, true> = { id: true, parentId: true, nodeId: true, pageId: true }

type JsonObject = Record<string, unknown>

function isObject(value: unknown): value is JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function roundFloat(value: number): number {
  if (!Number.isFinite(value)) return value
  const rounded = Math.round(value * FLOAT_SCALE) / FLOAT_SCALE
  return Object.is(rounded, -0) ? 0 : rounded
}

function parseCreationId(id: string): { session: string; local: number } | null {
  const match = /^(.*):(\d+)$/.exec(id)
  if (!match) return null
  return { session: match[1] ?? '', local: Number(match[2]) }
}

/**
 * Ids in creation order: the page, then every `session:local` id sorted by the local creation
 * counter, then ids without a counter (`.pen` names) in tree document order, then any remaining
 * selection ids in string order. The tree pre-order is not creation order: a node can be created
 * before its parent (component children) or moved under a later node.
 */
function collectIds(raw: RawDocument): string[] {
  const ordered: string[] = []
  const seen = new Set<string>()
  const add = (id: string): void => {
    if (seen.has(id)) return
    seen.add(id)
    ordered.push(id)
  }
  add(raw.page.id)

  const treeOrder: string[] = []
  const all = new Set<string>()
  const walkTree = (entries: TreeEntry[]): void => {
    for (const entry of entries) {
      treeOrder.push(entry.id)
      all.add(entry.id)
      if (entry.children) walkTree(entry.children)
    }
  }
  walkTree(raw.tree)
  for (const node of raw.nodes) all.add(node.id)
  for (const id of raw.selection ?? []) all.add(id)

  const counted: Array<{ id: string; session: string; local: number }> = []
  for (const id of all) {
    if (seen.has(id)) continue
    const parsed = parseCreationId(id)
    if (parsed) counted.push({ id, ...parsed })
  }
  // Cross-session nodes (pasted from another graph) can share a local counter; tree order breaks
  // that tie deterministically, since a random session id would not.
  const treeRank = new Map(treeOrder.map((id, index) => [id, index]))
  counted.sort((a, b) => {
    if (a.local !== b.local) return a.local - b.local
    const rankA = treeRank.get(a.id) ?? Number.MAX_SAFE_INTEGER
    const rankB = treeRank.get(b.id) ?? Number.MAX_SAFE_INTEGER
    if (rankA !== rankB) return rankA - rankB
    if (a.session !== b.session) return a.session < b.session ? -1 : 1
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
  })
  for (const entry of counted) add(entry.id)
  for (const id of treeOrder) add(id)
  for (const id of [...all].sort()) add(id)
  return ordered
}

function remapIds(raw: RawDocument, ordered: string[]): Map<string, string> {
  const ids = new Map(ordered.map((id, index) => [id, `n${index + 1}`]))
  // A `.pen` loader mints a fresh session for the page in every process, so a node read by its
  // own `node --json` process names a page id the `pages --json` process never saw. Both sides
  // alias a page-typed parent to the canonical page id.
  const pageCanonical = ids.get(raw.page.id) ?? 'n1'
  for (const node of raw.nodes) {
    const parent = node.parent
    if (!isObject(parent)) continue
    if (parent.type !== 'PAGE' && parent.type !== 'CANVAS') continue
    if (typeof parent.id !== 'string') continue
    if (!ids.has(parent.id)) ids.set(parent.id, pageCanonical)
  }
  return ids
}

function idOrder(canonicalId: unknown): number {
  if (typeof canonicalId !== 'string') return Number.MAX_SAFE_INTEGER
  const match = /^n(\d+)$/.exec(canonicalId)
  return match ? Number(match[1]) : Number.MAX_SAFE_INTEGER
}

function normalize(value: unknown, ids: Map<string, string>, key?: string): unknown {
  if (typeof value === 'number') return roundFloat(value)
  if (typeof value === 'string') {
    if (key !== undefined && ID_KEYS[key]) return ids.get(value) ?? value
    return value
  }
  if (Array.isArray(value)) return value.map((item) => normalize(item, ids))
  if (isObject(value)) {
    const out: JsonObject = {}
    for (const childKey of Object.keys(value).sort()) {
      if (TIMESTAMP_KEYS[childKey]) continue
      const child = value[childKey]
      if (child === undefined) continue
      out[childKey] = normalize(child, ids, childKey)
    }
    return out
  }
  return value
}

/** Canonical JSON text of a document: ids remapped in creation order, floats to 1e-4, keys sorted, timestamps removed. */
export function canonicalDump(raw: RawDocument): string {
  const ids = remapIds(raw, collectIds(raw))
  const page = normalize({ id: raw.page.id, name: raw.page.name }, ids)
  const tree = normalize(raw.tree, ids)
  const nodes = (normalize(raw.nodes, ids) as JsonObject[]).sort((a, b) => idOrder(a.id) - idOrder(b.id))
  const selection = [...new Set(raw.selection ?? [])]
    .map((id) => ids.get(id) ?? id)
    .sort((a, b) => idOrder(a) - idOrder(b) || (a < b ? -1 : a > b ? 1 : 0))
  const canonical: Record<string, unknown> = { page, tree, nodes, selection }
  if (raw.comments && raw.comments.length > 0) {
    canonical.comments = normalize(raw.comments, ids)
  }
  return `${JSON.stringify(canonical, null, 2)}\n`
}

/** Every node id in `tree --json` output, in document order. */
export function treeIds(tree: TreeEntry[]): string[] {
  const ids: string[] = []
  const walk = (entries: TreeEntry[]): void => {
    for (const entry of entries) {
      ids.push(entry.id)
      if (entry.children) walk(entry.children)
    }
  }
  walk(tree)
  return ids
}
