/**
 * Parity driver for `applyEffectOverrides` (`packages/design-jsx/src/overrides/effects.ts:105`)
 * and `propsToOverrides` (`packages/design-jsx/src/props-overrides.ts:501`).
 */
import type { DocumentColorSpace, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { applyEffectOverrides } from '../../../packages/design-jsx/src/overrides/effects.ts'
import { propsToOverrides } from '../../../packages/design-jsx/src/props-overrides.ts'

export function applyEffectOverridesDriver(
  props: Record<string, unknown>,
  o: Record<string, unknown>,
  profile: string = 'srgb'
): Record<string, unknown> {
  const out = { ...o }
  applyEffectOverrides(props, out as Partial<SceneNode>, profile as DocumentColorSpace)
  return out
}

export function propsToOverridesDriver(
  props: Record<string, unknown>,
  isText: boolean,
  parentLayout: string,
  profile: string = 'srgb'
): Record<string, unknown> {
  return propsToOverrides(
    props,
    isText,
    parentLayout as SceneNode['layoutMode'],
    profile as DocumentColorSpace
  ) as Record<string, unknown>
}
