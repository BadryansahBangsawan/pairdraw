import { compact } from 'es-toolkit'

export const REDACTED = '[redacted]'

/** A pattern and what replaces each match, applied with `String.replace`. */
type ScrubRule = readonly [
  pattern: RegExp,
  replacement: string | ((match: string, offset: number, text: string) => string)
]

/** Nested values past this depth are redacted whole, so a deep document cannot overflow. */
const MAX_JSON_DEPTH = 64
function isWordChar(char: string | undefined): boolean {
  if (!char) return false
  const code = char.charCodeAt(0)
  return (
    (code >= 48 && code <= 57) ||
    (code >= 65 && code <= 90) ||
    (code >= 97 && code <= 122) ||
    code === 95
  )
}

/** Parts of a key that name a credential, snake, kebab, or camel case. */
const SECRET_PARTS: Record<string, true> = {
  token: true,
  tokens: true,
  secret: true,
  secrets: true,
  password: true,
  passwd: true,
  credential: true,
  credentials: true,
  signature: true,
  apikey: true,
  cookie: true,
  cookies: true,
  authorization: true,
  auth: true,
  key: true,
  keys: true
}
/** Keys that describe metadata about a credential rather than hold one. */
const METADATA_KEYS: Record<string, true> = {
  primarykey: true,
  hotkey: true,
  tokencount: true,
  passwordlength: true,
  cookiepolicy: true,
  signaturemethod: true,
  authorizationstatus: true
}
/** Bare keys whose colon is prose until the value proves itself. */
const PROSE_KEYS: Record<string, true> = {
  key: true,
  token: true,
  secret: true,
  signature: true,
  credential: true
}

function splitKeyParts(key: string): string[] {
  return compact(
    key
      .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
      .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
      .split(/[^A-Za-z0-9]+/)
  ).map((part) => (part.toLowerCase() || part).replace(/\d+$/, ''))
}

function isSecretKey(key: string): boolean {
  const normalized = key.replace(/[^A-Za-z0-9]/g, '').toLowerCase()
  if (Object.hasOwn(METADATA_KEYS, normalized)) return false
  return splitKeyParts(key).some((part) => Object.hasOwn(SECRET_PARTS, part))
}

function setKey(target: Record<string, unknown>, key: string, value: unknown): void {
  Object.defineProperty(target, key, {
    value,
    enumerable: true,
    configurable: true,
    writable: true
  })
}

function unquote(value: string): string {
  return value.replace(/^\\*["'`]|\\*["'`]$/g, '')
}

/** A value that reads as a credential in prose: long, with a digit, or punctuated. */
function looksLikeCredential(value: string, punctuated = true): boolean {
  const inner = unquote(value)
  if (inner.length >= 16 || /\d/.test(inner)) return true
  if (punctuated && inner.length >= 6 && /[._~+/=@-]/.test(inner)) return true
  return inner.length >= 8 && /[A-Z]/.test(inner) && /[a-z]/.test(inner)
}

/** A token that reads like an error code or prose word, not a secret. */
function looksLikeProseWord(word: string): boolean {
  return word.length < 16 && !/\d/.test(word)
}

function countBackslashes(text: string, quoteIndex: number): number {
  let count = 0
  for (let index = quoteIndex - 1; index >= 0 && text[index] === '\\'; index -= 1) count += 1
  return count
}

/** The index of the quote that closes the value opened at `level`, or -1. */
function closingQuote(
  text: string,
  from: number,
  quote: string,
  level: number,
  limit = text.length
): number {
  const parity = level % 2
  for (let index = from; index < limit; index += 1) {
    if (text[index] !== quote) continue
    if (countBackslashes(text, index) % 2 === parity) return index
  }
  return -1
}

function parseJSON(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return null
  }
}

/** A string value in a JSON document: nested JSON is scrubbed and re-serialized. */
function scrubJSONString(value: string, depth: number): string {
  const trimmed = value.trim()
  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    const parsed = parseJSON(trimmed)
    if (parsed && typeof parsed === 'object')
      return JSON.stringify(scrubJSONValue(parsed, depth + 1))
  }
  return scrubText(redactPrivateKeys(value))
}

