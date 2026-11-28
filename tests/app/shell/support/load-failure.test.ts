import { describe, expect, test } from 'bun:test'

import { describeEnvironment } from '@/app/shell/support/detect'
import type { SupportEnvironment } from '@/app/shell/support/detect'
import { bootFailureNotice } from '@/app/shell/support/guidance'
import { classifyLoadFailure } from '@/app/shell/support/load-failure'

const browser: SupportEnvironment = describeEnvironment({
  userAgent:
    'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36',
  maxTouchPoints: 0
})

describe('a failed boot load reads as the reason the user needs', () => {
  test('a blocked or missing download names the network', () => {
    expect(
      classifyLoadFailure(
        'TypeError: Failed to fetch dynamically imported module: /assets/boot.js',
        []
      )
    ).toBe('blocked')
    expect(classifyLoadFailure('NetworkError when attempting to fetch resource.', [])).toBe(
      'blocked'
    )
    expect(classifyLoadFailure('WebAssembly.instantiate(): expected magic word', [])).toBe(
      'blocked'
    )
  })

  test('an engine without the support baseline names the browser', () => {
    expect(classifyLoadFailure('anything', ['WebAssembly', 'structuredClone'])).toBe('unsupported')
  })

  test('anything else stays unknown', () => {
    expect(classifyLoadFailure('Cannot read properties of undefined', [])).toBe('unknown')
  })
})

describe('the load failure notice', () => {
  test('says the app could not load, why, and offers a reload', () => {
    const notice = bootFailureNotice(browser, new TypeError('Failed to fetch'), {
      reason: 'blocked',
      locale: 'en'
    })
    expect(notice.heading).toBe('Pairdraw could not load')
    expect(notice.paragraphs.join(' ')).toMatch(/network/i)
    expect(notice.reload).toBe('Reload')
  })

  test('a browser problem points at the browser, in Indonesian when asked', () => {
    const notice = bootFailureNotice(browser, new Error('x'), {
      reason: 'unsupported',
      locale: 'id'
    })
    expect(notice.heading).toBe('Pairdraw tidak bisa dimuat')
    expect(notice.paragraphs.join(' ')).toMatch(/browser/i)
    expect(notice.reload).toBe('Muat ulang')
  })
})
