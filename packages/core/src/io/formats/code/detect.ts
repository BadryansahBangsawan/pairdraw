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
/** A markup paste that uses JSX-only syntax rather than plain HTML. */
const JSX_MARKUP =
  /\bclassName\s*=|\{[^<>\n]*=>|\b(?:export\s+(?:default|function|const)\b|function\s+[A-Z_a-z]\w*\s*\()/

/** Module or component syntax that distinguishes JSX source from prose containing tags. */
const IMPORT_STATEMENT =
  /^\s*import\s+(?:['"]|(?:type\s+)?(?:[A-Za-z_$][\w$]*|\*\s+as\s+[A-Za-z_$][\w$]*|\{[^}]*\})(?:\s*,\s*(?:\*\s+as\s+[A-Za-z_$][\w$]*|\{[^}]*\}))?\s+from\s+['"])/m
const EXPORT_STATEMENT =
  /^\s*export\s+(?:default\b|async\s+function\b|function\b|const\b|let\b|var\b|class\b|type\b|interface\b|\{|\*)/m
const FUNCTION_DECLARATION =
  /^\s*(?:async\s+)?function\s+[A-Za-z_$][\w$]*\s*(?:<[^>\n]*>\s*)?\(/m
const VARIABLE_DECLARATION = /^\s*(?:const|let|var)\s+[A-Za-z_$][\w$]*\s*(?:=|:)/m
const RETURN_MARKUP = /^\s*return\s*(?:\(\s*)?</m
const INLINE_RETURN_MARKUP = /\breturn\s*(?:\(\s*)?</
const ARROW_BODY = /=>\s*(?:\(|<|\{)/
const BARE_ARROW_MARKUP = /^(?:async\s+)?\([^)]*\)\s*=>\s*(?:\(\s*)?</

/** The end of a paste too long to read whole, where its closing markup still is. */
const STRUCTURE_TAIL = 4096

function hasFragment(trimmed: string, tail: string): boolean {
  const open = trimmed.indexOf('<>')
  if (open === -1) return false
  return trimmed.indexOf('</>', open + 2) !== -1 || tail.includes('</>')
}

function hasComponentCode(trimmed: string): boolean {
  if (
    IMPORT_STATEMENT.test(trimmed) ||
    EXPORT_STATEMENT.test(trimmed) ||
    FUNCTION_DECLARATION.test(trimmed) ||
    RETURN_MARKUP.test(trimmed) ||
    BARE_ARROW_MARKUP.test(trimmed)
  ) {
    return true
  }
  return (
    VARIABLE_DECLARATION.test(trimmed) &&
    (ARROW_BODY.test(trimmed) || INLINE_RETURN_MARKUP.test(trimmed))
  )
}

/** The kind of code a trimmed text draws, or null when it draws no element. */
function looksLikeCode(trimmed: string, tail: string): PasteCodeKind | null {
  if (!ELEMENT.test(trimmed)) return null
  const fragment = hasFragment(trimmed, tail)
  if (!CLOSING.test(trimmed) && !SELF_CLOSING.test(trimmed) && !fragment && !CLOSING.test(tail)) {
    return null
  }
  if (!trimmed.startsWith('<')) {
    return hasComponentCode(trimmed) ? 'jsx' : null
  }
  if (fragment || JSX_MARKUP.test(trimmed)) return 'jsx'
  return 'html'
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