/** Walks parsed JSON, redacting every value under a secret key. */
function scrubJSONValue(value: unknown, depth: number): unknown {
  if (typeof value === 'string') return scrubJSONString(value, depth)
  if (Array.isArray(value)) {
    if (depth >= MAX_JSON_DEPTH) return REDACTED
    return value.map((entry) => scrubJSONValue(entry, depth + 1))
  }
  if (!value || typeof value !== 'object') return value
  if (depth >= MAX_JSON_DEPTH) return REDACTED
  const result: Record<string, unknown> = {}
  for (const [key, entry] of Object.entries(value)) {
    if (isSecretKey(key) && entry !== null && typeof entry !== 'boolean') {
      setKey(result, key, REDACTED)
    } else {
      setKey(result, key, scrubJSONValue(entry, depth + 1))
    }
  }
  return result
}

/** The JSON starting at the first brace in a line, or null when there is none. */
function scrubJSONFragment(line: string): string | null {
  const start = line.search(/[{[]/)
  if (start === -1) return null
  const parsed = parseJSON(line.slice(start))
  if (!parsed || typeof parsed !== 'object') return null
  return line.slice(0, start) + JSON.stringify(scrubJSONValue(parsed, 0))
}

/** Reads the value after a JSON `"key":` from `start`, as [value, end]. */
function readJSONValue(text: string, start: number): [string, number] {
  if (start >= text.length) return ['', start]
  let cursor = start
  while (text[cursor] === '\\') cursor += 1
  if (text[cursor] === '"') {
    const close = closingQuote(text, cursor + 1, '"', cursor - start, start + 512)
    if (close === -1)
      return [
        text.slice(start, Math.min(text.length, start + 512)),
        Math.min(text.length, start + 512)
      ]
    return [text.slice(start, close + 1), close + 1]
  }
  while (cursor < text.length && cursor - start < 512 && !/[,}\]\n\r]/.test(text[cursor]))
    cursor += 1
  return [text.slice(start, cursor), cursor]
}

