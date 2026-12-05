import { APICallError, StreamProviderError, type UIMessage } from 'ai'

import { AgentSignInRequiredError } from '@/app/ai/agents/acp/auth/required'
import { AgentStartupTimeoutError } from '@/app/ai/transports/deadline'
import { ProviderStallError } from '@/app/ai/transports/stall'

export type AIChatFailureReason =
  | 'authentication'
  | 'forbidden'
  | 'insufficient-credit'
  | 'cloud-credits-exhausted'
  | 'context-limit'
  | 'model-not-found'
  | 'network'
  | 'output-limit'
  | 'rate-limit'
  | 'request-failed'
  | 'sign-in-expired'
  | 'agent-unconfigured'
  | 'plan-forbidden'
  | 'timeout'
  | 'agent-timeout'
  | 'empty-reply'

export type AIChatFailure = {
  reason: AIChatFailureReason
  detail?: string
  statusCode?: number
  retryable?: boolean
  /** With `cloud-credits-exhausted`: when the workspace's allowance renews, if the service said. */
  resetsAt?: string
  /** With `rate-limit`: how long the provider asked the caller to wait, when it said. */
  retryAfterMs?: number
}

type ProviderErrorShape = {
  statusCode?: unknown
  status?: unknown
  responseStatusCode?: unknown
  responseStatus?: unknown
  code?: unknown
  response?: { status?: unknown }
}

function statusNumber(value: unknown): number | null {
  if (typeof value === 'number') return value
  if (typeof value === 'string' && /^\d+$/.test(value)) return Number(value)
  return null
}

