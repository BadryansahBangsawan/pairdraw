/** A pattern and what replaces each match, applied with `String.replace`. */
type ScrubRule = readonly [
  pattern: RegExp,
  replacement: string | ((match: string, offset: number, text: string) => string)
]

export const REDACTED = '[redacted]'

/**
 * A whitespace-free run this long is a key or encoded content; no rule needs to look inside it.
 * Redacting it up front bounds every later scan to short tokens, so no rule can backtrack
 * quadratically on a line built from one repeated substring.
 */
const OVERLONG_RUN = /\S{257,}/g

/** A quote at any JSON nesting level, as `"`, `\"`, or `\\\"`. */
const QUOTE = String.raw`\\*["']`
/** A value that ends at the delimiters around it, with backslash pairs kept together. */
const BARE_VALUE = String.raw`(?:[^\s"',;}\]\)\\]|;[^\s"',;}\])]|\\[^\s"',;}\])])+`
/**
 * A quoted value whose content may hold escaped quotes of a deeper JSON level: the closing
 * quote is the last quote before the delimiters around the value.
 */
const QUOTED_VALUE = String.raw`${QUOTE}(?:[^"'\\,;}\])]|\\[\s\S])*${QUOTE}`
const VALUE = `(?:${QUOTED_VALUE}|${BARE_VALUE})`

/** A header or JSON value: the separators around it stay, the value and its quotes go. */
/** A known authorization scheme, or a custom one carrying a digit or underscore (HMAC, AWS4). */
const AUTH_SCHEME = String.raw`(?:basic|bearer|digest|api[_-]?key|negotiate|ntlm|oauth|hawk|mac|aws4-hmac-sha256|(?=[A-Za-z0-9_-]*[\d_])[A-Za-z][A-Za-z0-9_-]{0,31})`
/** One `name=value` parameter of a Digest, OAuth, or AWS signature header. */
const AUTH_PARAM = String.raw`[A-Za-z_][\w-]*\s*=\s*(?:${QUOTED_VALUE}|${BARE_VALUE})`
const AUTH_HEADER = new RegExp(
  String.raw`(\bAuthorization${QUOTE}?\s*[:=]\s*${QUOTE}?\s*)(?:(${AUTH_SCHEME})[ \t]+)?(?:${AUTH_PARAM}(?:\s*[,;]\s*${AUTH_PARAM})*|${BARE_VALUE})`,
  'gi'
)

/**
 * The same header when its value is a JSON string, quoted at some nesting level: the value ends
 * at a quote carrying the same backslashes as the one it opened with.
 */
const AUTH_QUOTED = new RegExp(
  String.raw`(\bAuthorization\\*["']?\s*[:=]\s*)(\\*["'])(?:(${AUTH_SCHEME})[ \t]+)?(?:[^\n\r\\]|\\[\s\S])*\2(?=[\s,;}\])]|$)`,
  'gi'
)

/** The bare word after `Bearer`, wherever a token is sent without the Authorization prefix. */
const BEARER_VALUE = new RegExp(String.raw`(\bBearer[ \t]+)${VALUE}`, 'gi')

/** A cookie pair; its value may be quoted and contain `;`, as a Set-Cookie value can. */
const COOKIE_PAIR = String.raw`[^\s;,=)\]}"'\\]+=\s*(?:\\*["'](?:[^"'\\]|\\[\s\S])*\\*["']|(?:[^\s;,)\]}"'\\]|\\[^\s;,)\]}"'])+)`
const SET_COOKIE = new RegExp(
  String.raw`(\bSet-Cookie${QUOTE}?\s*[:=]\s*${QUOTE}?)(?:${COOKIE_PAIR})`,
  'gi'
)
const COOKIE = new RegExp(
  String.raw`((?<!Set-)\bCookie${QUOTE}?\s*[:=]\s*)(\\*["']?)${COOKIE_PAIR}(?:\s*[,;]\s*${COOKIE_PAIR})*(\\*["']?)`,
  'gi'
)

/**
 * A key that names a credential: `api_key`, `x-api-key`, `accessToken`, `clientSecret`,
 * `secretKey`, `my_secret`, `password`, and the bare `token`/`secret`/`key`.
 */
const SECRET_KEY = String.raw`(?:[A-Za-z0-9]+[_-]){0,2}(?:api[_-]?key|apikey|passw(?:or)?d|(?:access|refresh|id|session|auth)[_-]?token|(?:client|api)[_-]?secret|secret[_-]?key|credential|signature|token|secret|key)`
const ASSIGNMENT = new RegExp(
  String.raw`(?<![A-Za-z0-9])(${QUOTE}?)(${SECRET_KEY})(${QUOTE}?)(\s*[=:]\s*)(?:${QUOTED_VALUE}|${BARE_VALUE})`,
  'gi'
)
const WEAK_KEY = /^(?:key|token|secret)$/i
const JSON_LITERAL = /^(?:null|true|false|undefined|-?\d+(?:\.\d+)?)$/i

