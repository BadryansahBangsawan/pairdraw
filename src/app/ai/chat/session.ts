import { Chat } from '@ai-sdk/vue'
import type { ChatTransport, FinishReason, UIMessage } from 'ai'
import type { ComputedRef, Ref } from 'vue'
import { ref } from 'vue'

import { ACP_AGENTS, AI_PROVIDERS } from '@pairdraw/core/constants'
import type { ACPAgentID, AIProviderID } from '@pairdraw/core/constants'
import type { HarnessTurnUsage } from '@pairdraw/harness'

import { AgentSetupError, assertAgentReady } from '@/app/ai/agents/setup/readiness'
import {
  classifyAIChatError,
  classifyEmptyReply,
  isEmptyAIReply,
  type AIChatFailure
} from '@/app/ai/chat/failure'
import { notifyReplyEnded } from '@/app/ai/chat/notifications'
import { alwaysAllow, piPermissionMode } from '@/app/ai/chat/preferences'
import { chatProjectFolder } from '@/app/ai/chat/project-folder'
import { hasSteeringMessage } from '@/app/ai/chat/queue'
import { systemPrompt } from '@/app/ai/chat/system-prompt'
import { chatThinkingLevel } from '@/app/ai/chat/thinking'
import { createAIModelRuntime, resolveModelConnectionAPIKey } from '@/app/ai/models'
import { resolveLanguageModelID } from '@/app/ai/models/language-model'
import { modelProviderName } from '@/app/ai/models/provider-name'
import { cloudCreditRefusal } from '@/app/ai/providers/pairdraw/failure'
import { PAIRDRAW_AI_PROVIDER } from '@/app/ai/providers/pairdraw/provider'
import { settleMessage } from '@/app/ai/reply/settle'
import { currentRun } from '@/app/ai/tools'
import type { AgentTurnUsage } from '@/app/ai/transports/acp'
import { coalesceDeltaStream } from '@/app/ai/transports/coalesce'
import { createToolLoopTransport } from '@/app/ai/transports/tool-loop'
import { restAgents } from '@/app/automation/agents'
import { diagnosticErrorDetails } from '@/app/diagnostics'
import {
  recordChatCompleted,
  recordChatFailed,
  recordChatStopped,
  recordModelStepCompleted
} from '@/app/diagnostics/events'
import type { AIDiagnosticContext } from '@/app/diagnostics/events/ai'
import type { getActiveEditorStore } from '@/app/editor/active-store'

import { createTraceStore } from './history/idb'
import { updateMessage } from './metadata'
import { createRunRecorder } from './trace/recorder'

type EditorStore = ReturnType<typeof getActiveEditorStore>

type ChatSessionOptions = {
  isConfigured: ComputedRef<boolean>
  isACPProvider: ComputedRef<boolean>
  isHarnessProvider: ComputedRef<boolean>
  providerID: Ref<AIProviderID>
  credentialsReady: Promise<void>
  getActiveEditorStore: () => EditorStore
  /** How a coding agent's chat starts; tests pass doubles instead of starting a process. */
  agents?: {
    ready?: typeof assertAgentReady
    createACPTransport?: typeof createACPTransport
    createPiTransport?: typeof createPiTransport
  }
}

export async function createACPTransport(
  providerID: AIProviderID,
  store?: EditorStore,
  onUsage?: (usage: AgentTurnUsage) => void,
  /** The project folder the person chose for this chat on desktop, which the agent works in. */
  projectFolder?: string | null
) {
  const agentId = providerID.replace('acp:', '') as ACPAgentID
  const agentDef = ACP_AGENTS.find((a) => a.id === agentId)
  if (!agentDef) throw new Error(`Unknown ACP agent: ${agentId}`)

  const [{ ACPChatTransport }, { agentHost }] = await Promise.all([
    import('@/app/ai/transports/acp'),
    import('@/app/ai/agents/host/current')
  ])
  const host = agentHost()
  // A folder of its own, not the home folder, whose project settings the agent would read,
  // unless the person chose a project folder for this chat.
  const cwd = projectFolder ?? (await host.workspace())
  return new ACPChatTransport({
    agentDef,
    cwd,
    projectFolder: projectFolder != null,
    store,
    onUsage,
    host
  })
}

