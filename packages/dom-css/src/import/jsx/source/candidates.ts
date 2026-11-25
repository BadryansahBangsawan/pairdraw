import type { DesignNode } from '#dom-css/types'

/** Variants whose utility draws nothing in a layer, so the whole class goes. */
const LAYERLESS_VARIANTS = new Set([
  'before',
  'after',
  'placeholder',
  'file',
  'marker',
  'selection'
])

/** The utilities a class list names, with one base utility per class and its variant count. */
export function tailwindUtilities(classes: Iterable<string>): {
  candidates: string[]
  variantsStripped: number
} {
  const candidates = new Set<string>()
  let variantsStripped = 0
  for (const token of classes) {
    if (!token) continue
    const base = baseUtility(token)
    if (base === null) continue
    if (base.variant) variantsStripped += 1
    candidates.add(base.name)
  }
  return { candidates: [...candidates], variantsStripped }
}

/** `md:hover:bg-slate-50` → `bg-slate-50`; `before:content-['*']` → nothing. */
export function baseUtility(token: string): { name: string; variant: boolean } | null {
  const variants: string[] = []
  let depth = 0
  let start = 0
  for (let index = 0; index < token.length; index++) {
    const character = token[index]
    if (character === '[') depth++
    else if (character === ']') depth = Math.max(0, depth - 1)
    else if (character === ':' && depth === 0) {
      variants.push(token.slice(start, index))
      start = index + 1
    }
  }
  const utility = token.slice(start)
  if (variants.length === 0) return { name: token, variant: false }
  if (variants.some((variant) => LAYERLESS_VARIANTS.has(variant))) return null
  if (!utility || utility.startsWith('[')) return null
  return { name: utility, variant: true }
}

/** The classes an element names; an element with no classes names none. */
function classText(attrs: Record<string, string | undefined>): string {
  return attrs.class ?? ''
}

/**
 * The Tailwind utilities pasted markup names, with the base utility kept from every variant
 * (`md:flex-row` asks for `flex-row` here), so a paste styles the same at any canvas width.
 */
export function tailwindCandidates(nodes: readonly DesignNode[]): {
  candidates: string[]
  variantsStripped: number
} {
  const classes: string[] = []
  const visit = (node: DesignNode): void => {
    if (node.type !== 'element') return
    classes.push(...classText(node.attrs).split(/\s+/))
    for (const child of node.children) visit(child)
  }
  for (const node of nodes) visit(node)
  return tailwindUtilities(classes)
}
