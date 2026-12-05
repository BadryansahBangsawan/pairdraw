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

/** Queries, fragments, and inline credentials, which carry keys, tokens, and document names. */
const URL_RULES: ScrubRule[] = [
  [/\b((?:https?|tauri|file):\/\/[^\s?#'")]*)[?#][^\s'")]*/g, '$1'],
  // A query on a bare path or file name, such as `/Designs/app.fig?token=…`. It needs a
  // `name=` after the `?`, so optional chaining such as `a.b?.c` in a message stays. The path
  // run excludes the boundary characters themselves and the `[/.]` check is a single lookahead
  // character, so a line of one repeated character stays one pass per token.
  [/(^|[\s('"[{,;=])(?=[^\s?'"({[;,=]*[/.])([^\s?'"({[;,=]*)\?[\w.~%-]+=[^\s'")]*/g, '$1$2'],
  [/(\/\/)[^/\s:@]+:[^/\s@]+@/g, `$1${REDACTED}@`]
]

/** A path segment that reads as a key: very long, or long and mixing cases and digits. */
function looksLikeToken(segment: string): boolean {
  if (segment.length >= 40) return true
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

/**
 * Credentials the shape rules below miss, after gitleaks (MIT, https://github.com/gitleaks/gitleaks):
 * AWS access key IDs are too short for the long-run rule, and a JWT's dots split it into runs
 * while its payload can name the user.
 */
const CREDENTIAL_RULES: ScrubRule[] = [
  [/\beyJ[\w-]{10,}\.eyJ[\w-]{10,}\.[\w-]{10,}/g, REDACTED],
  [/\b(?:A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16}\b/g, REDACTED],
  [/\bAIza[0-9A-Za-z_-]{30,}/g, REDACTED],
  // An `Authorization` header value: a known scheme, or one with a digit (HMAC, AWS4), followed
  // by its credential. Without a scheme, only a credential-shaped first word is redacted, so
  // prose such as `Authorization: failed to authenticate` stays.
  [
    /(\bAuthorization["']?\s*[:=]\s*["']?(?:(?:basic|bearer|digest|api[_-]?key|token|negotiate|ntlm|oauth|hawk|mac|aws4-hmac-sha256)|(?=[A-Za-z0-9-]*\d)[A-Za-z][A-Za-z0-9-]{0,31})[ \t]+)(?:(?:[A-Za-z][\w-]*=(?:"[^"\r\n]*"|'[^'\r\n]*'|[^\s"',}]+)(?:[,;][ \t]*)?)+|[^\s"',}]+)/gi,
    `$1${REDACTED}`
  ],
  [
    /(\bAuthorization["']?\s*[:=]\s*["']?)(?!\[redacted\])(?![A-Za-z][A-Za-z0-9-]*[ \t])(?=[^\s"',}\]]*[\d._~+/@=-])[^\s"',}\]]+/gi,
    `$1${REDACTED}`
  ],
  [/\bBearer\s+(?!\[redacted\])\S+/gi, `Bearer ${REDACTED}`],
  // `Cookie` and `Set-Cookie` headers carry session identifiers and tokens. An unquoted value
  // ends at the delimiters around it, so redacting it keeps a message's surrounding text.
  [
    /\b((?:Set-)?Cookie["']?\s*[:=]\s*)(?:"[^"\r\n]*"|'[^'\r\n]*'|\[redacted\]|[^\s),;\]}]+)/gi,
    `$1${REDACTED}`
  ],
  // Assignments such as `api_key=…`, `auth_token=…`, `x-auth-token: …`, or JSON keys. A bare
  // `key` counts only with `=` or when quoted as an object key, since prose such as
  // `Missing key: fills` names code, not secrets. Escaped JSON (`\"api_key\":\"…\"`) matches too.
  [
    /\b((?:api[_-]?key|apikey|passw(?:or)?d|[\w-]{0,32}[_-](?:token|secret)|token|secret)(?:\\?["'])?\s*[=:]\s*)(?:\\?"[^"\r\n]*\\?"|'[^'\r\n]*'|\[redacted\]|[^\s&,"'}\]]+)/gi,
    `$1${REDACTED}`
  ],
  [
    /\b((?:key|token)(?:\\?["'])?\s*=\s*)(?:\\?"[^"\r\n]*\\?"|'[^'\r\n]*'|\[redacted\]|[^\s&,"'}\]]+)/gi,
    `$1${REDACTED}`
  ],
  [
    /((?:\\?["'])(?:key|token)(?:\\?["'])\s*:\s*)(?:\\?"[^"\r\n]*\\?"|'[^'\r\n]*'|\[redacted\]|[^\s&,"'}\]]+)/gi,
    `$1${REDACTED}`
  ],
  // Prefixed keys such as `sk-ant-…`, `sk-proj-…`, `sk_live_…`, and `rk_live_…`.
  [/\b(?:sk|pk|rk|key|token|secret)[-_][\w-]{8,}/gi, REDACTED],
  [/[A-Za-z0-9+/_-]{40,}={0,2}/g, redactLongRun]
]

/**
 * Details that identify a person. A domain needs a letter TLD, so `vue@3.5.41` stays. A home
 * folder name may contain spaces when a path continues after it, as in `/Users/Jane Doe/app`.
 */
const PERSONAL_RULES: ScrubRule[] = [
  // The local part is bounded (RFC 5321 caps it at 64), so a long word without `@` cannot make
  // the scan quadratic.
  [/[\w.+-]{1,64}@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}\b/g, REDACTED],
  [/(\/(?:Users|home)\/)[\w .-]{1,64}?(?=\/)/g, '$1~'],
  [/(\/(?:Users|home)\/)[^/\s]+/g, '$1~'],
  [/([A-Za-z]:\\Users\\)[\w .-]{1,64}?(?=\\)/gi, '$1~'],
  [/([A-Za-z]:\\Users\\)[^\\\s]+/gi, '$1~'],
  [/([A-Za-z]:\/Users\/)[\w .-]{1,64}?(?=\/)/gi, '$1~'],
  [/([A-Za-z]:\/Users\/)[^/\s]+/gi, '$1~']
]

// URL rules run first, so that `user:pass@host` is not left half-redacted as an email.
const RULES: readonly ScrubRule[] = [...URL_RULES, ...CREDENTIAL_RULES, ...PERSONAL_RULES]

function applyRule(text: string, [pattern, replacement]: ScrubRule): string {
  return typeof replacement === 'string'
    ? text.replace(pattern, replacement)
    : text.replace(pattern, replacement)
}

/** A private key header, and the footer that closes the block it opens. */
const PRIVATE_KEY_BEGIN = /-----BEGIN[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/g
const PRIVATE_KEY_END = /^-----END[ A-Z0-9_-]{0,100}PRIVATE KEY(?: BLOCK)?-----/

/** Redacts a private key block, and stops at once when no end marker follows the header. */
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
 * Remove what could unlock an account or identify a person from an error message or stack
 * before it is stored: URL queries and credentials, keys and tokens, emails, and the user's
 * name in home folder paths.
 */
export function scrubDiagnosticText(text: string): string {
  const bounded = text.replace(OVERLONG_RUN, REDACTED)
  return RULES.reduce(applyRule, redactPrivateKeys(bounded))
}
