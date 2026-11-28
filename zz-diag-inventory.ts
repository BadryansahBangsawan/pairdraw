import { readerDiagnostics, parseFigFile } from '@pairdraw/core/io/formats/fig'
const files = process.argv.slice(2)
for (const file of files) {
  try {
    const graph = await parseFigFile(await Bun.file(file).arrayBuffer())
    const counts = new Map<string, number>()
    const samples = new Map<string, unknown>()
    for (const entry of readerDiagnostics(graph)) {
      counts.set(entry.kind, (counts.get(entry.kind) ?? 0) + 1)
      if (!samples.has(entry.kind)) samples.set(entry.kind, entry.diagnostic)
    }
    console.log(JSON.stringify({ file, counts: Object.fromEntries(counts), samples: Object.fromEntries(samples) }))
  } catch (error) {
    console.log(JSON.stringify({ file, error: String(error) }))
  }
}
