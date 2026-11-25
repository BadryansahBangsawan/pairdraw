import type { DesignNode } from '#dom-css/types'

import type { Env } from './ast'
import { parseSource } from './ast'
import { collectBindings, collectComponents, renderRoots, type RenderState } from './render'
import { emptyReport, CodeSourceError, type CodeTree } from './report'

export { CodeSourceError, CodeTooLargeError, MAX_CODE_ELEMENTS } from './report'
export type { CodeReport, CodeTree } from './report'
export { tailwindCandidates, tailwindUtilities } from './candidates'

/**
 * The element tree a pasted JSX or TSX source describes, and what it could not keep. Parsing and
 * reading only: nothing in the source runs, and a construct the reader cannot classify becomes a
 * placeholder rather than an error.
 */
export function jsxSourceToTree(source: string): CodeTree {
  const program = parseSource(source)
  const report = emptyReport()
  const moduleEnv: Env = new Map()
  for (const statement of program.body) collectBindings(statement, moduleEnv)
  const state: RenderState = {
    report,
    components: collectComponents(program, moduleEnv),
    depth: 0,
    elements: 0
  }

  const roots: DesignNode[] = renderRoots(program, moduleEnv, state)
  if (roots.length === 0) {
    throw new CodeSourceError(
      'No JSX element found: paste a React or JSX component, or HTML markup.'
    )
  }
  return { children: roots, report }
}
