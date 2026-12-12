/**
 * Parity driver for `parseFlowchart` (`packages/mermaid/src/flowchart/parse.ts`): the pinned
 * flowchart grammar runs in the QuickJS sandbox and the Rust builder produces the model (ADR-019).
 * `classDefs` is written as `[name, styles]` pairs so a `Map` keeps its declaration order.
 */
import { parseFlowchart } from '../../../packages/mermaid/src/flowchart/parse.ts'

export function runMermaidParse(source: string): string {
  try {
    const flow = parseFlowchart(source)
    return JSON.stringify({ ...flow, classDefs: [...flow.classDefs] })
  } catch (error) {
    return JSON.stringify({ error: error instanceof Error ? error.message : String(error) })
  }
}
