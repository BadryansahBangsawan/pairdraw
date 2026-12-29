/**
 * Parity driver for `figmaStyleName` (`packages/fig/src/node-change/font/style.ts:37`):
 * wires both app callers' `StyleNamer`s (`standardStyleNamer` when `faces` is omitted, and
 * `faceStyleName`'s family-face lookup when `faces` is provided).
 */
import {
  figmaStyleName,
  standardStyleNamer
} from '../../../../packages/fig/src/node-change/font/style.ts'
import type { CharacterStyleOverride, SceneNode } from '../../../../packages/scene-graph/src/types.ts'

export interface StyleNodeInput {
  fontFamily: string
  fontWeight: number
  italic: boolean
  fontStyle: string | null
}

export interface StyleOverrideInput {
  fontFamily?: string
  fontWeight?: number
  italic?: boolean
  fontStyle?: string | null
}

export interface FamilyFaceInput {
  weight: number
  italic: boolean
  style: string
}

/** `figmaStyleName(node, style, nameFace)` with optional family faces (`faceStyleName`). */
export function resolveFigmaStyleName(
  node: StyleNodeInput,
  style: StyleOverrideInput,
  faces?: readonly FamilyFaceInput[]
): string {
  const nameFace =
    faces === undefined
      ? standardStyleNamer
      : (family: string, weight: number, italic: boolean) =>
          faces.find((candidate) => candidate.weight === weight && candidate.italic === italic)
            ?.style ?? standardStyleNamer(family, weight, italic)
  return figmaStyleName(node as SceneNode, style as CharacterStyleOverride, nameFace)
}
