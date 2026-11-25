/** The declarations a stylesheet keeps: one import names a file the paste does not carry. */
const IMPORT = /^\s*@import\b.*$/gm

export interface CodeStylesheet {
  css: string
  importsDropped: number
}

/**
 * The stylesheet a paste styles with: the document's tokens first, then the paste's own CSS, with
 * `@import` rules left out because they name files the paste does not bring with it.
 */
export function codeStylesheet(parts: Array<string | undefined>): CodeStylesheet {
  let importsDropped = 0
  const kept = parts
    .filter((part): part is string => Boolean(part?.trim()))
    .map((part) =>
      part.replace(IMPORT, () => {
        importsDropped += 1
        return ''
      })
    )
  return { css: kept.join('\n'), importsDropped }
}
