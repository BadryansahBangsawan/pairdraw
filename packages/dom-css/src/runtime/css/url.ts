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

/** A resource that loads nothing over the network: an inline value or a document fragment. */
const LOCAL_RESOURCE = /^(?:data:|#|about:blank$)/i

export function isLocalResource(value: string): boolean {
  return LOCAL_RESOURCE.test(value.trim())
}

/** Every resource the text names is local, so keeping it cannot fetch anything. */
export function resourcesAreLocal(text: string): boolean {
  const decoded = decodedCSS(text)
  if (/@import/i.test(decoded)) return false
  for (const match of decoded.matchAll(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^)]*))\s*\)/gi)) {
    if (!isLocalResource(match[1] || match[2] || match[3] || '')) return false
  }
  for (const match of decoded.matchAll(/image-set\s*\(([^)]*)\)/gi)) {
    for (const candidate of match[1].matchAll(/"([^"]*)"|'([^']*)'/g)) {
      if (!isLocalResource(candidate[1] || candidate[2] || '')) return false
    }
  }
  return true
}

/**
 * A declaration list split on semicolons outside quotes and parentheses; null when a quote or
 * parenthesis is unclosed, so a malformed style fails closed instead of being cut into fragments.
 */
export function splitDeclarations(text: string): string[] | null {
  const parts: string[] = []
  let start = 0
  let quote = ''
  let depth = 0
  for (let index = 0; index < text.length; index++) {
    const char = text[index]
    if (quote) {
      if (char === '\\') index += 1
      else if (char === quote) quote = ''
      continue
    }
    if (char === '"' || char === "'") quote = char
    else if (char === '(') depth += 1
    else if (char === ')') depth -= 1
    else if (char === ';' && depth === 0) {
      parts.push(text.slice(start, index))
      start = index + 1
    }
  }
  if (quote || depth !== 0) return null
  parts.push(text.slice(start))
  return parts
}

/** A declaration list with every part that can load a resource dropped. */
export function withoutResourceDeclarations(text: string): string {
  const parts = splitDeclarations(decodedCSS(text).replace(/@import[^;{}]*;?/gi, ''))
  if (!parts) return ''
  return parts
    .map((part) => part.trim())
    .filter((part) => part.length > 0 && (!mentionsResource(part) || resourcesAreLocal(part)))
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
  return resourcesAreLocal(cleaned) ? cleaned : ''
}
