import { describe, expect, test } from 'bun:test'

import { APICallError, StreamProviderError } from 'ai'

import {
  classifyAIChatError,
  rateLimitWaitUnit,
  type AIChatFailureReason
} from '@/app/ai/chat/failure'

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
    const cases: Array<[number, AIChatFailureReason]> = [
      [401, 'authentication'],
      [403, 'forbidden'],
      [402, 'insufficient-credit'],
      [404, 'model-not-found'],
      [408, 'network'],
      [429, 'rate-limit'],
      [500, 'request-failed'],
      [503, 'request-failed']
    ]
    for (const [status, reason] of cases) {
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

  test('Gemini reports a per-minute rate limit as 429 RESOURCE_EXHAUSTED', () => {
    // Recorded body: waiting a minute is the fix, so Retry must stay.
    expect(
      classifyAIChatError(
        refused(
          429,
          '{"error":{"code":429,"message":"Quota exceeded for quota metric \'Generate Content API requests per minute\' and limit \'Generate content requests per minute per user\'.","status":"RESOURCE_EXHAUSTED"}}'
        )
      ).reason
    ).toBe('rate-limit')
  })

  test('a provider rate-limit code stays a rate limit even when the word quota appears', () => {
    expect(
      classifyAIChatError(
        refused(429, '{"error":{"code":"rateLimitExceeded","message":"Quota exceeded"}}')
      ).reason
    ).toBe('rate-limit')
  })

  test('a plain 429 stays a rate limit', () => {
    expect(
      classifyAIChatError(refused(429, '{"error":{"message":"Too many requests"}}')).reason
    ).toBe('rate-limit')
  })
})

describe('a wait longer than a day', () => {
  const ONE_DAY = 24 * 60 * 60 * 1000
  function withHeader(value: string): APICallError {
    return new APICallError({
      message: 'rate limited',
      url: 'https://provider.test/v1/chat',
      requestBodyValues: {},
      statusCode: 429,
      responseHeaders: { 'retry-after': value },
      isRetryable: true
    })
  }

  test('caps a huge seconds value at one day, below the timer limit', () => {
    expect(classifyAIChatError(withHeader('2592000')).retryAfterMs).toBe(ONE_DAY)
    expect(ONE_DAY).toBeLessThan(2 ** 31 - 1)
  })

  test('caps a far-future HTTP date at one day too', () => {
    const date = new Date(Date.now() + 14 * ONE_DAY).toUTCString()
    expect(classifyAIChatError(withHeader(date)).retryAfterMs).toBe(ONE_DAY)
  })

  test('speaks a wait in the unit it reads naturally in', () => {
    expect(rateLimitWaitUnit(30_000)).toBe('seconds')
    expect(rateLimitWaitUnit(60_000)).toBe('minutes')
    expect(rateLimitWaitUnit(3_600_000)).toBe('hours')
    expect(rateLimitWaitUnit(ONE_DAY)).toBe('hours')
  })
})

describe('a stream that stopped on a rate limit', () => {
  test('keeps the wait its cause carried', () => {
    const cause = new APICallError({
      message: 'rate limited',
      url: 'https://provider.test/v1/chat',
      requestBodyValues: {},
      statusCode: 429,
      responseHeaders: { 'retry-after': '9' },
      isRetryable: true
    })
    const stream = new StreamProviderError({
      message: 'rate limited',
      statusCode: 429,
      isRetryable: true,
      cause
    })
    expect(classifyAIChatError(stream).reason).toBe('rate-limit')
    expect(classifyAIChatError(stream).retryAfterMs).toBe(9_000)
  })
})

describe('a refused request that names tokens but not the key', () => {
  test('an output limit the provider rejects is not a bad API key', () => {
    // DeepSeek's 400 for a reply allowance past its maximum; Pairdraw's default is 16 384.
    const deepSeek = apiError(
      400,
      'Invalid max_tokens value, the valid range of max_tokens is [1, 8192]'
    )
    // OpenAI's 400 for an output limit the model does not take.
    const openAI = apiError(400, "Invalid 'max_tokens': integer above maximum value.")
    for (const error of [deepSeek, openAI]) {
      expect(classifyAIChatError(error).reason).not.toBe('authentication')
    }
  })
})
