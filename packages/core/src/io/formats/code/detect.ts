/** The most source a paste reads: 200 000 characters of JSX or HTML. */
export const MAX_CODE_LENGTH = 200_000

/** What a pasted source is written in, which decides how its layers are built. */
export type PasteCodeKind = 'jsx' | 'html'

const ELEMENT = /<([A-Za-z][\w.:-]*)(?:\s[^<>]*)?\/?>/
const CLOSING = /<\/([A-Za-z][\w.:-]*)\s*>/
const SELF_CLOSING = /<([A-Za-z][\w.:-]*)(?:\s[^<>]*)?\/>/
const FRAGMENT = /<>[\s\S]*<\/>/
/** A source that names a component, an export, or an arrow body, rather than plain markup. */
const JSX_SOURCE =
  /\b(?:className\s*=|export\s+(?:default|function|const)\b|=>|function\s+[A-Z_a-z]\w*\s*\()/

/**
 * What a pasted text is: JSX or TSX when it names components or inline props, HTML when it is
 * markup alone, and nothing when it draws no element, so ordinary text keeps pasting as text.
 */
export function detectCodeText(text: string): PasteCodeKind | null {
  if (text.length === 0 || text.length > MAX_CODE_LENGTH) return null
  const trimmed = text.trim()
  if (!ELEMENT.test(trimmed)) return null
  if (!CLOSING.test(trimmed) && !SELF_CLOSING.test(trimmed) && !FRAGMENT.test(trimmed)) return null
  if (!trimmed.startsWith('<')) {
    // Markup with code around it is a component; anything else without a return is markup.
    if (!/\breturn\b|\bimport\b|\bexport\b/.test(trimmed)) return null
    return 'jsx'
  }
  return JSX_SOURCE.test(trimmed) ? 'jsx' : 'html'
}
