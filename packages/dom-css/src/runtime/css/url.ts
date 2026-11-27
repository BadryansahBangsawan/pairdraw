/**
 * CSS spellings that a plain text match misses: `\72` is `r`, and a comment splits `url` in two.
 * The styling sandbox decides on the decoded text, so an escaped or commented spelling cannot
 * make it load a resource.
 */
const CSS_ESCAPE = /\\([0-9a-f]{1,6})\s?/gi
const CSS_COMMENT = /\/\*[\s\S]*?\*\//g

/** A stylesheet value with its comments removed and its escapes decoded, as CSS parses it. */
export function decodedCSS(text: string): string {
  return text.replace(CSS_COMMENT, '').replace(CSS_ESCAPE, (_, hex: string) => {
    const code = Number.parseInt(hex, 16)
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : ''
  })
}

/** Whether a declaration or rule loads a picture, in any spelling CSS allows. */
export function mentionsURL(text: string): boolean {
  return /url\s*\(/i.test(decodedCSS(text))
}

/** Whether text can load anything: `url()`, `image-set()`, or a stylesheet import. */
export function mentionsResource(text: string): boolean {
  return /url\s*\(|image-set\s*\(|@import/i.test(decodedCSS(text))
}

/** A declaration list with every part that can load a resource dropped. */
export function withoutResourceDeclarations(text: string): string {
  return decodedCSS(text)
    .replace(/@import[^;{}]*;?/gi, '')
    .split(';')
    .map((part) => part.trim())
    .filter((part) => part.length > 0 && !mentionsResource(part))
    .join('; ')
}

/**
 * A pasted stylesheet with its resource-loading declarations and imports removed, keeping the
 * rules that only style. A block the flat scan cannot take apart is dropped whole.
 */
export function withoutResourceRules(cssText: string): string {
  const cleaned = decodedCSS(cssText)
    .replace(/@import[^;{}]*;?/gi, '')
    .replace(/([^{}]*)\{([^{}]*)\}/g, (_, selector: string, body: string) => {
      const declarations = withoutResourceDeclarations(body)
      return declarations.length > 0 ? `${selector.trim()} { ${declarations} }` : ''
    })
  // Nested at-rules or malformed blocks may survive the flat scan; fail closed rather than leave
  // a spelling the scan did not understand in the styling document.
  return mentionsResource(cleaned) ? '' : cleaned
}
