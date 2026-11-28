import { nextGraphemeBoundary, previousGraphemeBoundary } from '#core/text/graphemes'

/**
 * Why `start..end` is not a range a person could select, or null. Indices are UTF-16 code units,
 * and an edge inside one user-perceived character (a surrogate pair, a join emoji, a combining
 * mark) is refused rather than snapped, so a caller learns the index to use; the message names the
 * character's own edges.
 */
export function textRangeError(text: string, start: number, end: number): string | null {
  if (!Number.isInteger(start) || !Number.isInteger(end)) {
    return `start and end must be whole UTF-16 indices (got ${start} and ${end})`
  }
  if (start < 0) return 'start must not be negative'
  if (start >= end) return 'start must be before end'
  if (end > text.length) {
    return `end ${end} is past the text's ${text.length} characters`
  }
  for (const [label, index] of [
    ['start', start],
    ['end', end]
  ] as const) {
    if (index === 0 || index === text.length) continue
    if (nextGraphemeBoundary(text, index - 1) === index) continue
    const before = previousGraphemeBoundary(text, index)
    const after = nextGraphemeBoundary(text, index - 1)
    return `${label} ${index} is inside the character from ${before} to ${after}; use ${before} or ${after}`
  }
  return null
}
