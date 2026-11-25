/** The most source a paste reads: 200 000 characters of JSX or HTML. */
export const MAX_CODE_LENGTH = 200_000

/** What a pasted source is written in, which decides how its layers are built. */
export type PasteCodeKind = 'jsx' | 'html'

/** Detection's answer for source longer than a paste reads. */
export const CODE_TOO_LARGE = 'too-large'

/** What detection says about a text: the code it holds, or that it is past the size a paste reads. */
export type CodeDetection = PasteCodeKind | typeof CODE_TOO_LARGE

const ELEMENT = /<([A-Za-z][\w.:-]*)(?:\s[^<>]*)?\/?>/
const CLOSING = /<\/([A-Za-z][\w.:-]*)\s*>/
const SELF_CLOSING = /<([A-Za-z][\w.:-]*)(?:\s[^<>]*)?\/>/
const FRAGMENT = /<>[\s\S]*<\/>/
/** A source that names a component, an export, or an arrow body, rather than plain markup. */
const JSX_SOURCE =
  /\b(?:className\s*=|export\s+(?:default|function|const)\b|=>|function\s+[A-Z_a-z]\w*\s*\()/

/** The end of a paste too long to read whole, where its closing markup still is. */
const STRUCTURE_TAIL = 4096

/** The kind of code a trimmed text draws, or null when it draws no element. */
function looksLikeCode(trimmed: string, tail: string): PasteCodeKind | null {
  if (!ELEMENT.test(trimmed)) return null
  if (
    !CLOSING.test(trimmed) &&
    !SELF_CLOSING.test(trimmed) &&
    !FRAGMENT.test(trimmed) &&
    !CLOSING.test(tail)
  ) {
    return null
  }
  if (!trimmed.startsWith('<')) {
    // Markup with code around it is a component; anything else without a return is markup.
    if (!/\breturn\b|\bimport\b|\bexport\b/.test(trimmed)) return null
    return 'jsx'
  }
  return JSX_SOURCE.test(trimmed) ? 'jsx' : 'html'
}

/**
 * What a pasted text is: JSX or TSX when it names components or inline props, HTML when it is
 * markup alone, `too-large` when it is either but longer than a paste reads, and nothing when it
 * draws no element, so ordinary text keeps pasting as text.
 */
export function detectCode(text: string): CodeDetection | null {
  // A paste past the size a paste reads is only scanned up to that size, so its length bounds work;
  // the tail still decides whether markup is closed, since the cut can land inside an element.
  const tooLarge = text.length > MAX_CODE_LENGTH
  const limited = tooLarge ? text.slice(0, MAX_CODE_LENGTH) : text
  const trimmed = limited.trim()
  const tail = tooLarge ? text.slice(-STRUCTURE_TAIL) : ''
  const kind = trimmed.length > 0 ? looksLikeCode(trimmed, tail) : null
  if (!kind) return null
  return tooLarge ? CODE_TOO_LARGE : kind
}

/**
 * The code a pasted text holds, or null when it is not code or is past the size a paste reads;
 * `detectCode` says which of the two refused it.
 */
export function detectCodeText(text: string): PasteCodeKind | null {
  const detection = detectCode(text)
  return detection === CODE_TOO_LARGE ? null : detection
}
