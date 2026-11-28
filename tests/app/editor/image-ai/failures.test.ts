import { describe, expect, test } from 'bun:test'

import { imageFailureReason } from '@/app/editor/image-ai/failure'
import { ImageAIRequestError } from '@/app/editor/image-ai/http'
import { ImageAIAuthError, ImageAITimeoutError } from '@/app/editor/image-ai/types'

describe('an image service failure at the provider seam', () => {
  test('reads the same reasons chat does from statuses and transport errors', () => {
    expect(imageFailureReason(new ImageAIRequestError('x', 429))).toBe('rate-limit')
    expect(imageFailureReason(new ImageAIRequestError('x', 402))).toBe('insufficient-credit')
    expect(imageFailureReason(new ImageAIRequestError('x', 500))).toBe('request-failed')
    expect(imageFailureReason(new TypeError('Failed to fetch'))).toBe('network')
    expect(imageFailureReason(new ImageAIAuthError('OpenAI'))).toBe('authentication')
    expect(imageFailureReason(new ImageAITimeoutError('cat.png'))).toBe('timeout')
  })
})
