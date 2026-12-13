/**
 * Parity driver for the code paste's token steps (`packages/core/src/io/formats/code/read.ts:135`,
 * `tokens.ts:42`): the S1 interpreter builds the document, then these ops count its layers, list
 * a paste's layers and bind their colours and numbers to its variables.
 */
import { codeLayerCount } from '../../../packages/core/src/io/formats/code/read.ts'
import {
  bindCodeTokens,
  codeLayerNodes
} from '../../../packages/core/src/io/formats/code/tokens.ts'
import { runGraphScriptWith, text, textList } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'

export function runCodeTokensScript(script: string): string {
  return runGraphScriptWith(script, (name, op, run) => {
    const variable = variableOps(name, op, run)
    if (variable !== undefined) return variable
    switch (name) {
      case 'codeLayerCount':
        return JSON.stringify(codeLayerCount(run.graph))
      case 'codeLayerNodes':
        return JSON.stringify(
          codeLayerNodes(run.graph, textList(op, 'ids')).map((node) => node.id)
        )
      case 'bindCodeTokens': {
        const report = { tokensBound: 0, tokensAmbiguous: 0 }
        bindCodeTokens(codeLayerNodes(run.graph, textList(op, 'ids')), run.graph, report)
        return JSON.stringify(report)
      }
      case 'getBoundVariables':
        return JSON.stringify(run.graph.getNode(text(op, 'id'))?.boundVariables ?? {})
    }
    return undefined
  })
}
