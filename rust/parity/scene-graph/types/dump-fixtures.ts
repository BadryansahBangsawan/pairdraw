/**
 * Writes `fixtures/<fixture>.json`: every node of each `.fig` and `.pen` file in
 * `rust/parity/fixtures/`, loaded with the CLI's `loadDocument` (the pages it loads up front), as
 * a JSON array of `canonicalNode` texts in graph order. Fails on a node the checker rejects.
 * Each fixture keeps its nodes in graph order up to `FIXTURE_BUDGET` bytes of text and skips the
 * rest (deterministic; only `gold-preview.fig` reaches it), so the dumps stay under 25 MB.
 *
 * `.pen` readers mint layer ids with `generateId`, so the fixtures load under a fixed id session
 * (as `core/build-inputs.ts` does) and a rerun rewrites no byte. Run it under Node (Bun's floats
 * differ in last digits, and the Rust tests take Node's values), from the worktree root:
 *   node --import="$(sh rust/parity/node-tools.sh)" --import="$PWD/rust/parity/raw/load.mjs" \
 *     rust/parity/scene-graph/types/dump-fixtures.ts
 */
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'

import { canonicalNode, checkNode } from './check.ts'
import { byUnits, TYPES_DIR } from './table.ts'

const FIXTURES = join(TYPES_DIR, '../../fixtures')
const OUT = join(TYPES_DIR, 'fixtures')
const FIXTURE_BUDGET = 20_000_000
mkdirSync(OUT, { recursive: true })

const files = readdirSync(FIXTURES)
  .filter((name) => name.endsWith('.fig') || name.endsWith('.pen'))
  .sort(byUnits)

let total = 0
let failed = false
setIdSession(1)
for (const file of files) {
  const graph = await loadDocument(join(FIXTURES, file))
  const texts: string[] = []
  let size = 0
  let skipped = 0
  for (const node of graph.nodes.values()) {
    const error = checkNode(node)
    if (error) {
      console.error(`${file} ${node.id}: ${error}`)
      failed = true
      continue
    }
    const text = canonicalNode(node)
    if (skipped > 0 || size + text.length > FIXTURE_BUDGET) {
      skipped++
      continue
    }
    size += text.length
    texts.push(text)
  }
  const out = `[\n${texts.map((t) => JSON.stringify(t)).join(',\n')}\n]\n`
  writeFileSync(join(OUT, `${basename(file)}.json`), out)
  total += out.length
  console.log(`${file}: ${texts.length} nodes, ${skipped} skipped, ${out.length} bytes`)
}
console.log(`total ${total} bytes`)
if (failed) process.exit(1)
