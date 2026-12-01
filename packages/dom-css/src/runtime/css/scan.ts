/** Where a CSS scan stopped, and the quote or parenthesis it left open. */
export interface CSSScan {
  /** The index whose visit asked to stop, or -1 when the text ended first. */
  stop: number
  quote: boolean
  depth: number
}

/**
 * Visits each character outside quotes with its parenthesis depth after the character, so a
 * caller can find a matching parenthesis or split at a top-level separator. An escaped character
 * inside a quote is skipped, as CSS reads it.
 */
export function scanCSS(
  text: string,
  from: number,
  visit: (character: string, index: number, depth: number) => boolean | undefined
): CSSScan {
  let quote = ''
  let depth = 0
  for (let index = from; index < text.length; index++) {
    const character = text[index]
    if (quote) {
      if (character === '\\') index += 1
      else if (character === quote) quote = ''
      continue
    }
    if (character === '"' || character === "'") {
      quote = character
      continue
    }
    if (character === '(') {
      depth += 1
      continue
    }
    if (character === ')') depth -= 1
    if (visit(character, index, depth)) return { stop: index, quote: quote !== '', depth }
  }
  return { stop: -1, quote: quote !== '', depth }
}

/** The index of the `)` closing a function whose arguments start at `from`, or -1 when unclosed. */
export function closingParen(css: string, from: number): number {
  return scanCSS(css, from, (_character, _index, depth) => depth < 0).stop
}
