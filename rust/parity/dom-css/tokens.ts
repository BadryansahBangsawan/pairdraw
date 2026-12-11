/**
 * Parity driver for the css-tree exports of `packages/dom-css/src/tokens/`:
 * `parseFeatureCondition` (`conditions.ts`), and `readCustomProperties`, `modeConditionName`
 * and `modeConditionKey` (`custom-properties.ts`). The four are the ones an earlier lane kept
 * in TypeScript with `--keep` (css-tree 3.2.1); this driver is their data-only root.
 *
 * `undefined` is returned as `null` so both sides compare JSON.
 */
import {
  parseFeatureCondition as parseFeatureConditionOriginal,
  type FeatureCondition
} from '../../../packages/dom-css/src/tokens/conditions.ts'
import {
  modeConditionKey as modeConditionKeyOriginal,
  modeConditionName as modeConditionNameOriginal,
  readCustomProperties as readCustomPropertiesOriginal,
  type CustomPropertySheet
} from '../../../packages/dom-css/src/tokens/custom-properties.ts'

export interface AttributeInput {
  name: string
  value: string
}

/** `parseFeatureCondition(css)`, with `undefined` as `null`. */
export function parseFeatureCondition(css: string): FeatureCondition | null {
  return parseFeatureConditionOriginal(css) ?? null
}

/** `readCustomProperties(css)`. */
export function readCustomProperties(css: string): CustomPropertySheet {
  return readCustomPropertiesOriginal(css)
}

/** `modeConditionName(condition, attribute)`, with `undefined` as `null`. */
export function modeConditionName(
  condition: string,
  attribute: AttributeInput | null
): unknown {
  // The source returns `attribute.value` for any truthy attribute, whatever its type, so the
  // result is `unknown`; `undefined` becomes `null`.
  return modeConditionNameOriginal(condition, attribute ?? undefined) ?? null
}

/** `modeConditionKey(condition)`. */
export function modeConditionKey(condition: string): string {
  return modeConditionKeyOriginal(condition)
}
