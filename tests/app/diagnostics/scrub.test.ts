import { describe, expect, test } from 'bun:test'

import { REDACTED, scrubDiagnosticText } from '@/app/diagnostics/scrub'

// Fake credentials are assembled from parts so that no complete key appears in the source,
// which secret scanners would flag.
const fake = {
  aws: ['AKIA', 'QYLPMN5HHHFPZAM2'].join(''),
  github: ['ghp_', 'a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8'].join(''),
  slack: ['xoxb', '1234567890', '0987654321', 'AbCdEfGhIjKlMnOpQrStUvWx'].join('-'),
  openai: ['sk', 'proj', 'Zx9Yw8Vu7Ts6Rq5Po4Nm3Lk2Ji1HgFeDcBa0'].join('-'),
  anthropic: ['sk', 'ant', 'api03', 'A'.repeat(93)].join('-'),
  stripe: ['sk', 'live', '51H8xYzAbCdEfGhIjKlMn'].join('_'),
  jwt: [
    'eyJhbGciOiJIUzI1NiJ9',
    'eyJzdWIiOiJqYW5lQGV4YW1wbGUuY29tIn0',
    'dozjgNryP4J3jVmNHl0w5N'
  ].join('.'),
  privateKey: [pemMarker('BEGIN'), 'MIIEpAIBAAKCAQEA3Tz2mr7SZiAMfQyuvBjM', pemMarker('END')].join(
    '\n'
  )
}

function pemMarker(edge: 'BEGIN' | 'END'): string {
  return ['-----', edge, ' RSA PRIVATE', ' KEY-----'].join('')
}

