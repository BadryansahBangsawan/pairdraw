import { describe, expect, test } from 'bun:test'

import { APICallError } from 'ai'

import { classifyAIChatError } from '@/app/ai/chat/failure'

function apiError(statusCode: number, message = ''): APICallError {
  return new APICallError({
    message: message || `HTTP ${statusCode}`,
    url: 'https://provider.test/v1/chat',
    requestBodyValues: {},
    statusCode,
    isRetryable: statusCode === 429 || statusCode >= 500
  })
}

describe('chat failures at the provider seam', () => {
  test('status codes map to the recovery the notice can offer', () => {
    const cases: Array<[number, string, boolean]> = [
      [401, 'authentication', true],
      [403, 'forbidden', true],
      [402, 'insufficient-credit', true],
      [404, 'model-not-found', true],
      [408, 'network', false],
      [429, 'rate-limit', false],
      [500, 'request-failed', false],
      [503, 'request-failed', false]
    ]
    for (const [status, reason, retryable] of cases) {
      const failure = classifyAIChatError(apiError(status))
      expect(failure.reason).toBe(reason)
      expect(failure.statusCode).toBe(status)
      expect(failure.retryable).toBe(status === 429 || status >= 500)
    }
  })

  test('a refused network request is a network failure, not an empty reply', () => {
    expect(classifyAIChatError(new TypeError('Failed to fetch')).reason).toBe('network')
    expect(classifyAIChatError(new Error('model not found')).reason).toBe('model-not-found')
  })
})

describe('a rate limit that says when to ask again', () => {
  test('reads retry-after in seconds and as an HTTP date', () => {
    const seconds = classifyAIChatError(
      new APICallError({
        message: 'rate limited',
        url: 'https://provider.test/v1/chat',
        requestBodyValues: {},
        statusCode: 429,
        responseHeaders: { 'retry-after': '12' },
        isRetryable: true
      })
    )
    expect(seconds.reason).toBe('rate-limit')
    expect(seconds.retryAfterMs).toBe(12_000)

    const date = new Date(Date.now() + 60_000).toUTCString()
    const byDate = classifyAIChatError(
      new APICallError({
        message: 'rate limited',
        url: 'https://provider.test/v1/chat',
        requestBodyValues: {},
        statusCode: 429,
        responseHeaders: { 'retry-after': date },
        isRetryable: true
      })
    )
    expect(byDate.retryAfterMs).toBeGreaterThan(55_000)
    expect(byDate.retryAfterMs).toBeLessThanOrEqual(60_000)
  })

  test('without the header there is no wait', () => {
    expect(classifyAIChatError(apiError(429)).retryAfterMs).toBeUndefined()
  })
})

describe('a quota refusal that arrives under a rate-limit status', () => {
  function refused(statusCode: number, responseBody: string): APICallError {
    return new APICallError({
      message: 'HTTP ' + statusCode,
      url: 'https://provider.test/v1/chat',
      requestBodyValues: {},
      statusCode,
      responseBody,
      isRetryable: statusCode === 429
    })
  }

  test('OpenAI reports exhausted quota as 429 insufficient_quota', () => {
    // Recorded shape: OpenAI's billing refusal, which retrying cannot fix.
    expect(
      classifyAIChatError(
        refused(
          429,
          '{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota","code":"insufficient_quota"}}'
        )
      ).reason
    ).toBe('insufficient-credit')
  })

  test('Gemini reports exhausted quota as 429 RESOURCE_EXHAUSTED with a quota sentence', () => {
    expect(
      classifyAIChatError(
        refused(429, '{"error":{"code":429,"message":"You exceeded your current quota."}}')
      ).reason
    ).toBe('insufficient-credit')
  })

  test('a plain 429 stays a rate limit', () => {
    expect(
      classifyAIChatError(refused(429, '{"error":{"message":"Too many requests"}}')).reason
    ).toBe('rate-limit')
  })
})
