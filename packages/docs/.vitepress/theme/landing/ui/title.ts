/** Bricolage Grotesque at its drawn tracking: the average letter in ems. */
const LETTER = 0.46
/** Inter stands in for Cyrillic, and is wider. */
const CYRILLIC_LETTER = 0.57
const SPACE = 0.18

const measure = (word: string): number =>
  Array.from(word).length * (/\p{Script=Cyrillic}/u.test(word) ? CYRILLIC_LETTER : LETTER)

function lines(words: string[], width: number): number {
  let count = 1
  let used = 0
  for (const word of words) {
    const wide = measure(word)
    if (wide > width) return Infinity
    if (used > 0 && used + SPACE + wide > width) {
      count++
      used = wide
    } else used += (used > 0 ? SPACE : 0) + wide
  }
  return count
}

/** The size of a title: as drawn, or smaller where a language needs more room for it. */
export function titleSize(title: string, drawn: number, width: number, most: number): number {
  const words = title.split(/\s+/)
  let size = drawn
  while (size > 24 && lines(words, width / size) > most) size -= 2
  return size
}