describe('scrubDiagnosticText', () => {
  test.each(Object.entries(fake))('redacts a %s credential', (_kind, secret) => {
    const scrubbed = scrubDiagnosticText(`Request failed with ${secret} attached`)
    expect(scrubbed).not.toContain(secret)
    expect(scrubbed).toStartWith('Request failed with ')
    expect(scrubbed).toEndWith(' attached')
  })

  test.each([
    [
      'a URL query and fragment',
      'fetch https://api.example.com/v1/chat?key=abc123&doc=Secret%20Plan#part failed',
      'fetch https://api.example.com/v1/chat failed'
    ],
    [
      'a query on a bare path, keeping ordinary question marks',
      'Failed to load /Designs/app.fig?token=abc123. Retry? Maybe',
      'Failed to load /Designs/app.fig Retry? Maybe'
    ],
    [
      'credentials in a URL',
      'GET https://admin:hunter2@example.com/x',
      'GET https://[redacted]@example.com/x'
    ],
    ['a bearer token', 'Authorization: Bearer abc.def', 'Authorization: Bearer [redacted]'],
    [
      'a Basic authorization value',
      'Authorization: Basic dXNlcjpwYXNz rejected',
      'Authorization: Basic [redacted] rejected'
    ],
    [
      'credential assignments',
      'api_key=short password: hunter2 key=abc client_secret="xyz"',
      'api_key=[redacted] password: [redacted] key=[redacted] client_secret=[redacted]'
    ],
    [
      'a key that contains slashes',
      ['Upload ', 'Zx9Yw8Vu7Ts6Rq5Po4Nm3', '/', 'Lk2Ji1HgFeDcBa0aB3cD4eF5', ' rejected'].join(''),
      'Upload [redacted]/[redacted] rejected'
    ],
    [
      'a home folder name with a space',
      'at /Users/Jane Doe/app/x.ts:1:1 and C:\\Users\\Jane Doe\\app\\y.ts:2:2',
      'at /Users/~/app/x.ts:1:1 and C:\\Users\\~\\app\\y.ts:2:2'
    ],
    ['an email address', 'No account for jane.doe@example.com.', 'No account for [redacted].'],
    [
      'the user name in home folders',
      'at file:///Users/jane/app/x.ts:1:1 and C:\\Users\\jane\\app\\y.ts:2:2 and /home/jane/z.ts',
      'at file:///Users/~/app/x.ts:1:1 and C:\\Users\\~\\app\\y.ts:2:2 and /home/~/z.ts'
    ]
  ])('removes %s', (_case, text, scrubbed) => {
    expect(scrubDiagnosticText(text)).toBe(scrubbed)
  })

  test.each([
    "undefined is not an object (evaluating 'node.parent?.children')",
    'Missing key: fills',
    'Basic authentication is not supported',
    'Retry? Maybe later'
  ])('keeps ordinary text: %s', (text) => {
    expect(scrubDiagnosticText(text)).toBe(text)
  })

  test('keeps code locations, package versions, and Safari stack frames', () => {
    const stack = [
      'TypeError: stops.map is not a function',
      '    at gradient (http://localhost:1420/packages/design-jsx/src/paints.ts:69:20)',
      '    at connect (http://localhost:1420/src/app/ai/models/settings/profile-editor/connection.ts:12:3)',
      '    at render (http://localhost:1420/src/components/libraries/review/LibraryComparisonPreview.vue:40:7)',
      '    at node_modules/.bun/vue@3.5.41/node_modules/vue/dist/vue.js:12:3',
      'merge@http://localhost:1420/src/app/ai/chat/stream.ts:12:4'
    ].join('\n')
    expect(scrubDiagnosticText(stack)).toBe(stack)
  })

  // Error reports find a frame's source map by the chunk's file name, hash included.
  test('keeps built chunk names of the desktop app in stack frames', () => {
    const stack = [
      'Error: Cyclic component expansion at 124:3952',
      'p@tauri://localhost/assets/document-state-D5Yd3Le2.js:5630:98039',
      'map@[native code]',
      '    at p (tauri://localhost/assets/reactivity.esm-bundler-CnwMsHUC.js:1:2)',
      '    at q (tauri://localhost/assets/material-theme-palenight-B5W6OYN7.js:3:4)'
    ].join('\n')
    expect(scrubDiagnosticText(stack)).toBe(stack)
  })

  test('keeps built chunk names on the page origin of the web app', () => {
    // The second name is long enough that it would read as a key anywhere else.
    const stack = [
      '    at p (https://app.pairdraw.dev/assets/document-state-D5Yd3Le2.js:1:2)',
      '    at q (https://app.pairdraw.dev/assets/material-theme-palenight-B5W6OYN7.js:3:4)'
    ].join('\n')
    const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'location')
    Object.defineProperty(globalThis, 'location', {
      value: { origin: 'https://app.pairdraw.dev' },
      configurable: true
    })
    try {
      expect(scrubDiagnosticText(stack)).toBe(stack)
    } finally {
      if (descriptor) Object.defineProperty(globalThis, 'location', descriptor)
      else Reflect.deleteProperty(globalThis, 'location')
    }
  })

  test('removes a chunk-shaped key in the query of a page-origin URL', () => {
    const token = ['Qw3rTy7uIo9pAs5dFg2hJk', 'Lz8xCv6bNm1Q', 'abcdefgh'].join('-')
    const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'location')
    Object.defineProperty(globalThis, 'location', {
      value: { origin: 'https://app.pairdraw.dev' },
      configurable: true
    })
    try {
      const scrubbed = scrubDiagnosticText(
        `fetch HTTPS://app.pairdraw.dev/index.html?/${token}.js failed`
      )
      expect(scrubbed).not.toContain(token)
    } finally {
      if (descriptor) Object.defineProperty(globalThis, 'location', descriptor)
      else Reflect.deleteProperty(globalThis, 'location')
    }
  })

  test('removes a chunk-shaped key from another host', () => {
    const url = 'https://cdn.example.com/static/assets/Qw3rTy7uIo9pAs5dFg2hJk-abcdefgh.js'
    expect(scrubDiagnosticText(`fetch ${url} failed`)).toBe(
      'fetch https://cdn.example.com/static/assets/[redacted].js failed'
    )
  })

  test('still removes a key shaped like a path before a script extension', () => {
    const key = ['Zx9Yw8Vu7Ts6Rq5Po4Nm3', 'Lk2Ji1HgFeDcBa0aB3cD4eF5'].join('/')
    expect(scrubDiagnosticText(`fetch https://cdn.example.com/${key}.js failed`)).toBe(
      'fetch https://cdn.example.com/[redacted]/[redacted].js failed'
    )
  })

  test.each([
    [
      'a JSON-quoted api_key',
      `{"api_key":"${['my', 'short', 'secret', '123'].join('_')}"}`,
      ['my', 'short', 'secret', '123'].join('_')
    ],
    [
      'a JSON-quoted password',
      `{"password":"${['Super', 'Secret', 'Pass!'].join('')}"}`,
      ['Super', 'Secret', 'Pass!'].join('')
    ],
    [
      'a 39-char Google/Gemini API key',
      `Request failed: invalid key ${['AIza', 'SyAbCdEfGhIjKlMnOpQrStUvWxYz1234567'].join('')}`,
      ['AIza', 'SyAbCdEfGhIjKlMnOpQrStUvWxYz1234567'].join('')
    ],
    [
      'a Cookie header value',
      `Cookie: session=${['a1b2c3d4e5f6', 'a1b2c3d4e5f6', 'a1b2c3d4'].join('')}`,
      ['a1b2c3d4e5f6', 'a1b2c3d4e5f6', 'a1b2c3d4'].join('')
    ],
    [
      'a non-standard Authorization scheme secret',
      `Authorization: ApiKey ${['my', 'secret', '987654'].join('_')}`,
      ['my', 'secret', '987654'].join('_')
    ],
    [
      'a JSON-quoted access_token',
      `{"access_token":"${['tok', 'short', '456'].join('_')}"}`,
      ['tok', 'short', '456'].join('_')
    ],
    [
      'a JSON-quoted apiKey',
      `{"apiKey":"${['camel', 'key', '789'].join('_')}"}`,
      ['camel', 'key', '789'].join('_')
    ],
    [
      'a JSON-quoted client_secret',
      `{"client_secret":"${['cli', 'sec', '012'].join('_')}"}`,
      ['cli', 'sec', '012'].join('_')
    ],
    [
      'a JSON-quoted token',
      `{"token":"${['bare', 'tok', '345'].join('_')}"}`,
      ['bare', 'tok', '345'].join('_')
    ],
    [
      'a JSON-quoted x-api-key',
      `{"x-api-key":"${['hdr', 'key', '678'].join('_')}"}`,
      ['hdr', 'key', '678'].join('_')
    ],
    [
      'a Set-Cookie header value',
      `Set-Cookie: sid=${['99aa88bb77cc', '66dd55ee44ff'].join('')}; Path=/; HttpOnly`,
      ['99aa88bb77cc', '66dd55ee44ff'].join('')
    ],
    [
      'a lowercase Windows user folder name',
      'at c:\\users\\alice\\secret-project\\index.ts:1:1',
      'alice'
    ]
  ])('redacts %s', (_case, text, secret) => {
    expect(scrubDiagnosticText(text)).not.toContain(secret)
  })

  test('redacts credentials after authorization schemes that contain digits', () => {
    const hmacSecret = ['sig', 'fake', '123456'].join('_')
    expect(scrubDiagnosticText(`Authorization: hmac-sha256 ${hmacSecret}`)).toBe(
      'Authorization: [redacted]'
    )
    const credential = ['fake', 'key', '20261206'].join('_')
    expect(
      scrubDiagnosticText(
        `Authorization: AWS4-HMAC-SHA256 Credential=${credential}/20261206/us-east-1/s3/aws4_request`
      )
    ).toBe('Authorization: AWS4-HMAC-SHA256 [redacted]')
  })

  test('keeps prose after an Authorization header', () => {
    expect(scrubDiagnosticText('Authorization: failed to authenticate')).toBe(
      'Authorization: failed to authenticate'
    )
    expect(scrubDiagnosticText('Authorization: missing header')).toBe(
      'Authorization: missing header'
    )
  })

  test('redacts common token and secret keys and escaped JSON', () => {
    expect(scrubDiagnosticText('x-auth-token: fake_header_token')).toBe('x-auth-token: [redacted]')
    expect(scrubDiagnosticText('{"auth_token":"fake_auth"}')).toBe('{"auth_token":"[redacted]"}')
    expect(scrubDiagnosticText('{"id_token":"fake_id"}')).toBe('{"id_token":"[redacted]"}')
    expect(scrubDiagnosticText('{"session_token":"fake_session"}')).toBe(
      '{"session_token":"[redacted]"}'
    )
    expect(scrubDiagnosticText('api_secret=fake_secret')).toBe('api_secret=[redacted]')
    expect(scrubDiagnosticText('{"body":"{\\"api_key\\":\\"fake_json_secret\\"}"}')).toBe(
      '{"body":"{\\"api_key\\":\\"[redacted]\\"}"}'
    )
  })

  test('scrubs a 100k-character line without catastrophic backtracking', () => {
    const line = `${'token-'.repeat(20_000)}tail`
    const started = performance.now()
    scrubDiagnosticText(line)
    expect(performance.now() - started).toBeLessThan(1_000)
  })

  test('redacts only the cookie value inside surrounding text', () => {
    expect(
      scrubDiagnosticText('Request failed (Cookie: session=fake_session_value) at /index.js')
    ).toBe('Request failed (Cookie: [redacted]) at /index.js')
    expect(scrubDiagnosticText('Set-Cookie: sid=fake_sid_value; Path=/; HttpOnly')).toBe(
      'Set-Cookie: [redacted]; Path=/; HttpOnly'
    )
  })

  test('preserves surrounding structure when redacting JSON headers, schemes, and cookies', () => {
    const secret = ['my', 'secret', '987654'].join('_')
    expect(scrubDiagnosticText(`Authorization: ApiKey ${secret}`)).toBe(
      'Authorization: ApiKey [redacted]'
    )
    expect(scrubDiagnosticText(`Authorization: Bearer ${fake.jwt}`)).toBe(
      'Authorization: Bearer [redacted]'
    )
    expect(scrubDiagnosticText(`Cookie: session=${secret}\nHost: api.example.com`)).toBe(
      'Cookie: [redacted]\nHost: api.example.com'
    )
    expect(scrubDiagnosticText(`{"cookie":"session=${secret}","ok":true}`)).toBe(
      '{"cookie":"[redacted]","ok":true}'
    )
    expect(scrubDiagnosticText('at c:\\users\\alice\\secret-project\\index.ts:1:1')).toBe(
      'at c:\\users\\~\\secret-project\\index.ts:1:1'
    )
  })

  // A line of one repeated character makes every rule's scan cost repeat at every position, which
  // quadratic backtracking turns into seconds at this size.
  test.each(['=', ';', ',', '{'])('scrubs 100k and 200k lines of %p in linear time', (char) => {
    for (const length of [100_000, 200_000]) {
      const started = performance.now()
      scrubDiagnosticText(char.repeat(length))
      expect(performance.now() - started).toBeLessThan(200)
    }
  })

  test('scrubs long lines of any repeated character in linear time', () => {
    const chars = [
      ' ',
      '"',
      "'",
      '`',
      '(',
      ')',
      '[',
      ']',
      '}',
      ':',
      '/',
      '.',
      '?',
      '&',
      '#',
      '@',
      '-',
      '_',
      '%',
      '+',
      '~',
      '\\',
      'a',
      'Z',
      '1'
    ]
    for (const char of chars) {
      const started = performance.now()
      scrubDiagnosticText(char.repeat(200_000))
      expect(performance.now() - started).toBeLessThan(200)
    }
  })

  test('redacts comma-separated Digest and AWS4 authorization parameter values', () => {
    const accessKey = ['AKIA', 'ABCDEFGHIJKLMNOP'].join('')
    const signature = ['abc', '123', 'def456'].join('')
    const aws = `Authorization: AWS4-HMAC-SHA256 Credential=${accessKey}/20261206/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-date, Signature=${signature}`
    const scrubbedAws = scrubDiagnosticText(aws)
    expect(scrubbedAws).toBe('Authorization: AWS4-HMAC-SHA256 [redacted]')
    expect(scrubbedAws).not.toContain('20261206')
    expect(scrubbedAws).not.toContain(signature)

    const digest = `Authorization: Digest username="Mufasa", realm="testrealm@host.com", nonce="nonce123", uri="/dir/index.html", response="6629fae49393a05397450978507c4ef1"`
    expect(scrubDiagnosticText(digest)).toBe('Authorization: Digest [redacted]')
  })

  test('scrubs every adversarial line of 200k characters in linear time', () => {
    const units = [
      '=',
      ';',
      ',',
      '{',
      ' ',
      '"',
      "'",
      '`',
      '\\',
      ':',
      '/',
      '.',
      'a=',
      'http://',
      'https://',
      'tauri://',
      'file:///',
      'Authorization: ',
      'Cookie: ',
      ['-----BEGIN', 'PRIVATE KEY-----'].join(' '),
      `${['-----BEGIN', 'PRIVATE KEY-----'].join(' ')}\n`,
      `${['-----END', 'PRIVATE KEY-----'].join(' ')}\n`
    ]
    const slow = units.flatMap((unit) => {
      const line = unit.repeat(Math.ceil(200_000 / unit.length)).slice(0, 200_000)
      const started = performance.now()
      scrubDiagnosticText(line)
      const ms = performance.now() - started
      return ms > 200 ? [{ unit, ms }] : []
    })
    expect(slow).toEqual([])
  })

  test('redacts serialized and semicolon-separated authorization values', () => {
    const serialized = (header: string) => JSON.stringify({ Authorization: header, status: 401 })
    expect(
      scrubDiagnosticText(
        serialized(
          'Digest username="Mufasa", realm="host", nonce="abc123", response="6629fae49393a05397450978507c4ef1"'
        )
      )
    ).toBe('{"Authorization":"[redacted]","status":401}')
    expect(
      scrubDiagnosticText(serialized('OAuth oauth_consumer_key="abc", oauth_signature="xyz123"'))
    ).toBe('{"Authorization":"[redacted]","status":401}')
    expect(
      scrubDiagnosticText(
        'Authorization: Digest username=Mufasa; realm=host; nonce=abc123; response=6629fae49393a05397450978507c4ef1'
      )
    ).toBe('Authorization: Digest [redacted]')
    expect(
      scrubDiagnosticText(
        'Authorization: AWS4-HMAC-SHA256 Credential=MYKEY123456/20261206/us-east-1/s3/aws4_request; SignedHeaders=host; Signature=abc123def4567890'
      )
    ).toBe('Authorization: AWS4-HMAC-SHA256 [redacted]')
  })

  test('redacts escaped-JSON authorization headers at every nesting level', () => {
    const scrubbed = (body: string) =>
      scrubDiagnosticText(JSON.stringify({ headers: JSON.stringify(JSON.parse(body)) }))
    expect(scrubbed('{"Authorization":"Basic dXNlcjpwYXNz","ok":false}')).not.toContain(
      'dXNlcjpwYXNz'
    )
    expect(scrubbed('{"Authorization":"ApiKey my_secret_987654"}')).not.toContain(
      'my_secret_987654'
    )
    const aws = scrubbed(
      `{"Authorization":"AWS4-HMAC-SHA256 Credential=${fake.aws}/20261206/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-date, Signature=abc123def4567890"}`
    )
    expect(aws).not.toContain('20261206')
    expect(aws).not.toContain('abc123def4567890')
    const bearer = scrubbed('{"Authorization":"Bearer my_secret_token_123","status":401}')
    expect(bearer).not.toContain('my_secret_token_123')
    expect(scrubDiagnosticText('Authorization: HMAC_SHA256 sig_fake_123456')).toBe(
      'Authorization: [redacted]'
    )
  })

  test('redacts every cookie pair and keeps Set-Cookie attributes', () => {
    expect(scrubDiagnosticText('Cookie: a=secret1; b=secret2')).toBe('Cookie: [redacted]')
    expect(scrubDiagnosticText('Request failed (Cookie: a=secret1; b=secret2) at /index.js')).toBe(
      'Request failed (Cookie: [redacted]) at /index.js'
    )
    expect(scrubDiagnosticText('Set-Cookie: a="secret;123"; Path=/; HttpOnly')).toBe(
      'Set-Cookie: [redacted]; Path=/; HttpOnly'
    )
    const escaped = JSON.stringify({ headers: '{"Cookie":"a=secret1; b=secret2"}' })
    expect(scrubDiagnosticText(escaped)).not.toContain('secret1')
    expect(scrubDiagnosticText(escaped)).not.toContain('secret2')
    const escapedSetCookie = JSON.stringify({
      headers: '{"Set-Cookie":"a=secret; Path=/; HttpOnly"}'
    })
    expect(scrubDiagnosticText(escapedSetCookie)).not.toContain('secret')
  })

  test('redacts common key variants and escaped JSON secret values', () => {
    for (const key of [
      'x_api_key',
      'accessToken',
      'refreshToken',
      'clientSecret',
      'apiSecret',
      'secretKey'
    ]) {
      const short = 's1'
      expect(scrubDiagnosticText(`{"${key}":"${short}","ok":true}`)).not.toContain(short)
    }
    const escapedQuote = JSON.stringify({ body: '{"api_key":"sec\\"ret","ok":true}' })
    expect(scrubDiagnosticText(escapedQuote)).not.toContain('ret')
    const doubleEscaped = JSON.stringify({ outer: '{"body":"{\\"api_key\\":\\"sec123\\"}"}' })
    expect(scrubDiagnosticText(doubleEscaped)).not.toContain('sec123')
  })

  test('keeps home folder redaction inside JSON strings', () => {
    expect(scrubDiagnosticText('{"dir":"/Users/alice","ok":true}')).toBe(
      '{"dir":"/Users/~","ok":true}'
    )
    expect(scrubDiagnosticText('{"dir":"/home/alice","ok":true}')).toBe(
      '{"dir":"/home/~","ok":true}'
    )
    expect(scrubDiagnosticText('{"dir":"C:/Users/alice","ok":true}')).toBe(
      '{"dir":"C:/Users/~","ok":true}'
    )
    expect(scrubDiagnosticText('{"path":"C:\\\\Users\\\\alice\\\\app\\\\x.ts"}')).not.toContain(
      'alice'
    )
  })

  test('keeps the delimiters around a redacted value', () => {
    expect(
      scrubDiagnosticText('Request failed (Authorization: Bearer my_secret_token_123) at /x.ts')
    ).toBe('Request failed (Authorization: Bearer [redacted]) at /x.ts')
    expect(scrubDiagnosticText('[Authorization: Bearer my_secret_token_123]')).toBe(
      '[Authorization: Bearer [redacted]]'
    )
    expect(scrubDiagnosticText('Failed (api_key=abc123) now')).toBe(
      'Failed (api_key=[redacted]) now'
    )
    expect(scrubDiagnosticText('[https://api.example.com/v1/chat?key=secret123]')).toBe(
      '[https://api.example.com/v1/chat]'
    )
    expect(scrubDiagnosticText('[/Designs/app.fig?token=secret123]')).toBe('[/Designs/app.fig]')
    expect(
      scrubDiagnosticText(JSON.stringify({ body: '{"path":"/Designs/app.fig?token=secret123"}' }))
    ).toBe('{"body":"{\\"path\\":\\"/Designs/app.fig\\"}"}')
    expect(
      scrubDiagnosticText(
        'Authorization: Digest username="Mufasa", response="6629fae49393a05397450978507c4ef1", failed'
      )
    ).toBe('Authorization: Digest [redacted], failed')
  })

  test('keeps prose and JSON values that only look like keys', () => {
    for (const text of [
      'Missing token: fills',
      "SyntaxError: Unexpected token: 'a'",
      'interface Props { token: string; count: number }',
      '{"hasToken":false,"token":null,"status":200}',
      'const result = key = [redacted]',
      'Authorization: Basic authentication is not supported',
      'Authorization: user-not-found',
      'Cookie: disabled in browser',
      'Bearer tokens must be sent in the Authorization header',
      'at /packages/scene-graph/src/some-very-long-directory-name-exceeding-40-chars/index.ts:1:1',
      'at foo@bar.ts:1:1'
    ]) {
      const scrubbed = scrubDiagnosticText(text)
      expect(scrubbed).toBe(
        text.replace('some-very-long-directory-name-exceeding-40-chars', '[redacted]')
      )
    }
  })

  test('keeps scrubbed JSON parseable', () => {
    const payload = {
      headers: '{"Authorization":"Basic dXNlcjpwYXNz","ok":false}',
      body: '{"Cookie":"a=secret; b=secret2"}'
    }
    const scrubbed = scrubDiagnosticText(JSON.stringify(payload))
    expect(() => JSON.parse(scrubbed)).not.toThrow()
    expect(scrubbed).not.toContain('dXNlcjpwYXNz')
    expect(scrubbed).not.toContain('secret')
  })
  test('redacts spaced, quoted, split, and serialized header values', () => {
    expect(
      scrubDiagnosticText(`Authorization:${' '.repeat(20_000)}, Authorization: Basic dXNlcjpwYXNz`)
    ).not.toContain('dXNlcjpwYXNz')
    expect(scrubDiagnosticText('Authorization: Basic "dXNlcjpwYXNz"')).toBe(
      'Authorization: Basic [redacted]'
    )
    expect(scrubDiagnosticText('Authorization: ApiKey "my_secret_987654"')).toBe(
      'Authorization: ApiKey [redacted]'
    )
    expect(scrubDiagnosticText('Authorization: HMAC_SHA256 "sig_123456"')).toBe(
      'Authorization: [redacted]'
    )
    expect(scrubDiagnosticText('Authorization: Bearer part1Secret99 part2Secret88')).toBe(
      'Authorization: Bearer [redacted]'
    )
    expect(
      scrubDiagnosticText(
        'Authorization: Digest username="Doe, John", qop="auth,auth-int", response="6629fae"'
      )
    ).toBe('Authorization: Digest [redacted]')
  })
  test('redacts every cookie pair, an empty first cookie, and folded Set-Cookie', () => {
    expect(scrubDiagnosticText('Cookie: a=; b=sec2')).toBe('Cookie: [redacted]')
    expect(scrubDiagnosticText('Set-Cookie: a=sec1; Path=/, b=sec2; Path=/')).toBe(
      'Set-Cookie: [redacted]; Path=/, [redacted]; Path=/'
    )
    expect(scrubDiagnosticText('Set-Cookie: a="sec;1"; Path=/')).toBe(
      'Set-Cookie: [redacted]; Path=/'
    )
  })
  test('keeps header lines apart across CRLF endings', () => {
    expect(scrubDiagnosticText('Authorization:\r\nPort=8080\r\nHost: example.com')).toBe(
      'Authorization:\r\nPort=8080\r\nHost: example.com'
    )
    expect(scrubDiagnosticText('Cookie: a=sec1;\r\nUser=alice\r\nHost: example.com')).toBe(
      'Cookie: [redacted]\r\nUser=alice\r\nHost: example.com'
    )
  })
  test('redacts camelCase and x_ keys in JSON and text', () => {
    const scrubbed = scrubDiagnosticText(
      '{"xApiKey":"s1","bearerToken":"s2","webhookSecret":"s3","signingKey":"s4","dbPassword":"s5","ok":true}'
    )
    expect(typeof JSON.parse(scrubbed)).toBe('object')
    for (const key of ['xApiKey', 'bearerToken', 'webhookSecret', 'signingKey', 'dbPassword']) {
      expect(scrubbed).toContain(`"${key}":"[redacted]"`)
    }
    expect(scrubbed).toContain('"ok":true')
    expect(scrubDiagnosticText('api_key = shortsecret and password = hunter')).toBe(
      'api_key = [redacted] and password = [redacted]'
    )
  })
  test('keeps long URLs, stack frames, and PEM blobs while redacting keys', () => {
    const url = `https://api.example.com/v1/${'a'.repeat(280)}/end?key=secret123`
    const scrubbedURL = scrubDiagnosticText(`fetch ${url} failed`)
    expect(scrubbedURL).toContain('https://api.example.com/v1/')
    expect(scrubbedURL).not.toContain('secret123')
    const frame = `at p (tauri://localhost/assets/${'x'.repeat(150)}/document-state-D5Yd3Le2.js:1:2)`
    const scrubbedFrame = scrubDiagnosticText(frame)
    expect(scrubbedFrame).toContain('document-state-D5Yd3Le2.js:1:2')
    expect(scrubbedFrame).toContain('tauri://localhost')
    expect(scrubDiagnosticText(`data ${'QUJD'.repeat(51)}== end`)).toBe('data [redacted] end')
    const pemLine = ['-----BEGIN', 'RSA PRIVATE KEY-----'].join(' ')
    const pemEnd = ['-----END', 'RSA PRIVATE KEY-----'].join(' ')
    const pem = JSON.stringify({ pem: `${pemLine}\n${'A'.repeat(260)}\n${pemEnd}`, ok: true })
    expect(scrubDiagnosticText(pem)).not.toContain('BEGIN RSA')
  })
  test('scrubs spaced and quoted adversarial authorization lines in linear time', () => {
    const inputs = [
      `Authorization:${' '.repeat(200_000)}`,
      `Authorization:${' '.repeat(20_000)}, Authorization: Basic dXNlcjpwYXNz`,
      'Authorization: "a '.repeat(15_000).slice(0, 200_000),
      '{"Authorization":"x '.repeat(15_000).slice(0, 200_000)
    ]
    const slow = inputs.flatMap((line) => {
      const started = performance.now()
      scrubDiagnosticText(line)
      const ms = performance.now() - started
      return ms > 200 ? [{ ms, length: line.length }] : []
    })
    expect(slow).toEqual([])
  })
  test('keeps every non-secret JSON field while redacting secret keys', () => {
    const serialized = JSON.stringify({
      Authorization: 'Bearer sec1',
      status: 'unauthorized',
      api_key: 'sec123',
      nested: { token: 'abc', note: 'keep me' }
    })
    const scrubbed = scrubDiagnosticText(serialized)
    expect(JSON.parse(scrubbed)).toEqual({
      Authorization: '[redacted]',
      status: 'unauthorized',
      api_key: '[redacted]',
      nested: { token: '[redacted]', note: 'keep me' }
    })
    const headers = JSON.stringify({
      headers: JSON.stringify({ Authorization: 'Basic dXNlcjpwYXNz', user: 'alice' })
    })
    expect(JSON.parse(scrubDiagnosticText(headers))).toEqual({
      headers: JSON.stringify({ Authorization: '[redacted]', user: 'alice' })
    })
  })
  test('parses scrubbed JSON of secret keys at several depths', () => {
    const payloads = [
      { api_key: 'sec123', ok: true },
      { Cookie: 'a=sec1; b=sec2', ok: true },
      { nested: [{ accessToken: 'tok_1' }, { note: 'kept' }] },
      { body: JSON.stringify({ clientSecret: 'sec', keep: 1 }) },
      { url: 'https://example.com/x?k=1', ok: true },
      {
        pem: [
          ['-----BEGIN', 'RSA PRIVATE KEY-----'].join(' '),
          'AAAA',
          ['-----END', 'RSA PRIVATE KEY-----'].join(' ')
        ].join('\n')
      }
    ]
    for (const payload of payloads) {
      const scrubbed = scrubDiagnosticText(JSON.stringify(payload))
      const parsed: unknown = JSON.parse(scrubbed)
      expect(parsed).toBeDefined()
      expect(scrubbed).not.toContain('sec1')
      expect(scrubbed).not.toContain('tok_1')
    }
  })
  test('keeps prose and file locations that only look like secrets', () => {
    for (const text of [
      'signature: mismatch credential: missing',
      'password: [redacted]',
      'key: foo-bar secret: my-component token: myMethodName',
      'Authorization: Basic authentication is not supported',
      'Missing token: fills',
      'accessToken: null'
    ]) {
      expect(scrubDiagnosticText(text)).toBe(text)
    }
    expect(scrubDiagnosticText('(/Users/Jane Doe)')).toBe('(/Users/~)')
    expect(scrubDiagnosticText('at user@domain.com:12:3')).toBe('at user@domain.com:12:3')
  })
  test('redacts every secret a diagnostic line can carry', () => {
    const base = ['my', 'secret', 'token', '123'].join('_')
    const header = ['my_secret', '987654'].join('_')
    const short = ['short', 'secret'].join('')
    const plain = ['my', 'secret'].join('')
    const digit = ['a1b2', 'c3d4'].join('')
    const tok = ['tok', '123456'].join('_')
    const hunt = ['hun', 'ter'].join('')
    const client = ['My', 'Client', 'Secret'].join('')
    const raw = ['raw', 'secret', 'token', '123'].join('_')
    const sid = ['secret', '123'].join('')
    const pemBody = ['ABCD', '1234'].join('')
    const pemBody2 = ['EFGH', '5678'].join('')
    const oauthCode = ['Secret', 'OAuth', 'Code'].join('')
    const bot = ['my', 'bot', 'token'].join('_')
    const custom = ['my', 'custom', 'token'].join('_')
    const jwt = ['my', 'jwt', 'token'].join('_')
    const inline = ['sec', '123'].join('')
    const basicShort = ['sh', 'ort'].join('')
    const cookieA = ['se', 'c1'].join('')
    const cookieB = ['se', 'c2'].join('')
    const tailToken = ['ret', '123'].join('')
    const pemBegin = ['-----BEGIN', 'PRIVATE KEY-----'].join(' ')
    const pemEnd = ['-----END', 'PRIVATE KEY-----'].join(' ')
    const jwtNone = ['eyJhbGciOiJub25lIn0', 'eyJzdWIiOiJ1c2VyIn0', ''].join('.')
    const corpus: [string, string[]][] = [
      [`Bearer ${base}`, [base]],
      [`Authorization:\nBearer ${base}`, [base]],
      [`Authorization: Bearer sec1, Bearer ${base}`, [base]],
      [`Authorization: Bearer ${short}`, [short]],
      ['Authorization: Basic ' + basicShort, [basicShort]],
      ['x-api-key: ' + plain, [plain]],
      [`x-api-key: ${header} failed`, [header]],
      [`Authorization: ${tok} rejected`, [tok]],
      [`Authorization: ${digit} failed`, [digit]],
      [`Authorization: ${header} status=401`, [header]],
      ['Authorization: Bearer sec)ret' + '1'.repeat(3), [tailToken]],
      ['Cookie: a=' + cookieA + '; api-key=' + short, [short]],
      ['(Cookie: a="sec)1"; b=' + cookieB + ')', ['b=' + cookieB]],
      ['Set-Cookie: path=' + sid + '; Path=/', [sid]],
      [`Authorization: Bot ${bot}`, [bot]],
      [`Authorization: Custom ${custom}`, [custom]],
      [`Authorization: JWT ${jwt}`, [jwt]],
      [`password: ${hunt}`, [hunt]],
      [`clientSecret: ${client}`, [client]],
      ['key = ' + plain + ' token = ' + plain + '2 secret = ' + plain + '3', [plain]],
      [
        'api_key=' + 'x'.repeat(512) + '!tail' + ['Secret'].join(''),
        ['tail' + ['Secret'].join('')]
      ],
      [
        'A1b2C3d4'.repeat(64) + 'TAIL' + ['1234567890XY'].join(''),
        ['TAIL' + ['1234567890XY'].join('')]
      ],
      [
        'sk-' + 'a'.repeat(512) + 'TAIL' + ['1234567890XYZ'].join(''),
        ['TAIL' + ['1234567890XYZ'].join('')]
      ],
      ['https://api.example.com/' + 'a'.repeat(2060) + '?code=' + oauthCode, [oauthCode]],
      ['https://a.com/x?foo=bar\\baz&code=123456', ['123456']],
      ['alice@s1.s2.s3.s4.s5.s6.s7.s8.s9.s10.example.com', ['alice']],
      [
        'AbCdEfGhIjKlMnOpQr1/AbCdEfGhIjKlMnOpQr2/AbCdEfGhIjKlMnOpQr3/AbCdEfGhIjKlMnOpQr4==',
        ['AbCdEfGhIjKlMnOpQr2']
      ],
      [
        `${pemBegin}\n${pemBody}\n${['-----END', 'FAKE-----'].join(' ')}\n${pemBody2}\n${pemEnd}`,
        [pemBody, pemBody2]
      ],
      [
        'Error 401: {"api_key":"' + inline + '","password":"' + hunt + '","ok":false}',
        [inline, hunt]
      ],
      [JSON.stringify({ api_key: inline, password: hunt }, null, 2), [inline, hunt]],
      ['{"api_key":"' + inline + '","data":"' + 'a'.repeat(40), [inline]],
      [`token: ${base} api_key=${base}`, [base]],
      [`x-auth-token: ${base}`, [base]],
      [
        'Authorization: Digest username="Doe, John", qop="auth,auth-int", response="6629fae"',
        ['6629fae']
      ],
      [jwtNone, [jwtNone.split('.')[0]]],
      [`Cookie: ${raw}`, [raw]],
      [
        'Log: {"Authorization":"Bearer ' + cookieA + '\\\\\\\\","api_key":"' + cookieB + '"}',
        [cookieA, cookieB]
      ]
    ]
    for (const [line, secrets] of corpus) {
      const scrubbed = scrubDiagnosticText(line)
      for (const secret of secrets) expect(scrubbed).not.toContain(secret)
    }
  })
  test('scrubs deep, pretty, prefixed, and truncated JSON without losing fields', () => {
    const deep = '{"a":'.repeat(18000) + '"x"' + '}'.repeat(18000)
    const scrubbedDeep = scrubDiagnosticText(deep)
    expect(scrubbedDeep).toContain(REDACTED)
    expect(scrubbedDeep).not.toContain('"x"')
    expect(() => JSON.parse(scrubbedDeep)).not.toThrow()
    const pretty = JSON.stringify(
      { a: { b: { c: { d: 'depth9_normal' } } }, api_key: 'sec123' },
      null,
      2
    )
    const parsed = JSON.parse(scrubDiagnosticText(pretty))
    expect(JSON.stringify(parsed)).toContain('depth9_normal')
    expect(JSON.stringify(parsed)).not.toContain('sec123')
    const prefixed = scrubDiagnosticText('Error 401: {"api_key":"sec123","ok":false}')
    expect(JSON.parse(prefixed.slice(prefixed.indexOf('{')))).toEqual({
      api_key: '[redacted]',
      ok: false
    })
    const proto = scrubDiagnosticText('{"__proto__":{"api_key":"sec123"},"ok":true}')
    expect(JSON.parse(proto)).toEqual({ ['__proto__']: { api_key: '[redacted]' }, ok: true })
    expect(proto).toContain('__proto__')
  })
  test('keeps metadata, CSS properties, and stack file locations', () => {
    const metadata =
      '{"primaryKey":123,"hotKey":"Cmd+K","tokenCount":512,"cookiePolicy":"lax","signatureMethod":"RS256","authorizationStatus":"failed","passwordLength":8}'
    expect(scrubDiagnosticText(metadata)).toContain('"primaryKey":123')
    expect(scrubDiagnosticText(metadata)).toContain('"hotKey":"Cmd+K"')
    expect(scrubDiagnosticText(metadata)).toContain('"signatureMethod":"RS256"')
    expect(scrubDiagnosticText('--token-size: 16px;')).toBe('--token-size: 16px;')
    const frame = 'at p (tauri://localhost/assets/x/document-state-D5Yd3Le2.js:1:2)'
    expect(scrubDiagnosticText(frame)).toContain('document-state-D5Yd3Le2.js:1:2')
  })
})
