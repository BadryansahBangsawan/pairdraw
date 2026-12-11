/**
 * Parity driver for `renderNodesToSVG` (`packages/core/src/io/formats/svg/export.ts`),
 * the headless SVG export run on a document's graph.
 * The Rust counterpart is `rust/core-svg-export-rs` on `rust/shared/core-svg-export`.
 *
 * Every S1 operation of `../scene-graph/core.ts` builds the graph, plus:
 * - `renderNodesToSVG`: `renderNodesToSVG(graph, pageId, nodeIds, options)` with `pageId`
 *   (default `'0:2'`), `nodeIds` (string[]), and optional `xmlDeclaration` (boolean),
 *   `colorSpace` (`'srgb' | 'display-p3'`), `documentColorSpace` (`'srgb' | 'display-p3'`).
 *   A member of another type or unknown space fails the op with `InvalidOp`.
 */
import type { ColorProfile } from '../../../packages/scene-graph/src/types.ts'
import type { RenderColorSpace } from '../../../packages/scene-graph/src/color/index.ts'
import {
  renderNodesToSVG,
  type SVGExportOptions
} from '../../../packages/core/src/io/formats/svg/export.ts'
import { encode } from '../scene-graph/core/codec.ts'
import {
  optionalBool,
  optionalText,
  runGraphScriptWith,
  textList,
  type ExtraOps,
  type Op
} from '../scene-graph/core.ts'

function colorSpaceArg(op: Op, key: string): RenderColorSpace | undefined {
  const value = optionalText(op, key)
  if (value === undefined) return undefined
  if (value === 'srgb' || value === 'display-p3') return value
  throw new Error(`InvalidOp: "${key}" must be srgb or display-p3`)
}

function docSpaceArg(op: Op, key: string): ColorProfile | undefined {
  const value = optionalText(op, key)
  if (value === undefined) return undefined
  if (value === 'srgb' || value === 'display-p3') return value
  throw new Error(`InvalidOp: "${key}" must be srgb or display-p3`)
}

function svgOptions(op: Op): SVGExportOptions {
  const options: SVGExportOptions = {}
  const xmlDeclaration = optionalBool(op, 'xmlDeclaration')
  if (xmlDeclaration !== undefined) options.xmlDeclaration = xmlDeclaration
  const colorSpace = colorSpaceArg(op, 'colorSpace')
  if (colorSpace !== undefined) options.colorSpace = colorSpace
  const documentColorSpace = docSpaceArg(op, 'documentColorSpace')
  if (documentColorSpace !== undefined) options.documentColorSpace = documentColorSpace
  return options
}

const svgOps: ExtraOps = (name, op, run) => {
  if (name !== 'renderNodesToSVG') return undefined
  const pageId = optionalText(op, 'pageId') ?? '0:2'
  const nodeIds = op.nodeIds === undefined ? [] : textList(op, 'nodeIds')
  const options = svgOptions(op)
  return encode(renderNodesToSVG(run.graph, pageId, nodeIds, options))
}

/** Runs `script` with every S1 operation and `renderNodesToSVG`, on a fresh graph. */
export function runSvgExportScript(script: string): string {
  return runGraphScriptWith(script, svgOps)
}