export function providerErrorStatus(error: unknown): number | null {
  if (APICallError.isInstance(error)) return error.statusCode ?? null
  if (typeof error !== 'object' || error === null) return null
  const value = error as ProviderErrorShape
  return (
    statusNumber(value.statusCode) ??
    statusNumber(value.status) ??
    statusNumber(value.responseStatusCode) ??
    statusNumber(value.responseStatus) ??
    statusNumber(value.code) ??
    statusNumber(value.response?.status)
  )
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function normalizedErrorText(error: unknown): string {
  return errorText(error).toLowerCase()
}

/**
 * What an error says about itself, for the reasons a status alone cannot carry: a provider's
 * response body and the code or payload it names, beyond the message.
 */
function providerEvidenceText(error: unknown): string {
  const parts = [errorText(error)]
  if (APICallError.isInstance(error)) parts.push(error.responseBody ?? '')
  if (StreamProviderError.isInstance(error)) {
    parts.push(String(error.code ?? ''), String(error.type ?? ''))
    if (typeof error.data === 'string') parts.push(error.data)
  }
  return parts.join(' ').toLowerCase()
}

export function isInsufficientCreditError(error: unknown): boolean {
  if (providerErrorStatus(error) === 402) return true
  const text = providerEvidenceText(error)
  return [
    'insufficient credit',
    'insufficient balance',
    'insufficient quota',
    'credit balance',
    'payment required',
    'quota exceeded',
    'billing quota',
    'insufficient_quota',
    'exceeded your current quota',
    'top up',
    'top-up'
  ].some((phrase) => text.includes(phrase))
}

/**
 * The request held more than the model reads: HTTP 413, or the code and wording providers give a
 * prompt past the context window (OpenAI `context_length_exceeded`, Anthropic "prompt is too
 * long", Gemini's input token count).
 */
export function isContextLimitError(error: unknown): boolean {
  if (providerErrorStatus(error) === 413) return true
  const body = APICallError.isInstance(error) ? (error.responseBody ?? '') : ''
  const text = `${normalizedErrorText(error)} ${body.toLowerCase()}`
  return [
    'context_length_exceeded',
    'prompt is too long',
    'maximum context length',
    'context window',
    'input token count',
    'too many tokens',
    'request_too_large'
  ].some((phrase) => text.includes(phrase))
}

function statusFailureReason(status: number | null): AIChatFailureReason | null {
  if (status === 401) return 'authentication'
  if (status === 402) return 'insufficient-credit'
  if (status === 403) return 'forbidden'
  if (status === 404) return 'model-not-found'
  if (status === 408) return 'network'
  if (status === 429) return 'rate-limit'
  return null
}

/** The reasons a transport reports itself, which no provider status describes. */
function transportFailureReason(error: unknown): AIChatFailureReason | null {
  // A coding agent has no key: what it refuses is its own sign-in, or its own missing setup.
  if (error instanceof AgentSignInRequiredError) {
    return error.unconfigured ? 'agent-unconfigured' : 'sign-in-expired'
  }
  // A stream the provider stopped feeding is reported by the transport's own watchdog.
  if (error instanceof ProviderStallError) return 'timeout'
  // A coding agent that started but never answered, which has its own deadline.
  if (error instanceof AgentStartupTimeoutError) return 'agent-timeout'
  return null
}

/** A body that names a time window: the provider is limiting this period, not the account. */
const RATE_WINDOW =
  /per (?:second|minute|hour|day)|rate.?limit|resource_exhausted|quota metric|requests per/i

/** A body that talks about the account's balance or plan, which retrying cannot fix. */
const ACCOUNT_CREDIT =
  /insufficient_quota|credit balance|billing|payment required|exceeded your current quota/i

/** Whether a 429 talks about the account's balance rather than a window that waiting clears. */
function rateLimitIsCredit(error: unknown): boolean {
  const text = providerEvidenceText(error)
  return ACCOUNT_CREDIT.test(text) && !RATE_WINDOW.test(text)
}

function failureReason(error: unknown): AIChatFailureReason {
  if (isContextLimitError(error)) return 'context-limit'
  const transportReason = transportFailureReason(error)
  if (transportReason) return transportReason
  // A provider can send an exhausted quota as 429, the same status as a rate limit. Only evidence
  // about the account overrides the status; a body naming a time window or a rate-limit code is a
  // limit that waiting clears, even when the sentence says "quota".
  const status = providerErrorStatus(error)
  if (status === 429) return rateLimitIsCredit(error) ? 'insufficient-credit' : 'rate-limit'
  const statusReason = statusFailureReason(status)
  if (statusReason) return statusReason
  if (isInsufficientCreditError(error)) return 'insufficient-credit'
  return messageFailureReason(normalizedErrorText(error))
}

/** The reason an error's own wording names, once status and transport said nothing. */
function messageFailureReason(text: string): AIChatFailureReason {
  if (
    (text.includes('expired') || text.includes('invalid') || text.includes('authentication')) &&
    // A bare "token" is a credential; "max_tokens" or "tokens" is an output or context size.
    (text.includes('key') || /\btoken\b/.test(text) || text.includes('credential'))
  ) {
    return 'authentication'
  }
  if (text.includes('rate limit') || text.includes('too many requests')) return 'rate-limit'
  if (text.includes('model not found') || text.includes('unknown model')) return 'model-not-found'
  if (
    text.includes('failed to fetch') ||
    text.includes('network') ||
    text.includes('cors') ||
    text.includes('connection')
  ) {
    return 'network'
  }
  return 'request-failed'
}

/**
 * A reply the model ended with neither an answer nor a tool call: nothing happened, and the turn
 * would otherwise end on an empty message with no explanation.
 */
export function isEmptyAIReply(message: Pick<UIMessage, 'parts'>): boolean {
  return !message.parts.some((part) => {
    if (part.type === 'text' || part.type === 'reasoning') return part.text.trim().length > 0
    return part.type === 'dynamic-tool' || part.type.startsWith('tool-') || part.type === 'file'
  })
}

export function classifyAIChatFinish(finishReason?: string): AIChatFailure | null {
  return finishReason === 'length' ? { reason: 'output-limit' } : null
}

/** Why a reply with no answer ended: its output budget, or a model that sent nothing at all. */
export function classifyEmptyReply(finishReason?: string): AIChatFailure {
  return classifyAIChatFinish(finishReason) ?? { reason: 'empty-reply' }
}

/** A provider signed in to has no key, so a refused credential is its sign-in or its plan. */
function signInFailureReason(reason: AIChatFailureReason): AIChatFailureReason {
  if (reason === 'authentication') return 'sign-in-expired'
  if (reason === 'forbidden') return 'plan-forbidden'
  return reason
}

/**
 * The longest wait a notice honours. A provider may ask for more, but `setTimeout` overflows past
 * 2 147 483 647 ms (about 24.8 days) and fires almost at once, so Retry would return early; a day
 * is longer than any sensible pause and keeps the timer in range.
 */
const MAX_RETRY_AFTER_MS = 24 * 60 * 60 * 1000

/** The response headers an error or the error it wraps carried, if any. */
function retryHeaders(error: unknown): Record<string, string | undefined> | undefined {
  if (APICallError.isInstance(error)) return error.responseHeaders
  const cause = error instanceof Error ? error.cause : undefined
  return cause === undefined ? undefined : retryHeaders(cause)
}

/** `retry-after` in seconds or as an HTTP date, as `Retry-After` allows; absent when unreadable. */
function retryAfterMs(error: unknown): number | undefined {
  const headers = retryHeaders(error)
  if (!headers) return undefined
  const key = Object.keys(headers).find((name) => name.toLowerCase() === 'retry-after')
  const raw = key ? headers[key]?.trim() : ''
  if (!raw) return undefined
  const numeric = /^\d+$/.test(raw)
  const wait = numeric ? Number(raw) * 1000 : Date.parse(raw) - Date.now()
  if (!Number.isFinite(wait)) return undefined
  return Math.min(MAX_RETRY_AFTER_MS, Math.max(0, wait))
}

/** The unit a wait reads naturally in: seconds under a minute, then minutes, then hours. */
export function rateLimitWaitUnit(waitMs: number): 'seconds' | 'minutes' | 'hours' {
  if (waitMs < 60_000) return 'seconds'
  return waitMs < 3_600_000 ? 'minutes' : 'hours'
}

export function classifyAIChatError(
  error: unknown,
  { signInOnly = false }: { signInOnly?: boolean } = {}
): AIChatFailure {
  const reason = failureReason(error)
  return {
    reason: signInOnly ? signInFailureReason(reason) : reason,
    detail: errorText(error),
    statusCode: providerErrorStatus(error) ?? undefined,
    // A provider error after the stream starts arrives as StreamProviderError, not APICallError.
    retryable:
      APICallError.isInstance(error) || StreamProviderError.isInstance(error)
        ? error.isRetryable
        : undefined,
    retryAfterMs: retryAfterMs(error)
  }
}

/** Reasons whose way forward is the provider's settings, not another ask. */
export function failureHasProviderSettingsAction(reason: AIChatFailureReason): boolean {
  return [
    'authentication',
    'forbidden',
    'insufficient-credit',
    'model-not-found',
    'sign-in-expired',
    'plan-forbidden'
  ].includes(reason)
}