/**
 * A reply that ended unfinished is settled once its last edit landed, so it no longer reads as
 * running and the model learns which of its calls changed the document.
 */
async function settleEndedReply(
  chat: Chat<UIMessage>,
  store: EditorStore,
  messageId: string,
  stopped: boolean
): Promise<void> {
  const run = currentRun(store)
  await run.settled()
  updateMessage(chat, messageId, (message) =>
    settleMessage(message, { stopped, changed: (toolCallId) => run.changedCalls.has(toolCallId) })
  )
}

/** Starts Pi for one chat; `onUsage` is told each turn's tokens and the model Pi ran. */
export async function createPiTransport(
  sessionId: string,
  onUsage: (usage: HarnessTurnUsage & { model: string }) => void
) {
  const runtime = await createAIModelRuntime('design')
  if (runtime?.kind !== 'harness') throw new Error('The Design agent is not configured for Pi')
  await assertAgentReady('pi')
  const [{ HarnessChatTransport }, { buildPiMCPServers }, { readPiAccount }, { harnessSkills }] =
    await Promise.all([
      import('@/app/ai/transports/pi'),
      import('@/app/integrations/mcp'),
      import('@/app/ai/agents/pi/settings'),
      import('@/app/ai/skills/harness')
    ])
  // A saved key is an AI Gateway key; without one, Pi uses the CLI's own sign-in.
  const apiKey = await resolveModelConnectionAPIKey(runtime.role.connection.id)
  const account = apiKey ? null : await readPiAccount()
  const model =
    runtime.role.profile.customModelID ||
    runtime.role.profile.modelID ||
    account?.defaultModel ||
    ''
  if (!apiKey && !account?.signedIn) throw new AgentSetupError('pi-sign-in')
  if (!model) throw new AgentSetupError('pi-model')
  return new HarnessChatTransport(
    sessionId,
    {
      adapter: 'pi',
      sandbox: 'just-bash',
      model,
      settings: {
        ...(runtime.role.profile.thinkingLevel !== 'default' && {
          thinkingLevel: runtime.role.profile.thinkingLevel
        }),
        permissionMode: piPermissionMode(runtime.role.profile.harnessPermissionMode)
      },
      instructions: systemPrompt(),
      mcpServers: await buildPiMCPServers(),
      skills: await harnessSkills()
    },
    apiKey
      ? { PAIRDRAW_HARNESS_API_KEY: apiKey }
      : { PAIRDRAW_HARNESS_AGENT_DIR: account?.agentDir ?? '' },
    undefined,
    (usage) => onUsage({ model, ...usage })
  )
}

