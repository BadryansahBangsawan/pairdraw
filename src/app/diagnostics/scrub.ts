import { compact } from 'es-toolkit'

export const REDACTED = '[redacted]'

/** A pattern and what replaces each match, applied with `String.replace`. */
type ScrubRule = readonly [
  pattern: RegExp,
  replacement: string | ((match: string, offset: number, text: string) => string)
]

const WORD = /[A-Za-z0-9_]/

/** A key that names a credential, in snake_case, kebab-case, or camelCase. */
const SECRET_WORDS: Record<string, true> = {
  token: true,
  secret: true,
  password: true,
  passwd: true,
  credential: true,
  signature: true,
  apikey: true,
  cookie: true,
  authorization: true
}
/** A prefix that turns a key into a flag about one, as `hasToken` or `isSecret`. */
const NON_SECRET_PREFIXES: Record<string, true> = {
  has: true,
  is: true,
  use: true,
  show: true,
  with: true,
  allow: true,
  enable: true,
  disable: true,
  count: true,
  num: true,
  max: true,
  min: true
}
/** Keys whose colon is prose until the value proves itself a credential. */
const PROSE_KEYS: Record<string, true> = { key: true, token: true, secret: true }

function splitKeyParts(key: string): string[] {
  return compact(
    key
      .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
      .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
      .split(/[^A-Za-z0-9]+/)
  ).map((part) => part.toLowerCase() || part)
}

function isSecretKey(key: string): boolean {
  const parts = splitKeyParts(key)
  if (parts.length === 0) return false
  if (parts.length > 1 && Object.hasOwn(NON_SECRET_PREFIXES, parts[0])) return false
  return (
    parts.some((part) => Object.hasOwn(SECRET_WORDS, part)) || parts[parts.length - 1] === 'key'
  )
}