/** Redacts `"secretKey": value` pairs in JSON that does not parse, as when truncated. */
function scrubJSONPairs(text: string): string {
  if (!text.includes('{') || !text.includes('"')) return text
  const pair = /("(?:[^"\\]|\\.)*")\s*:\s*/g
  let result = ''
  let cursor = 0
  let match: RegExpExecArray | null
  while ((match = pair.exec(text))) {
    const key = unquote(match[1].replace(/\\"/g, '"'))
    if (!isSecretKey(key)) continue
    const valueStart = match.index + match[0].length
    const [, end] = readJSONValue(text, valueStart)
    result += text.slice(cursor, valueStart) + '"' + REDACTED + '"'
    cursor = end
    pair.lastIndex = end
  }
  return result + text.slice(cursor)
}

const HEADER_NAMES = [
  'proxy-authorization',
  'authorization',
  'set-cookie',
  'cookie',
  'x-auth-token',
  'x-api-key',
  'api-key'
]
const AUTH_SCHEMES: Record<string, true> = {
  basic: true,
  bearer: true,
  digest: true,
  apikey: true,
  'api-key': true,
  token: true,
  negotiate: true,
  ntlm: true,
  oauth: true,
  hawk: true,
  mac: true,
  'aws4-hmac-sha256': true
}
const COOKIE_ATTRIBUTES: Record<string, true> = {
  path: true,
  domain: true,
  expires: true,
  'max-age': true,
  secure: true,
  httponly: true,
  samesite: true,
  priority: true,
  partitioned: true
}

interface HeaderMatch {
  start: number
  name: string
  valueStart: number
  quote: string
  level: number
}

/** Reads the separator and opening quote after a header name, or null when there is none. */
function readHeaderValueStart(
  line: string,
  from: number
): { valueStart: number; quote: string; level: number } | null {
  let cursor = from
  while (line[cursor] === '\\') cursor += 1
  if (/["'`]/.test(line[cursor] ?? '')) cursor += 1
  while (line[cursor] === ' ' || line[cursor] === '\t') cursor += 1
  if (line[cursor] !== ':' && line[cursor] !== '=') return null
  cursor += 1
  while (line[cursor] === ' ' || line[cursor] === '\t') cursor += 1
  const quoteStart = cursor
  while (line[cursor] === '\\') cursor += 1
  const quote = /["'`]/.test(line[cursor] ?? '') ? line[cursor] : ''
  if (quote) cursor += 1
  return { valueStart: cursor, quote, level: quote ? cursor - 1 - quoteStart : 0 }
}

const HEADER_BY_FIRST = new Map<string, string[]>()
for (const name of HEADER_NAMES) {
  const first = HEADER_BY_FIRST.get(name[0]) ?? []
  first.push(name)
  HEADER_BY_FIRST.set(name[0], first)
}

/** Finds the next header at or after `from`, with no word character just before it. */
function findHeader(line: string, lower: string, from: number): HeaderMatch | null {
  for (let index = from; index < lower.length; index += 1) {
    const candidates = HEADER_BY_FIRST.get(lower[index] ?? '')
    if (!candidates) continue
    for (const name of candidates) {
      if (!lower.startsWith(name, index)) continue
      if (isWordChar(lower[index - 1]) || isWordChar(lower[index + name.length])) continue
      const value = readHeaderValueStart(line, index + name.length)
      if (value) return { start: index, name, ...value }
    }
  }
  return null
}

/** The scheme word at the start of an authorization value, when it is one. */
function authSchemePrefix(value: string): string {
  const match = /^([A-Za-z][A-Za-z0-9_-]{0,31})([ \t]+|$)/.exec(value)
  if (!match) return ''
  return Object.hasOwn(AUTH_SCHEMES, match[1].toLowerCase()) ? match[0] : ''
}

/** Whether a `Set-Cookie` segment is an attribute rather than a cookie pair. */
function isCookieAttribute(segment: string): boolean {
  const trimmed = segment.trim()
  const name = trimmed.split('=')[0]?.toLowerCase() ?? ''
  if (!Object.hasOwn(COOKIE_ATTRIBUTES, name)) return false
  return trimmed.toLowerCase() === name || trimmed[name.length] === '='
}

/** Redacts every cookie pair a `Set-Cookie` value holds, keeping its attributes. */
function redactSetCookieValue(value: string): string {
  if (!value.includes('=')) return value
  let result = ''
  let segmentStart = 0
  let quote = ''
  let level = 0
  let pairs = 0
  const flush = (end: number) => {
    const segment = value.slice(segmentStart, end)
    const keep = pairs > 0 && isCookieAttribute(segment)
    result += keep ? segment : segment.replace(segment.trim(), segment.trim() ? REDACTED : '')
    if (segment.includes('=') && !keep) pairs += 1
    segmentStart = end
  }
  for (let index = 0; index < value.length; index += 1) {
    const char = value[index]
    if (quote) {
      if (char === quote && countBackslashes(value, index) % 2 === level % 2) quote = ''
      continue
    }
    if (/["'`]/.test(char)) {
      quote = char
      level = countBackslashes(value, index)
      continue
    }
    if (char === ';' || char === ',') {
      flush(index)
      result += char
      segmentStart = index + 1
    }
  }
  flush(value.length)
  return result
}

/** Where a header value ends: a closing quote, a bracket at the same level, or the next header. */
function headerValueEnd(
  line: string,
  header: HeaderMatch,
  limit: number
): { valueEnd: number; closeEnd: number } {
  if (header.quote) {
    const close = closingQuote(line, header.valueStart, header.quote, header.level, limit)
    if (close !== -1) return { valueEnd: close - header.level, closeEnd: close + 1 }
  }
  let quote = ''
  for (let index = header.valueStart; index < limit; index += 1) {
    const char = line[index]
    if (quote) {
      if (char === quote && countBackslashes(line, index) % 2 === 0) quote = ''
      continue
    }
    if (/["'`]/.test(char)) {
      quote = char
      continue
    }
    if ((char === ')' || char === ']') && /[\s]|$/.test(line[index + 1] ?? ' ')) {
      return { valueEnd: index, closeEnd: index }
    }
  }
  return { valueEnd: limit, closeEnd: limit }
}

/** The first word of a value. */
function firstWordOf(value: string): string {
  return value.trim().split(/[ \t]/, 1)[0] ?? ''
}

/** Words in a value. */
function wordsLength(value: string): number {
  return (value.match(/\S+/g) ?? []).length
}

/** How much of a Digest, OAuth, or AWS value its `name=value` parameter list spans. */
function paramListLength(rest: string): number {
  let index = 0
  let end = 0
  while (index < rest.length) {
    while (rest[index] === ' ' || rest[index] === '\t') index += 1
    const start = index
    let quote = ''
    let level = 0
    while (index < rest.length) {
      const char = rest[index]
      if (quote) {
        if (char === quote && countBackslashes(rest, index) % 2 === level % 2) quote = ''
        index += 1
        continue
      }
      if (char === '"' || char === "'") {
        quote = char
        level = countBackslashes(rest, index)
        index += 1
        continue
      }
      if (char === ',') break
      if (char === ';' && /[ \t]/.test(rest[index + 1] ?? ' ')) break
      index += 1
    }
    if (!rest.slice(start, index).includes('=')) break
    end = index
    const separator = rest[index] === ';' && /[ \t]/.test(rest[index + 1] ?? ' ')
    if (rest[index] !== ',' && !separator) break
    index += 1
  }
  return end > 0 ? end : rest.length
}

/** The value length when an unknown scheme word precedes a credential-shaped word. */
function unknownSchemeLength(value: string): number {
  const [first = '', ...tail] = value.trim().split(/[ \t]+/)
  return tail.length > 0 && !looksLikeCredential(first) && looksLikeCredential(tail[0])
    ? value.length
    : 0
}

/** How much of a header value is a credential, keeping a scheme and trailing prose. */
function credentialWordsLength(value: string): number {
  const scheme = authSchemePrefix(value)
  if (!scheme) {
    const unknown = unknownSchemeLength(value)
    if (unknown > 0) return unknown
  }
  const rest = value.slice(scheme.length)
  if (rest.includes('=')) return scheme.length + paramListLength(rest)
  if (!scheme && wordsLength(rest) === 1 && looksLikeProseWord(rest.trim())) return 0
  const words = rest.match(/[ \t]*\S+/g) ?? []
  if (words.length === 1 && /\S/.test(words[0])) return scheme.length + words[0].length
  let consumed = scheme.length
  let index = 0
  while (index < words.length && looksLikeCredential(words[index])) {
    consumed += words[index].length
    index += 1
  }
  while (index < words.length) {
    if (!/[,;]$/.test(value[consumed - 1] ?? '')) break
    consumed -= 1
  }
  if (consumed > scheme.length) return consumed
  if (scheme && /\S/.test(rest)) return 0
  return scheme ? scheme.length : 0
}

/** The replacement and consumed length for an authorization or API-key value. */
function redactHeaderValue(name: string, value: string): { text: string; consumed: number } {
  if (name === 'x-api-key' || name === 'api-key' || name === 'x-auth-token') {
    return { text: REDACTED, consumed: value.length }
  }
  const consumed = credentialWordsLength(value)
  if (consumed === 0) return { text: value, consumed: value.length }
  const scheme = authSchemePrefix(value)
  return { text: `${scheme}${REDACTED}`, consumed }
}

/** Redacts every header value on a line, keeping schemes, quotes, and Set-Cookie attributes. */
function scrubHeaders(line: string): string {
  const lower = line.toLowerCase()
  const headers: HeaderMatch[] = []
  let scan = 0
  for (;;) {
    const header = findHeader(line, lower, scan)
    if (!header) break
    headers.push(header)
    scan = Math.max(header.valueStart, header.start) + 1
  }
  let result = ''
  let cursor = 0
  for (const [index, header] of headers.entries()) {
    const limit = headers[index + 1]?.start ?? line.length
    let { valueEnd, closeEnd } = headerValueEnd(line, header, limit)
    const value = line.slice(header.valueStart, valueEnd)
    let replacement: string
    if (header.name === 'cookie') {
      replacement =
        value.includes('=') || looksLikeCredential(firstWordOf(value)) ? REDACTED : value
    } else if (header.name === 'set-cookie') {
      replacement = redactSetCookieValue(value)
    } else {
      const redacted = redactHeaderValue(header.name, value)
      replacement = redacted.text
      valueEnd = header.valueStart + redacted.consumed
      closeEnd = Math.min(closeEnd, valueEnd)
    }
    result += line.slice(cursor, header.valueStart) + replacement
    cursor = valueEnd
    if (header.quote && closeEnd > valueEnd) {
      result += line.slice(valueEnd, closeEnd)
      cursor = closeEnd
    }
  }
  return result + line.slice(cursor)
}

/** Reads the value after a `key=` or `key:` up to the delimiter around it. */
function readAssignmentValue(line: string, start: number): string {
  if (start >= line.length) return ''
  let cursor = start
  while (line[cursor] === '\\') cursor += 1
  if (/["'`]/.test(line[cursor] ?? '')) {
    const close = closingQuote(line, cursor + 1, line[cursor], cursor - start)
    if (close !== -1) return line.slice(start, close + 1)
  }
  let end = start
  while (end < line.length) {
    const char = line[end]
    if (/[\s,;)}]/.test(char)) break
    if (char === ']' && !line.slice(start, end).endsWith('[redacted')) break
    end += 1
  }
  return line.slice(start, end)
}

const ASSIGNMENT = /(?<![A-Za-z0-9])([A-Za-z0-9_-]{1,48})([ \t]*[=:][ \t]*)/g

/** Redacts a `key=value` or `key: value` assignment whose key names a credential. */
function scrubAssignments(line: string): string {
  let result = ''
  let cursor = 0
  ASSIGNMENT.lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = ASSIGNMENT.exec(line))) {
    const key = match[1]
    if (!isSecretKey(key) || HEADER_NAMES.includes(key.toLowerCase())) continue
    if (key.startsWith('-') || (line[match.index - 1] === '-' && line[match.index - 2] === '-'))
      continue
    const valueStart = match.index + match[0].length
    const value = readAssignmentValue(line, valueStart)
    if (!value) continue
    const inner = unquote(value)
    if (/^(?:null|true|false|undefined|-?\d+(?:\.\d+)?)$/i.test(inner)) continue
    const prose = Object.hasOwn(PROSE_KEYS, key.toLowerCase()) && looksLikeProseWord(inner)
    if (match[2].includes(':') && prose) continue
    const prefix = match[0].replace(/[ \t]+$/, '')
    const pad = prefix.length < match[0].length ? ' ' : ''
    result += line.slice(cursor, match.index) + prefix + pad + REDACTED
    cursor = valueStart + value.length
    ASSIGNMENT.lastIndex = cursor
  }
  return result + line.slice(cursor)
}

/** Redacts an email address, unless it is a source location such as `foo@bar.ts:1:1`. */
function redactEmail(match: string, offset: number, text: string): string {
  return /^:\d+:\d+/.test(text.slice(offset + match.length, offset + match.length + 12))
    ? match
    : REDACTED
}

/** A path segment that reads as a key: long, or long and mixing cases and digits. */
function looksLikeToken(segment: string): boolean {
  if (segment.length >= 40) return true
  return (
    segment.length >= 16 && /\d/.test(segment) && /[a-z]/.test(segment) && /[A-Z]/.test(segment)
  )
}

const CHUNK_NAME = /^[\w.-]+-[\w-]{8}$/
const CODE_EXTENSION = /^\.(?:m?js|css|wasm)\b/
const URL_ENDING = /([a-z][\w+.-]*):\/\/([^\s/'"()?#]+)\/[^\s'"()?#]*$/i

function isAppOrigin(origin: string): boolean {
  if (origin === 'tauri://localhost') return true
  return 'location' in globalThis && origin === globalThis.location.origin
}

/** The run's last segment when it ends this app's own script or stylesheet path. */
function appChunkSegment(run: string, offset: number, text: string): number {
  const end = offset + run.length
  if (!CODE_EXTENSION.test(text.slice(end, end + 8))) return -1
  const url = URL_ENDING.exec(text.slice(Math.max(0, offset - 256), end))
  if (!url) return -1
  return isAppOrigin(`${url[1].toLowerCase()}://${url[2]}`) ? run.split('/').length - 1 : -1
}

/** A long run is a key or encoded content, unless it is a path such as a stack frame's. */
function redactLongRun(run: string, offset: number, text: string): string {
  if (!run.includes('/')) return REDACTED
  const chunk = appChunkSegment(run, offset, text)
  return run
    .split('/')
    .map((segment, index) =>
      looksLikeToken(segment) && !(index === chunk && CHUNK_NAME.test(segment)) ? REDACTED : segment
    )
    .join('/')
}

/** A private key header, and the footer that closes the block it opens. */
const PRIVATE_KEY_BEGIN = /-----BEGIN[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/g
const PRIVATE_KEY_END = /^-----END[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/

/** Redacts private key blocks; a header without a footer redacts the rest of the text. */
function redactPrivateKeys(text: string): string {
  let result = ''
  let cursor = 0
  PRIVATE_KEY_BEGIN.lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = PRIVATE_KEY_BEGIN.exec(text))) {
    const start = match.index
    const lineStart = text.lastIndexOf('\n', start - 1) + 1
    if (/^\s*[{[]/.test(text.slice(lineStart, start))) {
      PRIVATE_KEY_BEGIN.lastIndex = start + match[0].length
      continue
    }
    let search = start + match[0].length
    let end = text.length
    for (;;) {
      const endStart = text.indexOf('-----END', search)
      if (endStart === -1) break
      const footer = PRIVATE_KEY_END.exec(text.slice(endStart, endStart + 160))
      if (footer) {
        end = endStart + footer[0].length
        break
      }
      search = endStart + 5
    }
    result += `${text.slice(cursor, start)}${REDACTED}`
    cursor = end
    PRIVATE_KEY_BEGIN.lastIndex = end
  }
  return result + text.slice(cursor)
}

/** Bearer values outside an Authorization header, including after a comma or newline. */
const BEARER = /(?<![A-Za-z0-9])Bearer[ \t]+[^\s,;]+(?:[ \t]+(?!Bearer\b)[^\s,;]+)*/gi
function redactBearerTokens(text: string): string {
  return text.replace(BEARER, (match: string) => {
    const [word, ...rest] = match.trim().split(/[ \t]+/)
    if (rest.length > 0 && !looksLikeCredential(rest[0])) return match
    return `${word} ${REDACTED}`
  })
}

/**
 * Credentials with a recognizable shape, URLs whose query carries keys, home folders, and
 * email addresses. Lookbehinds keep one token from restarting a scan, and runs are unbounded so
 * a credential is always redacted whole.
 */
const TEXT_RULES: ScrubRule[] = [
  [/(?<![A-Za-z0-9:/_.-])((?:https?|tauri|file):\/\/[^\s?#\\]*)[?#][^\s)\]]*/g, '$1'],
  [/(\/\/)[^/\s:@]{1,256}:[^/\s@]{1,256}@/g, `$1${REDACTED}@`],
  [/(\/(?:Users|home)\/)[^/\\\n"'`,;}[\])]*/g, '$1~'],
  [/([A-Za-z]:[\\/]+Users[\\/]+)[^/\\\n"'`,;}[\])]*/gi, '$1~'],
  [/[\w.+-]{1,64}@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}/g, redactEmail],
  [
    /(?<=^|[\s("'[{])([^\s?#\\=,;{}[\]()'"/.]*[/.][^\s?#\\=,;{}[\]()'"]*)\?[\w.~%-]{1,512}=[^\s)\]]*/g,
    '$1'
  ],
  [/(\/\/)[^/\s:@]{1,256}:[^/\s@]{1,256}@/g, `$1${REDACTED}@`],
  [/\b(?:sk|pk|rk|key|token|secret)[-_][\w-]{8,}/gi, REDACTED],
  [/\beyJ[\w-]{10,}\.eyJ[\w-]{10,}\.[\w-]*/g, REDACTED],
  [/\b(?:A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16}\b/g, REDACTED],
  [/\bAIza[0-9A-Za-z_-]{30,}/g, REDACTED],
  [/[A-Za-z0-9+/_-]{40,}={0,2}/g, redactLongRun],
  [/(\/(?:Users|home)\/)[^/\\\n"'`,;}\])]*/g, '$1~'],
  [/([A-Za-z]:[\\/]+Users[\\/]+)[^/\\\n"'`,;}\])]*/gi, '$1~']
]

function applyRules(text: string): string {
  return TEXT_RULES.reduce((current, [pattern, replacement]) => {
    if (typeof replacement === 'string') return current.replace(pattern, replacement)
    return current.replace(pattern, (match, offset, whole) => replacement(match, offset, whole))
  }, text)
}

/** Scrubs one line: JSON by walking it, anything else headers, text rules, and assignments. */
function scrubLine(line: string): string {
  const json = scrubJSONFragment(line)
  if (json !== null) return json
  if (line.includes('{') && line.includes('"'))
    return scrubJSONPairs(scrubAssignments(applyRules(scrubHeaders(line))))
  return scrubAssignments(applyRules(scrubHeaders(line)))
}

/** Scrubs text line by line, so no rule can cross a line ending. */
function scrubText(text: string): string {
  return text
    .split(/(\r\n|\n|\r)/)
    .map((part, index) => (index % 2 === 1 ? part : scrubLine(part)))
    .join('')
}

/**
 * Removes what could unlock an account or identify a person from an error message or stack
 * before it is stored: URL queries and credentials, keys and tokens, emails, and the user's
 * name in home folder paths.
 */
export function scrubDiagnosticText(text: string): string {
  const whole = scrubJSONFragment(text)
  if (whole !== null) return whole
  return redactBearerTokens(scrubText(redactPrivateKeys(text)))
}