export function createChatSessionManager({
  isConfigured,
  isACPProvider,
  isHarnessProvider,
  providerID,
  credentialsReady,
  getActiveEditorStore,
  agents: {
    ready = assertAgentReady,
    createACPTransport: startACPTransport = createACPTransport,
    createPiTransport: startPiTransport = createPiTransport
  } = {}
}: ChatSessionOptions) {
  const failure = ref<AIChatFailure | null>(null)
  // Bumped by anything that changes the transport; a chat keeps the revision it was built from.
  let transportRevision = 0
  let chatTransportRevision = 0
  let currentChatStore: EditorStore | null = null
  /** The conversation the live chat answers, which its document shows again to resume it. */
  let currentChatSessionId: string | null = null
  const currentChatMessages = new WeakMap<EditorStore, UIMessage[]>()
  let chat: Chat<UIMessage> | null = null
  let acpTransportInstance: { destroy(): Promise<void> } | null = null
  /** The project folder the running agent session works in, null for the app's workspace. */
  let acpProjectFolder: string | null = null
  let harnessTransportInstance: { stop(): Promise<void> } | null = null
  // Whether Always allow was on when Pi started: Pi takes its tool permission only then.
  let piAlwaysAllow: boolean | null = null
  let overrideTransport: (() => ChatTransport<UIMessage>) | null = null
  let activeProviderError: unknown = null
  const runRecorder = createRunRecorder(createTraceStore())

  function captureProviderError(error: unknown): void {
    activeProviderError ??= error
  }

  function handleChatFinish(
    context: AIDiagnosticContext,
    {
      finishReason,
      isAbort,
      isDisconnect,
      isError
    }: {
      finishReason?: FinishReason
      isAbort: boolean
      isDisconnect: boolean
      isError: boolean
    }
  ): void {
    if (isAbort) recordChatStopped(context)
    else if (!isDisconnect && !isError) {
      recordChatCompleted({ finishReason: finishReason ?? null }, context)
    }
  }

  function clearFailure(): void {
    activeProviderError = null
    failure.value = null
  }

  function markTransportDirty() {
    transportRevision++
  }

  async function destroyAgentTransports(): Promise<void> {
    const acp = acpTransportInstance
    const harness = harnessTransportInstance
    acpTransportInstance = null
    harnessTransportInstance = null
    const results = await Promise.allSettled([acp?.destroy(), harness?.stop()])
    const errors = results
      .filter((result) => result.status === 'rejected')
      .map((result) => result.reason)
    if (errors.length) throw new AggregateError(errors, 'Agent transport teardown failed')
  }

  async function createActiveACPTransport(store: EditorStore, context: AIDiagnosticContext) {
    await destroyAgentTransports()
    await ready('acp')
    const provider = providerID.value
    const folder = chatProjectFolder(context.sessionId)
    // An agent's turn counts as one step of the model it names, or of the agent itself.
    const transport = await startACPTransport(
      provider,
      store,
      ({ model, ...tokens }) =>
        recordModelStepCompleted({ provider, model: model ?? provider, ...tokens }, context),
      folder
    )
    acpTransportInstance = transport
    acpProjectFolder = folder
    return transport as ChatTransport<UIMessage>
  }

  async function createActiveHarnessTransport(sessionId: string, context: AIDiagnosticContext) {
    await destroyAgentTransports()
    piAlwaysAllow = alwaysAllow.value
    const transport = await startPiTransport(sessionId, ({ model, ...usage }) =>
      recordModelStepCompleted({ provider: providerID.value, model, ...usage }, context)
    )
    harnessTransportInstance = transport
    return transport as ChatTransport<UIMessage>
  }

  async function createTransport(store: EditorStore, diagnosticContext: AIDiagnosticContext) {
    if (overrideTransport) return overrideTransport()

    await destroyAgentTransports()

    const runtime = await createAIModelRuntime('design')
    if (runtime?.kind !== 'direct') {
      throw new Error('The Design model is not configured for direct API access')
    }
    return createToolLoopTransport({
      store,
      providerID: runtime.role.connection.providerID,
      model: runtime.model,
      effectiveModelID: resolveLanguageModelID({
        providerID: runtime.role.connection.providerID,
        modelID: runtime.role.profile.modelID,
        customModelID: runtime.role.profile.customModelID
      }),
      minReasoningEffort: runtime.minReasoningEffort,
      maxOutputTokens: runtime.role.profile.maxOutputTokens,
      thinkingLevel: () => chatThinkingLevel.value,
      onError: captureProviderError,
      diagnosticContext,
      recorder: runRecorder,
      yieldWhen: () => hasSteeringMessage(store)
    })
  }

  async function ensureChat(
    initialMessages?: UIMessage[],
    sessionId = crypto.randomUUID()
  ): Promise<Chat<UIMessage> | null> {
    await credentialsReady
    if (!isConfigured.value) return null

    const store = getActiveEditorStore()
    if (currentChatStore && chat) {
      currentChatMessages.set(currentChatStore, chat.messages)
    }

    // A project folder chosen or cleared since starts the agent again in the new folder.
    if (chat && isACPProvider.value && chatProjectFolder(sessionId) !== acpProjectFolder) {
      markTransportDirty()
    }
    // Always allow turned on or off since starts Pi again with the tool permission it now gives.
    if (
      chat &&
      isHarnessProvider.value &&
      piAlwaysAllow !== null &&
      piAlwaysAllow !== alwaysAllow.value
    ) {
      markTransportDirty()
    }
    if (
      !chat ||
      chatTransportRevision !== transportRevision ||
      currentChatStore !== store ||
      currentChatSessionId !== sessionId
    ) {
      // Read before building: a change while the transport loads leaves this chat out of date.
      const revision = transportRevision
      const messages = initialMessages ?? currentChatMessages.get(store)
      const diagnosticContext: AIDiagnosticContext = { sessionId, runId: crypto.randomUUID() }
      // Failures belong to the provider this chat was created for, even if the profile changes.
      const chatProviderID = providerID.value
      let transport: ChatTransport<UIMessage>
      // An ACP or Pi chat's tool calls show as an agent of that kind (`src/app/automation/agents.ts`).
      let agentKind: 'acp' | 'harness' | null = null
      if (isACPProvider.value) {
        agentKind = 'acp'
        transport = await createActiveACPTransport(store, diagnosticContext)
      } else if (isHarnessProvider.value) {
        agentKind = 'harness'
        transport = await createActiveHarnessTransport(sessionId, diagnosticContext)
      } else {
        transport = await createTransport(store, diagnosticContext)
      }
      const created: Chat<UIMessage> = new Chat<UIMessage>({
        transport: {
          sendMessages: async (options) => {
            diagnosticContext.runId = crypto.randomUUID()
            // Every transport's deltas reach the chat in windows, so a long reply renders a few
            // times a frame instead of once per token.
            return coalesceDeltaStream(await transport.sendMessages(options))
          },
          reconnectToStream: async (options) => {
            const stream = await transport.reconnectToStream(options)
            return stream ? coalesceDeltaStream(stream) : null
          }
        },
        messages,
        onError: (error) => {
          const reportedError = activeProviderError ?? error
          activeProviderError = null
          const signInOnly = AI_PROVIDERS.some(
            (provider) => provider.id === chatProviderID && provider.signInOnly
          )
          const classified = classifyAIChatError(reportedError, { signInOnly })
          const refusal =
            chatProviderID === PAIRDRAW_AI_PROVIDER ? cloudCreditRefusal(reportedError) : null
          failure.value = refusal
            ? {
                ...classified,
                reason: 'cloud-credits-exhausted',
                resetsAt: refusal.resetsAt ?? undefined
              }
            : classified
          const { errorName, errorCode, message, stack } = diagnosticErrorDetails(reportedError)
          recordChatFailed({ errorName, errorCode, message, stack }, diagnosticContext)
        },
        onFinish: (event) => {
          handleChatFinish(diagnosticContext, event)
          // The reply is over, however it ended; its agent rests instead of waiting it out.
          if (agentKind) restAgents(agentKind)
          const ended = event.isAbort || event.isDisconnect || event.isError
          // An empty reply leaves a message nothing explains; the turn ends with a reason, and an
          // output budget that ran out while reasoning is that cause rather than a missing reply.
          if (!ended && isEmptyAIReply(event.message)) {
            failure.value = classifyEmptyReply(event.finishReason)
          }
          if (ended) void settleEndedReply(created, store, event.message.id, event.isAbort)
          // A reply stopped by the person, or cut off with its connection, ends unannounced.
          if (!event.isAbort && !event.isDisconnect)
            void notifyReplyEnded(
              store,
              modelProviderName(chatProviderID),
              event.isError ? null : event.message
            )
        }
      })
      chat = created
      currentChatStore = store
      currentChatSessionId = sessionId
      chatTransportRevision = revision
    }
    return chat
  }

  /**
   * The live chat of a conversation whose document shows again, so a running reply and its agent
   * session continue without starting a process. A chat another conversation or document needed
   * has already replaced it, and this returns null.
   */
  function resumeChat(sessionId: string) {
    if (!chat || currentChatSessionId !== sessionId) return null
    if (currentChatStore !== getActiveEditorStore()) return null
    return chat
  }

  async function resetChat() {
    if (currentChatStore) currentChatMessages.delete(currentChatStore)
    await destroyAgentTransports()
    failure.value = null
    chat = null
    currentChatStore = null
    currentChatSessionId = null
    chatTransportRevision = transportRevision
  }

  function setOverrideTransport(factory: (() => ChatTransport<UIMessage>) | null) {
    overrideTransport = factory
    markTransportDirty()
  }

  return {
    ensureChat,
    resumeChat,
    resetChat,
    markTransportDirty,
    setOverrideTransport,
    failure,
    clearFailure
  }
}