/**
 * Queries, fragments, and inline credentials, which carry keys, tokens, and document names.
 * A query carries no backslash, so a closing quote for the caller's JSON survives.
 */
const URL_RULES: ScrubRule[] = [
  [/\b((?:https?|tauri|file):\/\/[^\s?#'")\]]*)[?#][^\s'")\]]*/g, '$1'],
  // A query on a bare path or file name, such as `/Designs/app.fig?token=…`. It needs a
  // `name=` after the `?`, so optional chaining such as `a.b?.c` in a message stays. The path
  // run excludes the boundary characters themselves and the `[/.]` check is a single lookahead
  // character, so a line of one repeated character stays one pass per token.
  [/(^|[\s('"[{,;=])(?=[^\s?'"({[;,=]*[/.])([^\s?'"({[;,=]*)\?[\w.~%-]+=[^\s'")\]\\]*/g, '$1$2'],
  [/(\/\/)[^/\s:@]+:[^/\s@]+@/g, `$1${REDACTED}@`]
]

/** A path segment that reads as a key: very long and mixed, or long with digits and cases. */
function looksLikeToken(segment: string): boolean {
  return (
    segment.length >= 16 && /\d/.test(segment) && /[a-z]/.test(segment) && /[A-Z]/.test(segment)
  )
}

/**
 * A built chunk's name before its extension, as `document-state-D5Yd3Le2` in a stack frame's
 * `/assets/document-state-D5Yd3Le2.js`: the bundler's name and hash, which source maps and
 * error reports find the chunk by.
 */
const CHUNK_NAME = /^[\w.-]+-[\w-]{8}$/
const CODE_EXTENSION = /^\.(?:m?js|css|wasm)\b/
/** The URL whose path, before any query or fragment, ends where the text does: its scheme and host. */
const URL_ENDING = /([a-z][\w+.-]*):\/\/([^\s/'"()?#]+)\/[^\s'"()?#]*$/i

/** Where this app's own chunks load from: the desktop app's scheme, or the page's origin. */
function isAppOrigin(origin: string): boolean {
  if (origin === 'tauri://localhost') return true
  // A worker or test without a page has no origin of its own.
  return 'location' in globalThis && origin === globalThis.location.origin
}

/**
 * The run's last segment, when the run ends the path of this app's own script or stylesheet:
 * the URL it ends is on an app origin and an extension follows it. The run may start inside
 * the host, since a dot ends a run, as `dev/assets/x` in `https://app.pairdraw.dev/assets/x`.
 * A chunk-shaped name on any other host may be a key and stays redacted.
 */
function appChunkSegment(run: string, offset: number, text: string): number {
  const end = offset + run.length
  if (!CODE_EXTENSION.test(text.slice(end))) return -1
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

/** A value with its quotes removed, to judge whether it could be a secret. */
function unquoted(value: string): string {
  return value.replace(/^\\*["']|\\*["']$/g, '')
}

/**
 * Whether a value after a header scheme or key could be a credential rather than prose:
 * a digit or separator, a long mixed-case token, or something long enough to be a key.
 * With `requireDigit`, plain words such as `user-not-found` stay, since prose has no digits.
 */
function looksLikeCredential(value: string, requireDigit = false): boolean {
  const inner = unquoted(value)
  if (!inner || JSON_LITERAL.test(inner)) return false
  const digit = /\d/.test(inner)
  if (requireDigit) return digit && (inner.length >= 8 || /[^A-Za-z0-9]/.test(inner))
  if (digit) return true
  if (inner.length >= 20) return true
  if (/[._~+/=@-]/.test(inner)) return true
  return inner.length >= 10 && /[A-Z]/.test(inner) && /[a-z]/.test(inner)
}

/** Redacts the value of an `Authorization` header, keeping the scheme and the prose around it. */
function redactAuthorization(text: string): string {
  const quoted = text.replace(
    AUTH_QUOTED,
    (_match, head: string, quote: string, scheme: string) => {
      return `${head}${quote}${scheme ? `${scheme} ` : ''}${REDACTED}${quote}`
    }
  )
  return quoted.replace(AUTH_HEADER, (match, head: string, scheme: string) => {
    const prefix = scheme ? `${head}${scheme} ` : head
    const value = match.slice(prefix.length)
    if (!value) return match
    if (!value.includes('=') && !looksLikeCredential(value, !scheme)) return match
    return `${prefix}${REDACTED}`
  })
}

/** Redacts a token sent after `Bearer` where no Authorization key precedes it. */
function redactBearerTokens(text: string): string {
  return text.replace(BEARER_VALUE, (match, head: string) =>
    looksLikeCredential(match.slice(head.length)) ? `${head}${REDACTED}` : match
  )
}

/** Redacts the first pair of a `Set-Cookie` header, keeping its attributes. */
function redactSetCookies(text: string): string {
  return text.replace(SET_COOKIE, (_match, head: string) => `${head}${REDACTED}`)
}

/** Redacts every pair of a `Cookie` header, including a serialized or escaped one. */
function redactCookies(text: string): string {
  // A quote that carries backslashes belongs to the caller's escaped JSON string and stays.
  const keep = (quote: string | undefined) => (quote?.startsWith('\\') ? quote : '')
  return text.replace(COOKIE, (_match, head: string, open: string, close: string) => {
    return `${head}${keep(open)}${REDACTED}${keep(close)}`
  })
}

/** Redacts a credential assignment or JSON key, leaving prose and JSON nulls alone. */
function redactAssignments(text: string): string {
  return text.replace(
    ASSIGNMENT,
    (match, open: string, key: string, close: string, separator: string) => {
      const prefix = `${open}${key}${close}${separator}`
      const value = match.slice(prefix.length)
      if (JSON_LITERAL.test(unquoted(value))) return match
      if (separator.includes(':')) {
        if (WEAK_KEY.test(key) && !looksLikeCredential(value)) return match
        return `${prefix}${REDACTED}`
      }
      if (/\s/.test(separator) && !looksLikeCredential(value)) return match
      return `${prefix}${REDACTED}`
    }
  )
}

/** Redacts a private key block, and stops at once when no end marker follows the header. */
const PRIVATE_KEY_BEGIN = /-----BEGIN[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/g
const PRIVATE_KEY_END = /^-----END[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/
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

/**
 * Credentials the shape rules miss, after gitleaks (MIT, https://github.com/gitleaks/gitleaks):
 * AWS access key IDs are too short for the long-run rule, and a JWT's dots split it into runs
 * while its payload can name the user.
 */
const CREDENTIAL_RULES: ScrubRule[] = [
  [/\beyJ[\w-]{10,}\.eyJ[\w-]{10,}\.[\w-]{10,}/g, REDACTED],
  [/\b(?:A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16}\b/g, REDACTED],
  [/\bAIza[0-9A-Za-z_-]{30,}/g, REDACTED],
  // Assignments such as `api_key=…` (see `redactAssignments`), plus prefixed keys such as
  // `sk-ant-…`, `sk-proj-…`, `sk_live_…`, and `rk_live_…`, and any other long run.
  [/\b(?:sk|pk|rk|key|token|secret)[-_][\w-]{8,}/gi, REDACTED],
  [/[A-Za-z0-9+/_-]{40,}={0,2}/g, redactLongRun]
]

/**
 * Details that identify a person. A domain needs a letter TLD, so `vue@3.5.41` stays, and a
 * file location such as `foo@bar.ts:1:1` is not an address. A home folder name ends at the
 * delimiters around it, so a serialized path keeps its quotes.
 */
const PERSONAL_RULES: ScrubRule[] = [
  // The local part is bounded (RFC 5321 caps it at 64), so a long word without `@` cannot make
  // the scan quadratic.
  [/[\w.+-]{1,64}@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}\b(?!:\d)/g, REDACTED],
  [/(\/(?:Users|home)\/)[\w .-]{1,64}?(?=[\\/])/g, '$1~'],
  [/(\/(?:Users|home)\/)[^/\\\s"'`,;}\])]+/g, '$1~'],
  [/([A-Za-z]:[\\/]+Users[\\/]+)[\w .-]{1,64}?(?=[\\/])/gi, '$1~'],
  [/([A-Za-z]:[\\/]+Users[\\/]+)[^/\\\s"'`,;}\])]+/gi, '$1~']
]

function applyRules(text: string, rules: readonly ScrubRule[]): string {
  return rules.reduce((current, [pattern, replacement]) => {
    if (typeof replacement === 'string') return current.replace(pattern, replacement)
    return current.replace(pattern, (match, offset, whole) => replacement(match, offset, whole))
  }, text)
}

/**
 * Removes what could unlock an account or identify a person from an error message or stack.
 * Header and key rules run before the generic shape rules, so a value is matched whole rather
 * than against a placeholder an earlier rule wrote.
 */
export function scrubDiagnosticText(text: string): string {
  const bounded = text.replace(OVERLONG_RUN, REDACTED)
  const withKeys = redactPrivateKeys(bounded)
  const withUrls = applyRules(withKeys, URL_RULES)
  const withAuthorization = redactAuthorization(withUrls)
  const withBearer = redactBearerTokens(withAuthorization)
  const withSetCookies = redactSetCookies(withBearer)
  const withCookies = redactCookies(withSetCookies)
  const withAssignments = redactAssignments(withCookies)
  const withCredentials = applyRules(withAssignments, CREDENTIAL_RULES)
  return applyRules(withCredentials, PERSONAL_RULES)
}