/** A value that reads as a key in prose: long, or carrying a digit. */
function looksLikeTextCredential(value: string): boolean {
  const inner = value.replace(/^\\*["']|\\*["']$/g, '')
  return inner.length >= 16 || /\d/.test(inner)
}

/** A value that is a single credential word or long enough to be a key, not prose. */
function looksLikeCredential(value: string, punctuated = false): boolean {
  const inner = value.replace(/^\\*["']|\\*["']$/g, '')
  return (
    inner.length >= 16 ||
    /\d/.test(inner) ||
    (inner.length >= 8 && /[A-Z]/.test(inner) && /[a-z]/.test(inner)) ||
    (punctuated && inner.length >= 6 && /[._~+/=@-]/.test(inner))
  )
}

/** Parses JSON, or returns null for text that only starts like it. */
function parseJSON(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return null
  }
}

/** The first word of a header value, without its quotes. */
function firstWord(value: string): string {
  return (
    value
      .trim()
      .split(/[ \t]/, 1)[0]
      ?.replace(/^\\*["']/, '') ?? ''
  )
}

function countBackslashes(text: string, quoteIndex: number): number {
  let count = 0
  for (let index = quoteIndex - 1; index >= 0 && text[index] === '\\'; index -= 1) count += 1
  return count
}

/** The index of the quote that closes the value opened at `level`, or -1. */
function closingQuote(text: string, from: number, quote: string, level: number): number {
  for (let index = from; index < text.length; index += 1) {
    if (text[index] !== quote) continue
    if (countBackslashes(text, index) === level) return index
  }
  return -1
}

/**
 * A string value in a parsed JSON document: a string that is itself JSON is scrubbed and
 * re-serialized, anything else is scrubbed as a line of text.
 */
function scrubJSONString(value: string, depth: number): string {
  if (depth > 8 || value.includes('PRIVATE KEY-----')) return REDACTED
  const trimmed = value.trim()
  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    const parsed = parseJSON(trimmed)
    if (parsed && typeof parsed === 'object')
      return JSON.stringify(scrubJSONValue(parsed, depth + 1))
  }
  return scrubText(value)
}

function scrubJSONValue(value: unknown, depth: number): unknown {
  if (Array.isArray(value)) return value.map((entry) => scrubJSONValue(entry, depth + 1))
  if (typeof value === 'string') return scrubJSONString(value, depth)
  if (!value || typeof value !== 'object') return value
  const result: Record<string, unknown> = {}
  for (const [key, entry] of Object.entries(value)) {
    if (isSecretKey(key) && typeof entry !== 'boolean' && entry !== null) {
      result[key] = REDACTED
    } else {
      result[key] = scrubJSONValue(entry, depth + 1)
    }
  }
  return result
}

/** A line that is JSON is redacted by walking it, so the result always parses. */
function scrubJSONLine(line: string): string | null {
  const trimmed = line.trim()
  if (!trimmed.startsWith('{') && !trimmed.startsWith('[')) return null
  try {
    const parsed: unknown = JSON.parse(trimmed)
    if (!parsed || typeof parsed !== 'object') return null
    return JSON.stringify(scrubJSONValue(parsed, 0))
  } catch {
    return null
  }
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
  /** Index of the first character of the value, after any opening quote. */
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
  if (line[cursor] === '"' || line[cursor] === "'") cursor += 1
  while (line[cursor] === ' ' || line[cursor] === '\t') cursor += 1
  if (line[cursor] !== ':' && line[cursor] !== '=') return null
  cursor += 1
  while (line[cursor] === ' ' || line[cursor] === '\t') cursor += 1
  const quoteStart = cursor
  while (line[cursor] === '\\') cursor += 1
  const quote = line[cursor] === '"' || line[cursor] === "'" ? line[cursor] : ''
  if (quote) cursor += 1
  return { valueStart: cursor, quote, level: quote ? cursor - 1 - quoteStart : 0 }
}

/** Finds the next header at or after `from`, with no word character just before it. */
function findHeader(line: string, lower: string, from: number): HeaderMatch | null {
  for (let index = from; index < lower.length; index += 1) {
    if (index > 0 && WORD.test(lower[index - 1])) continue
    const name = HEADER_NAMES.find((candidate) => lower.startsWith(candidate, index))
    if (!name || WORD.test(lower[index + name.length] ?? '')) continue
    const value = readHeaderValueStart(line, index + name.length)
    if (value) return { start: index, name, ...value }
  }
  return null
}

/** The scheme word at the start of an authorization value, when it is one. */
function authSchemePrefix(value: string): string {
  const match = /^([A-Za-z][A-Za-z0-9_-]{0,31})([ \t]+|$)/.exec(value)
  if (!match) return ''
  const lower = match[1].toLowerCase()
  const known = Object.hasOwn(AUTH_SCHEMES, lower)
  if (match[2] === '' ? known : known || /\d|_/.test(match[1])) return match[0]
  return ''
}

/**
 * How much of an authorization value to redact: its scheme and every following word that
 * is shaped like a credential, so prose after the credential stays.
 */
function authorizationWordsLength(scheme: string, rest: string): number {
  if (!scheme && !looksLikeCredential(firstWord(rest))) return 0
  let consumed = scheme.length
  let credentials = 0
  for (const word of rest.match(/[ \t]*\S+/g) ?? []) {
    if (!looksLikeCredential(word, Boolean(scheme))) break
    consumed += word.length
    credentials += 1
  }
  return credentials === 0 && rest.trim() ? 0 : consumed
}

/** How much of a Digest, OAuth, or AWS value its `name=value` parameter list spans. */
function authParamsLength(rest: string): number {
  let index = 0
  let end = 0
  while (index < rest.length) {
    while (rest[index] === ' ' || rest[index] === '\t') index += 1
    const segmentStart = index
    let quote = ''
    let level = 0
    while (index < rest.length) {
      const char = rest[index]
      if (quote) {
        if (char === quote && countBackslashes(rest, index) === level) quote = ''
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
    if (!rest.slice(segmentStart, index).includes('=')) break
    end = index
    const separator = rest[index] === ';' && /[ \t]/.test(rest[index + 1] ?? ' ')
    if (rest[index] !== ',' && !separator) break
    index += 1
  }
  return end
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
  let result = ''
  let segmentStart = 0
  let quote = ''
  let level = 0
  const flush = (end: number) => {
    const segment = value.slice(segmentStart, end)
    result += isCookieAttribute(segment)
      ? segment
      : segment.replace(segment.trim(), segment.trim() ? REDACTED : '')
    segmentStart = end
  }
  for (let index = 0; index < value.length; index += 1) {
    const char = value[index]
    if (quote) {
      if (char === quote && countBackslashes(value, index) === level) quote = ''
      continue
    }
    if (char === '"' || char === "'") {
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

/** Redacts every header value on a line, keeping schemes, quotes, and Set-Cookie attributes. */
function scrubHeaders(line: string): string {
  const lower = line.toLowerCase()
  let result = ''
  let cursor = 0
  let from = 0
  for (;;) {
    const header = findHeader(line, lower, from)
    if (!header) break
    const next = findHeader(line, lower, header.valueStart + 1)
    const limit = next ? next.start : line.length
    let valueEnd = limit
    let closeEnd = limit
    if (header.quote) {
      const close = closingQuote(
        line.slice(0, limit),
        header.valueStart,
        header.quote,
        header.level
      )
      if (close !== -1) {
        valueEnd = close - header.level
        closeEnd = close + 1
      }
    }
    if (!header.quote) {
      const stop = line.slice(header.valueStart, valueEnd).search(/[)\]]/)
      if (stop !== -1) {
        valueEnd = header.valueStart + stop
        closeEnd = valueEnd
      }
    }
    const value = line.slice(header.valueStart, valueEnd)
    let replacement: string
    if (header.name === 'cookie') {
      replacement = value.includes('=') ? REDACTED : value
    } else if (header.name === 'set-cookie') {
      replacement = redactSetCookieValue(value)
    } else {
      const scheme = authSchemePrefix(value)
      const rest = value.slice(scheme.length)
      const params = authParamsLength(rest)
      const consumed = params > 0 ? scheme.length + params : authorizationWordsLength(scheme, rest)
      if (consumed === 0) {
        replacement = value
      } else {
        valueEnd = header.valueStart + consumed
        replacement = `${scheme}${REDACTED}`
      }
    }
    result += line.slice(cursor, header.valueStart) + replacement
    cursor = valueEnd
    from = Math.max(valueEnd > header.valueStart ? valueEnd : header.valueStart + 1, closeEnd)
    if (header.quote) {
      result += line.slice(valueEnd, closeEnd)
      cursor = closeEnd
    }
  }
  return result + line.slice(cursor)
}

/** Reads the value after a `key=` or `key:` up to the delimiter around it. */
function readAssignmentValue(line: string, start: number): string {
  if (start >= line.length) return ''
  const quoteStart = start
  let cursor = start
  while (line[cursor] === '\\') cursor += 1
  if (line[cursor] === '"' || line[cursor] === "'") {
    const level = cursor - quoteStart
    const close = closingQuote(line.slice(0, start + 512), cursor + 1, line[cursor], level)
    if (close !== -1) return line.slice(start, close + 1)
  }
  let end = start
  while (end < line.length && end - start < 512 && !/[\s,;)\]}]/.test(line[end])) end += 1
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
    const valueStart = match.index + match[0].length
    const value = readAssignmentValue(line, valueStart)
    if (!value) continue
    const prose = Object.hasOwn(PROSE_KEYS, key.toLowerCase())
    const spaced = /\s/.test(match[2])
    const redact = match[2].includes(':')
      ? looksLikeTextCredential(value)
      : !(prose && spaced && !looksLikeCredential(value))
    if (!redact) continue
    const prefix = match[0].replace(/[ \t]+$/, '')
    const pad = prefix.length < match[0].length ? ' ' : ''
    result += line.slice(cursor, match.index) + prefix + pad + REDACTED
    cursor = valueStart + value.length
    ASSIGNMENT.lastIndex = cursor
  }
  return result + line.slice(cursor)
}

/** A path segment that reads as a key: long, mixing cases and digits. */
function looksLikeToken(segment: string): boolean {
  return (
    segment.length >= 20 && /\d/.test(segment) && /[a-z]/.test(segment) && /[A-Z]/.test(segment)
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

/**
 * Credentials with a recognizable shape, URLs whose query carries keys, home folders, and
 * email addresses. Every quantifier is bounded, so a long line costs one pass.
 */
const TEXT_RULES: ScrubRule[] = [
  [/\b((?:https?|tauri|file):\/\/[^\s?#'")\]]{0,2048})[?#][^\s'")\]\\]{0,2048}/g, '$1'],
  [
    /(^|[\s('"[{,;=])(?=[^\s?'"({[;,=]{0,2048}[/.])([^\s?'"({[;,=]{0,2048})\?[\w.~%-]{1,512}=[^\s'")\]\\]{0,2048}/g,
    '$1$2'
  ],
  [/(\/\/)[^/\s:@]{1,256}:[^/\s@]{1,256}@/g, `$1${REDACTED}@`],
  [/\b(?:sk|pk|rk|key|token|secret)[-_][\w-]{8,512}/gi, REDACTED],
  [/\beyJ[\w-]{10,4096}\.eyJ[\w-]{10,4096}\.[\w-]{10,4096}/g, REDACTED],
  [/\b(?:A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16}\b/g, REDACTED],
  [/\bAIza[0-9A-Za-z_-]{30,512}/g, REDACTED],
  [/[A-Za-z0-9+/_-]{40,512}={0,2}/g, redactLongRun],
  [/[\w.+-]{1,64}@[\w-]+(?:\.[\w-]+){0,8}\.[A-Za-z]{2,}\b(?!:\d)/g, REDACTED],
  [/(\/(?:Users|home)\/)[^/\\\n"'`,;}\])]{1,64}/g, '$1~'],
  [/([A-Za-z]:[\\/]+Users[\\/]+)[^/\\\n"'`,;}\])]{1,64}/gi, '$1~']
]

/** A private key header, and the footer that closes the block it opens. */
const PRIVATE_KEY_BEGIN = /-----BEGIN[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/g
const PRIVATE_KEY_END = /^-----END[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/

/** Redacts private key blocks; stops at once when no footer follows a header. */
function redactPrivateKeys(text: string): string {
  let result = ''
  let cursor = 0
  PRIVATE_KEY_BEGIN.lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = PRIVATE_KEY_BEGIN.exec(text))) {
    const start = match.index
    const endStart = text.indexOf('-----END', start + match[0].length)
    if (endStart === -1) break
    const end = PRIVATE_KEY_END.exec(text.slice(endStart, endStart + 160))
    if (!end) {
      PRIVATE_KEY_BEGIN.lastIndex = endStart + 5
      continue
    }
    result += `${text.slice(cursor, start)}${REDACTED}`
    cursor = endStart + end[0].length
    PRIVATE_KEY_BEGIN.lastIndex = cursor
  }
  return result + text.slice(cursor)
}

function applyRules(text: string): string {
  return TEXT_RULES.reduce((current, [pattern, replacement]) => {
    if (typeof replacement === 'string') return current.replace(pattern, replacement)
    return current.replace(pattern, (match, offset, whole) => replacement(match, offset, whole))
  }, text)
}

/** Scrubs one line: JSON by walking it, anything else headers, assignments, then text rules. */
function scrubLine(line: string): string {
  const json = scrubJSONLine(line)
  if (json !== null) return json
  return scrubAssignments(applyRules(scrubHeaders(line)))
}

/** Scrubs text line by line, so no rule can cross a line ending or eat a delimiter. */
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
  return scrubText(redactPrivateKeys(text))
}
