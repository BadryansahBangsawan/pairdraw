/**
 * Replays the recorded cases of proof crates against the Rust they are built from, on any system: what
 * `rust-anything diff` does. A case that differs is printed; the exit code says whether there was one. The recordings
 * are only read. The clock, the zone and the random numbers are those of the recording, which needs Node: Bun does not
 * hand a changed environment to native code.
 *
 *   node rust/parity/replay/replay.mjs [--all] <crate folder>...
 *
 * `--all` prints every difference, in full.
 */
import { spawnSync } from 'node:child_process'
import { copyFileSync, createReadStream, existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createGunzip } from 'node:zlib'

const RUST = resolve(import.meta.dirname, '../..')
const target = process.env.CARGO_TARGET_DIR ?? join(RUST, 'target')
const [prefix, ending] =
  process.platform === 'win32' ? ['', 'dll'] : ['lib', process.platform === 'darwin' ? 'dylib' : 'so']

function built(crate) {
  const name = JSON.parse(readFileSync(join(crate, 'rust-anything.json'), 'utf8')).crate_name.replaceAll('-', '_')
  const cargo = ['build', '--release', '--locked', '--config', 'profile.release.lto=false']
  if (spawnSync('cargo', cargo, { cwd: crate, stdio: ['ignore', 'ignore', 'inherit'] }).status !== 0)
    throw new Error(`${name} does not build`)
  // The bridge is loaded from a folder of its own, so that nothing is written beside the recordings.
  const folder = mkdtempSync(join(tmpdir(), 'replay-'))
  copyFileSync(join(crate, 'index.cjs'), join(folder, 'index.cjs'))
  copyFileSync(join(target, 'release', `${prefix}${name}.${ending}`), join(folder, `${name}.node`))
  const native = createRequire(import.meta.url)(join(folder, 'index.cjs'))
  process.on('exit', () => rmSync(folder, { recursive: true, force: true }))
  return native
}

/** Split at `\n` only: readline also ends a line at U+2028, which the recorded texts hold. */
async function* lines(crate) {
  const plain = join(crate, 'cases.jsonl')
  const input = existsSync(plain)
    ? createReadStream(plain)
    : createReadStream(`${plain}.gz`).pipe(createGunzip())
  let parts = []
  for await (const chunk of input) {
    let from = 0
    for (let at = chunk.indexOf(10); at !== -1; at = chunk.indexOf(10, from)) {
      parts.push(chunk.subarray(from, at))
      yield Buffer.concat(parts).toString('utf8')
      parts = []
      from = at + 1
    }
    parts.push(chunk.subarray(from))
  }
  yield Buffer.concat(parts).toString('utf8')
}

// Recordings and bridges spell what JSON has no word for as an object with one key, as in each crate's `index.cjs`.
const MARKERS = {
  $undefined: () => undefined,
  $utf16: (units) => units.map((unit) => String.fromCharCode(unit)).join(''),
  $num: Number,
  $bigint: BigInt,
  $date: (text) => new Date(text),
  $bytes: (bytes) => Uint8Array.from(bytes),
  $buffer: (bytes) => Buffer.from(bytes),
  $map: (entries) => new Map(entries.map(([key, value]) => [revive(key), revive(value)])),
  $set: (values) => new Set(values.map(revive)),
  $object: (value) => fields(value, revive)
}

function fields(value, change) {
  return Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, change(inner, key)]))
}

function marker(value) {
  const keys = Object.keys(value)
  return keys.length === 1 && Object.hasOwn(MARKERS, keys[0]) ? keys[0] : undefined
}

function revive(value) {
  if (Array.isArray(value)) return value.map(revive)
  if (value === null || typeof value !== 'object') return value
  const key = marker(value)
  return key ? MARKERS[key](value[key]) : fields(value, revive)
}

