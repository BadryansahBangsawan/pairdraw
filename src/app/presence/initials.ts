const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' })

/**
 * Up to two initials for an avatar, or `?` when the name has none. Each initial is a whole
 * user-perceived character, so an emoji or astral letter is never split in half.
 */
export function initials(name: string): string {
  return (
    name
      .split(' ')
      .flatMap((w) => {
        const first = graphemes.segment(w)[Symbol.iterator]().next().value?.segment
        return first ? [first.toUpperCase()] : []
      })
      .slice(0, 2)
      .join('') || '?'
  )
}
