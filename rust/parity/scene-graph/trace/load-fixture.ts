// Usage: bun --preload trace-preload.ts load-fixture.ts <file>
import { join } from 'node:path'
const ROOT = process.env.TRACE_ROOT ?? process.cwd()
const { loadDocument } = await import(join(ROOT, 'packages/cli/src/headless.ts'))
const g = await loadDocument(process.argv[2])
console.log('nodes', g.nodes.size)
