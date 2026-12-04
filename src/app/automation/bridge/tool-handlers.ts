import type { DesignMemoryMode } from '@pairdraw/core/design-memory'
import type { FigmaAPI } from '@pairdraw/core/figma-api'
import { ALL_TOOLS, registerComponentCatalog, isToolExposed } from '@pairdraw/core/tools'

import { agentReplyRun } from '@/app/ai/reply/run'
import { runEditorTool, type ReplyCall } from '@/app/ai/tools/runner'
import {
  agentFinished,
  agentStarted,
  readAgentSession,
  touchedNodeIds,
  type AgentSession
} from '@/app/automation/agents'
import { limitToSelection } from '@/app/automation/bridge/selection-scope'
import type { AutomationTarget } from '@/app/automation/bridge/target'
import { toolReply } from '@/app/automation/bridge/tool-reply'
import { useLibraryService } from '@/app/libraries'

type FigmaFactory = (store: AutomationTarget['store'], pageId?: string) => FigmaAPI

export function createAutomationToolHandler(
  makeFigma: FigmaFactory,
  run: typeof runEditorTool = runEditorTool
) {
  return async function handleTool(
    target: AutomationTarget,
    args: unknown,
    signal?: AbortSignal
  ): Promise<unknown> {
    const toolName = (args as { name?: string }).name
    const requestedArgs = (args as { args?: Record<string, unknown> }).args ?? {}
    if (!toolName) throw new Error('Missing "name" in args')
    // An MCP server that shares only the selection marks its calls, and they stay inside it.
    const toolArgs =
      (args as { scope?: unknown }).scope === 'selection'
        ? limitToSelection(target.store, toolName, requestedArgs)
        : requestedArgs

    // A call from an MCP session shows as that session's agent, working where the call works.
    const session = readAgentSession((args as { agent?: unknown }).agent)
    const reply = session ? agentStarted(target.store, session, target.pageId, toolName) : 0
    const response = await runTool(
      target,
      toolName,
      toolArgs,
      session,
      designMemoryMode(args),
      signal
    )
    if (session) {
      agentFinished(target.store, session, {
        reply,
        pageId: target.pageId,
        nodeIds: touchedNodeIds(target.store, toolArgs, response.result),
        edited: response.edited
      })
    }
    return toolReply(response.result)
  }

  /**
   * How the design memory answers a call. Agents are refused; only the CLI, which a person runs,
   * asks for `warn` beside the call. MCP clients cannot: the server builds that part of the call.
   */
  function designMemoryMode(args: unknown): DesignMemoryMode {
    return (args as { designMemory?: unknown }).designMemory === 'warn' ? 'warn' : 'refuse'
  }

  /**
   * An ACP chat's call during its reply belongs to the reply, as the built-in chat's calls do,
   * so the reply can revert it and the transcript marks it under the agent's own call id.
   */
  function replyOf(target: AutomationTarget, session: AgentSession | null): ReplyCall | null {
    if (session?.kind !== 'acp' || !session.call) return null
    const run = agentReplyRun(target.store, session.chat)
    return run ? { run, toolCallId: session.call } : null
  }

  async function runTool(
    target: AutomationTarget,
    toolName: string,
    toolArgs: Record<string, unknown>,
    session: AgentSession | null,
    designMemory: DesignMemoryMode,
    signal?: AbortSignal
  ): Promise<{ result: unknown; edited: boolean }> {
    const def = ALL_TOOLS.find((t) => t.name === toolName && isToolExposed(t, 'mcp'))
    if (!def) throw new Error(`Unknown tool: ${toolName}`)
    const store = target.store
    const libraryService = useLibraryService()
    libraryService.bindEditor(store)
    registerComponentCatalog(store.graph, libraryService)
    const figma = makeFigma(store, target.pageId)
    const result = await run({
      store,
      figma,
      def,
      args: toolArgs,
      reply: replyOf(target, session),
      designMemory,
      signal
    })
    // `runEditorTool` shows the edit on the canvas.
    if (def.mutates) store.requestRender()
    return { result, edited: def.mutates }
  }
}
