/** The largest file a tab takes. */
export const MAX_BYTES = 200 * 1000 * 1000
export const READABLE = ['.fig', '.pen', '.svg', '.png'] as const

export type FileKind = 'fig' | 'pen' | 'svg' | 'png'

/** Why a file was not opened. */
export type Refusal =
  | { reason: 'big'; size: string }
  /** Within the limit, yet it unpacks to more than a tab holds. */
  | { reason: 'heavy'; size: string }
  | { reason: 'empty' }
  | { reason: 'torn' }
  | { reason: 'type'; type: string }

/** A file's size as the refusal names it. */
export function sizeName(bytes: number): string {
  return bytes < 1e6 ? `${Math.ceil(bytes / 1000)} KB` : `${Math.round(bytes / 1e6)} MB`
}

/** The ending of a name, short enough to print on a card. */
export function endingOf(name: string): string {
  const dot = name.lastIndexOf('.')
  const ending = dot > 0 ? name.slice(dot).toLowerCase() : ''
  return ending.length > 9 ? `${ending.slice(0, 8)}…` : ending
}

function isKind(ending: string): ending is FileKind {
  return ending === 'fig' || ending === 'pen' || ending === 'svg' || ending === 'png'
}

/** What to read a file as, from its name and size alone, or why not to read it. */
export function kindOf(name: string, bytes: number): FileKind | Refusal {
  const ending = endingOf(name)
  const kind = ending.slice(1)
  if (!isKind(kind)) return { reason: 'type', type: ending || name.slice(0, 8) }
  if (bytes === 0) return { reason: 'empty' }
  if (bytes > MAX_BYTES) return { reason: 'big', size: sizeName(bytes) }
  return kind
}
