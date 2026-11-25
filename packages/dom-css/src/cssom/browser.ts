/**
 * The browser's own CSS object model, in place of `@acemir/cssom`.
 *
 * That package's browser build only defines a global on a script, so Vite's optimizer emits a
 * dependency with no ESM exports and the app fails to boot. `vite/aliases.ts` points the package
 * here for the app's module graph; Node and headless runs keep the package.
 *
 * A constructable stylesheet answers `parse` synchronously in the browsers the app supports, and
 * its rule lists are converted to arrays because the readers recurse with `Array.isArray`.
 */
import type { CSSStyleDeclarationLike, CSSStyleRuleLike } from './types'

interface RuleLike {
  selectorText?: string
  style?: CSSStyleDeclarationLike
  cssRules?: RuleLike[]
  [key: string]: unknown
}

interface SheetLike {
  replaceSync(cssText: string): void
  readonly cssRules: ArrayLike<RuleLike>
}

type SheetConstructor = new () => SheetLike

/** The browser's `CSSStyleSheet`, when this runtime provides one. */
function browserSheet(): SheetConstructor | undefined {
  const Constructor: unknown = Reflect.get(globalThis, 'CSSStyleSheet')
  // A DOM constructor is a function; the cast names the shape the browser guarantees for it.
  return typeof Constructor === 'function' ? (Constructor as SheetConstructor) : undefined
}

/** The browser's `CSSStyleSheet`, or a clear failure on a runtime without one. */
function sheetConstructor(): SheetConstructor {
  const Constructor = browserSheet()
  if (!Constructor) throw new Error('This runtime has no constructable CSSStyleSheet')
  return Constructor
}

/** A rule as the package returned it: a style rule keeps its declaration, a group an array. */
function plainRule(rule: RuleLike): RuleLike {
  if ('style' in rule && rule.style && typeof rule.selectorText === 'string') {
    return { selectorText: rule.selectorText, style: rule.style } satisfies CSSStyleRuleLike
  }
  if ('cssRules' in rule && rule.cssRules) {
    return { ...rule, cssRules: Array.from(rule.cssRules, plainRule) }
  }
  return rule
}

/** `@acemir/cssom`'s `parse`, answered by the browser's parser. */
export function parse(cssText: string): { cssRules: RuleLike[] } {
  const sheet = new (sheetConstructor())()
  sheet.replaceSync(cssText)
  return { cssRules: Array.from(sheet.cssRules, plainRule) }
}

/**
 * The constructor the dynamic fallback in `behaviours/states/css.ts` destructures. In a browser
 * that reached that fallback the class is already absent, so the browser path never uses it.
 */
export const CSSStyleSheet = browserSheet()
