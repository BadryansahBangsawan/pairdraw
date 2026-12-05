import { describe, expect, test } from 'bun:test'

import { scrubDiagnosticText } from '@/app/diagnostics/scrub'

import { scrubDiagnosticText as scrubBase } from '#tests/helpers/diagnostics-base-scrub'

/** Secret values, short and mixed, that must not survive a scrub the base already redacted. */
const VALUES = ['abcdefghij', 'MySecretZig123']

/** The shapes a credential appears in: headers, assignments, JSON, tokens, and personal data. */
const TEMPLATES: ((value: string) => string)[] = [
  (value) => `Bearer ${value}`,
  (value) => `Authorization: Bearer ${value}`,
  (value) => `Authorization: Basic ${value}`,
  (value) => `Authorization: Digest username="${value}", response="6629fae"`,
  (value) =>
    `Authorization: AWS4-HMAC-SHA256 Credential=${value}/20261206/us-east-1/s3/aws4_request, Signature=abc`,
  (value) => `Authorization: Negotiate ${value}`,
  (value) => `Authorization: NTLM ${value}`,
  (value) => `Authorization: OAuth ${value}`,
  (value) => `Proxy-Authorization: Basic ${value}`,
  (value) => `Authorization: Bot ${value}`,
  (value) => `Authorization: ${value}`,
  (value) => `X-Custom-Token: Bearer ${value}`,
  (value) => `auth-token: ${value}`,
  (value) => `x-api-key: ${value}`,
  (value) => `Cookie: a=${value}`,
  (value) => `Set-Cookie: a=${value}; Path=/`,
  (value) => `api_key=${value}`,
  (value) => `password: ${value}`,
  (value) => JSON.stringify({ api_key: value }),
  (value) => `{"token":"${value}"}`,
  (value) => `-----BEGIN PRIVATE KEY-----\n${value}\n-----END PRIVATE KEY-----`,
  (value) => `/Users/${value}/app/x.ts`,
  (value) => `${value}@example.com`
]

const SCHEME_SPACE =
  /^((?:Proxy-)?Authorization: (?:Bearer|Basic|Digest|Negotiate|NTLM|OAuth|AWS4-HMAC-SHA256)) /
/** The containers a credential line arrives in. */
const WRAPPERS: ((line: string) => string)[] = [
  (line) => line,
  (line) => `'${line}'`,
  (line) => `"${line}"`,
  (line) => JSON.stringify({ message: line }),
  (line) => JSON.stringify({ body: JSON.stringify({ message: line }) }),
  (line) => `Error 401: ${line}`,
  (line) => `{${line}}`,
  (line) => `[${line}]`,
  (line) => JSON.stringify({ a: { b: { c: line } } }, null, 2),
  (line) => `{"msg":"${line.replaceAll('\n', '\\n')}"`,
  (line) => `{"msg":"${line}"}`,
  // A wrapped header dump folds a line ending before the value or the separator.
  (line) => line.replace(' ', '\n'),
  (line) => line.replace(' ', '\r\n'),
  (line) => line.replace(/[=:]/, (separator) => `\n${separator}`),
  (line) => JSON.stringify({ msg: line.replace(' ', '\n') }),
  // A known scheme word folded onto its own line before the value.
  (line) => line.replace(SCHEME_SPACE, '$1\n'),
  (line) => line.replace(SCHEME_SPACE, '$1\r\n'),
  (line) => JSON.stringify({ msg: line.replace(SCHEME_SPACE, '$1\n') })
]

/** Every generated case where the base scrubber redacted the secret. */
function cases(): { text: string; secret: string }[] {
  const generated: { text: string; secret: string }[] = []
  for (const template of TEMPLATES) {
    for (const value of VALUES) {
      for (const wrap of WRAPPERS) {
        const text = wrap(template(value))
        if (scrubBase(text).includes(value)) continue
        generated.push({ text, secret: value })
      }
    }
  }
  return generated
}

/** The exact number of cases the base already redacts; an empty corpus must fail. */
const EXPECTED_CASES = 424

describe('leak regression against the base scrubber', () => {
  test('never keeps a secret the base scrubber redacted', () => {
    const generated = cases()
    expect(generated).toHaveLength(EXPECTED_CASES)
    const failures = generated.filter(({ text, secret }) =>
      scrubDiagnosticText(text).includes(secret)
    )
    expect(failures.map(({ text }) => text)).toEqual([])
  })
})
