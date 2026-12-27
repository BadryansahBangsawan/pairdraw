/**
 * Replays the recorded cases of proof crates against the Rust they are built from: what `rust-anything diff` does, on
 * any system, for crates whose functions take and give JSON values (the script drivers do). A case that differs is
 * printed; the exit code says whether there was one. The recordings are only read.
 *
 *   bun rust/parity/replay/replay.mjs <crate folder>...
 */
import { spawnSync } from 'node:child_process'
import { copyFileSync, createReadStream, existsSync, mkdtempSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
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
  return createRequire(import.meta.url)(join(folder, 'index.cjs'))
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

let failed = false
for (const crate of process.argv.slice(2).map((path) => resolve(path))) {
  const native = built(crate)
  // Some cases name files by paths that lead nowhere from the crate's folder, where they were recorded.
  process.chdir(crate)
  let [same, different, unread] = [0, 0, 0]
  for await (const line of lines(crate)) {
    if (line === '') continue
    const entry = JSON.parse(line)
    if (!('ok' in entry) && !('err' in entry) && !('error' in entry)) {
      unread++
      continue
    }
    let got
    try {
      got = { ok: await native[entry.fn](...entry.args) }
    } catch (error) {
      got = { err: error instanceof Error ? error.message : String(error) }
    }
    const recorded = 'ok' in entry ? entry.ok : (entry.err ?? entry.error)
    const kind = 'ok' in entry ? 'ok' : 'err'
    if (JSON.stringify(got[kind]) === JSON.stringify(recorded)) same++
    else {
      different++
      if (different <= 3) {
        const short = (value) => JSON.stringify(value)?.slice(0, 400)
        console.log(`  differs: ${short(entry.args)}\n    recorded ${short(recorded)}\n    now      ${short(got)}`)
      }
    }
  }
  if (different > 0 || unread > 0 || same === 0) failed = true
  console.log(`${basename(crate)}: ${same} the same, ${different} differ, ${unread} not read`)
}
process.exit(failed ? 1 : 0)