function spell(value, key = '', asJson = false) {
  if (value === undefined) return { $undefined: true }
  if (typeof value === 'bigint') return { $bigint: String(value) }
  if (typeof value === 'number') {
    if (Number.isFinite(value) && !Object.is(value, -0)) return value
    return { $num: Object.is(value, -0) ? '-0' : String(value) }
  }
  if (typeof value === 'string' && !value.isWellFormed())
    return { $utf16: Array.from({ length: value.length }, (_, at) => value.charCodeAt(at)) }
  if (value === null || typeof value !== 'object') return value
  if (Array.isArray(value)) return value.map((inner, at) => spell(inner, String(at)))
  if (value instanceof Date)
    return { $date: Number.isNaN(value.getTime()) ? 'Invalid' : value.toISOString() }
  if (Buffer.isBuffer(value)) return { $buffer: [...value] }
  if (value instanceof Uint8Array) return { $bytes: [...value] }
  if (value instanceof Map)
    return { $map: [...value].map(([name, inner]) => [spell(name), spell(inner)]) }
  if (value instanceof Set) return { $set: [...value].map((inner) => spell(inner)) }
  if (!asJson && typeof value.toJSON === 'function') return spell(value.toJSON(key), key, true)
  const plain = fields(value, spell)
  return marker(plain) ? { $object: plain } : plain
}

/** The recorder's clock and seed, and what `rust/HANDOFF.md` names for single crates. */
const PINNED = {
  TZ: 'UTC',
  RUST_ANYTHING_NOW_MS: '1700000000000',
  RUST_ANYTHING_SEED: '1'
}
const OWN = {
  // Its driver sets a clock of its own.
  'app-design-extras-rs': { RUST_ANYTHING_NOW_MS: String(Date.UTC(2026, 0, 1)) },
  // Recorded with no language named, on a clock nine hours ahead that went by 09:22 before time zones.
  'app-browser-rs': { TZ: 'Asia/Jayapura', LANG: '', LC_ALL: '' },
  // Its bridge looks for the fonts beside itself, and it is loaded from another folder here.
  'core-editor-e10-rs': { PAIRDRAW_RUST_FONT_RESPONSES: join(RUST, 'parity/fonts/responses') },
  'sg-comments-rs': { PAIRDRAW_PIN_RANDOM: '1' },
  'design-jsx-overrides-rs': { TZ: 'Asia/Jakarta' },
  'sg-instances-graph-rs': { TZ: 'Asia/Jakarta' }
}

async function replay(crate, all) {
  const native = built(crate)
  // Some cases name files by paths that lead nowhere from the crate's folder, where they were recorded.
  process.chdir(crate)
  // Recorded without `--messages`, an error answers an error: its words are the JavaScript engine's.
  const { messages } = JSON.parse(readFileSync('recorded-from.json', 'utf8')).loosened ?? {}
  let [same, different, unread, at] = [0, 0, 0, 0]
  for await (const line of lines(crate)) {
    if (!line.trim()) continue
    const entry = JSON.parse(line)
    if (!('ok' in entry) && !('error' in entry)) {
      unread++
      continue
    }
    process.env.RUST_ANYTHING_CASE = String(at++)
    const args = revive(entry.args)
    let got
    try {
      got = { ok: spell(await native[entry.fn](...args)) }
    } catch (error) {
      got = { error: error instanceof Error ? error.message : String(error) }
    }
    const recorded = 'ok' in entry ? { ok: entry.ok } : { error: entry.error }
    let equal = JSON.stringify(got) === JSON.stringify(recorded)
    if (!messages && 'error' in got && 'error' in recorded) equal = true
    if (equal && entry.args_after) equal = JSON.stringify(spell(args)) === JSON.stringify(entry.args_after)
    if (equal) {
      same++
      continue
    }
    different++
    const text = (value) => JSON.stringify(value).slice(0, all ? undefined : 400)
    if (all || different <= 3)
      console.log(`  differs: ${entry.fn} ${text(entry.args)}\n    recorded ${text(recorded)}\n    now      ${text(got)}`)
  }
  console.log(`${basename(crate)}: ${same} the same, ${different} differ, ${unread} not read`)
  return different === 0 && unread === 0 && same > 0
}

const names = process.argv.slice(2)
const all = names[0] === '--all'
const crates = names.slice(all ? 1 : 0).map((path) => resolve(path))
if (process.env.REPLAY_ONE) {
  process.exitCode = (await replay(crates[0], all)) ? 0 : 1
} else {
  // A process for each crate: the environment is its own, and one that ends hard does not end the others.
  let failed = false
  for (const crate of crates) {
    const env = { ...process.env, ...PINNED, ...OWN[basename(crate)], REPLAY_ONE: '1' }
    const args = [fileURLToPath(import.meta.url), ...(all ? ['--all'] : []), crate]
    const { status, signal } = spawnSync(process.execPath, args, { env, stdio: 'inherit' })
    if (signal) console.log(`${basename(crate)}: ended by ${signal}`)
    failed ||= status !== 0
  }
  process.exitCode = failed ? 1 : 0
}
