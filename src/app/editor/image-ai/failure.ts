import { classifyAIChatError, type AIChatFailureReason } from '@/app/ai/chat/failure'

import { ImageAIAuthError, ImageAITimeoutError } from './types'

export type ImageAIFailureReason = AIChatFailureReason | 'timeout'

/**
 * The same reasons chat reports, read from an image service error. Image requests carry their HTTP
 * status on `ImageAIRequestError`, auth failures are typed, and a request the transport gave up on
 * is a timeout rather than a generic failure.
 */
export function imageFailureReason(error: unknown): ImageAIFailureReason {
  if (error instanceof ImageAITimeoutError) return 'timeout'
  if (error instanceof ImageAIAuthError) return 'authentication'
  return classifyAIChatError(error).reason
}
