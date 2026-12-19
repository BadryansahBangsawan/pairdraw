/**
 * Checks that the TS CLI (003ed1ce49) and the Rust CLI (`rust/app`) give the same canonical
 * document dump (`tree --json` + `node --json` normalised by `canonicalDump`) on fixtures.
 *
 * Usage: bun rust/parity/flows/ts/check-dump.ts [fixture ...]
 * Env: PAIRDRAW_TS_CLI (default "sh rust/parity/ts-cli.sh"), PAIRDRAW_RUST_BIN
 * (default rust/target/ra/release/pairdraw, else rust/target/cli/release/pairdraw).
 */
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { canonicalDump, treeIds, type NodeDetail, type RawDocument, type TreeEntry } from './dump'

const root = resolve(import.meta.dirname, '../../../..')

const DEFAULT_FIXTURES = [
  'slots.fig',
  'design-system.fig',
  'circle-text.fig',
  'figp2-decoration.pen',
  'pen-imports.pen'
]

function defaultRustCli(): string {
  const ra = resolve(root, 'rust/target/ra/release/pairdraw')
  if (existsSync(ra)) return ra
  return resolve(root, 'rust/target/cli/release/pairdraw')
}

function runJson(cli: string[], args: string[]): unknown {
  const [program, ...prefix] = cli
  const result = spawnSync(program, [...prefix, ...args], {
    cwd: root,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
    maxBuffer: 64 * 1024 * 1024
  })
  if (result.error) throw result.error
  if (result.status !== 0) {
    throw new Error(`${cli.join(' ')} ${args.join(' ')} exited ${result.status}:\n${result.stderr}`)
  }
  return JSON.parse(result.stdout)
}

function rawFromCli(cli: string[], file: string): RawDocument {
  const pages = runJson(cli, ['pages', file, '--json']) as Array<{ id: string; name: string }>
  const page = pages[0]
  if (!page) throw new Error(`${file}: no pages`)
  const tree = runJson(cli, ['tree', file, '--json']) as TreeEntry[]
  const nodes: NodeDetail[] = []
  for (const id of treeIds(tree)) {
    nodes.push(runJson(cli, ['node', file, '--id', id, '--json']) as NodeDetail)
  }
  return { page, tree, nodes }
}

const tsCli = (process.env.PAIRDRAW_TS_CLI ?? 'sh rust/parity/ts-cli.sh').split(' ')
const rustCli = [process.env.PAIRDRAW_RUST_BIN ?? defaultRustCli()]
const fixtures = process.argv.slice(2).length > 0 ? process.argv.slice(2) : DEFAULT_FIXTURES

let failed = 0
for (const fixture of fixtures) {
  const file = resolve(root, 'rust/parity/fixtures', fixture)
  try {
    const tsDump = canonicalDump(rawFromCli(tsCli, file))
    const rustDump = canonicalDump(rawFromCli(rustCli, file))
    if (tsDump === rustDump) {
      const nodes = treeIds(JSON.parse(tsDump).tree as TreeEntry[]).length
      console.log(`same  ${fixture}  (${nodes} nodes, ${tsDump.length} bytes)`)
    } else {
      failed++
      console.log(`DIFF  ${fixture}`)
      const tsLines = tsDump.split('\n')
      const rustLines = rustDump.split('\n')
      for (let i = 0; i < Math.max(tsLines.length, rustLines.length); i++) {
        if (tsLines[i] !== rustLines[i]) {
          console.log(`  line ${i + 1}:`)
          console.log(`    ts:   ${tsLines[i] ?? '<none>'}`)
          console.log(`    rust: ${rustLines[i] ?? '<none>'}`)
          break
        }
      }
    }
  } catch (error) {
    failed++
    console.log(`ERROR ${fixture}: ${error instanceof Error ? error.message : String(error)}`)
  }
}

if (failed > 0) {
  console.log(`FAILED ${failed}/${fixtures.length}`)
  process.exit(1)
}
console.log(`OK ${fixtures.length}/${fixtures.length}`)
