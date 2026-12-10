/**
 * Parity driver for `siblingOrderKeys` (`packages/scene-graph/src/order-keys.ts:122`):
 * calls `siblingOrderKeys(sourceKeys)` when `suffix` is omitted and
 * `siblingOrderKeys(sourceKeys, { suffix: () => suffix })` when `suffix` is provided.
 */
import { siblingOrderKeys } from '../../../packages/scene-graph/src/order-keys.ts'

/** `siblingOrderKeys(sourceKeys, suffix === undefined ? undefined : { suffix: () => suffix })`. */
export function siblingOrderKeysWith(
  sourceKeys: ReadonlyArray<string | null | undefined>,
  suffix?: string
): string[] {
  return suffix === undefined
    ? siblingOrderKeys(sourceKeys)
    : siblingOrderKeys(sourceKeys, { suffix: () => suffix })
}
