// Usage: bun analyze.ts <dir-with-jsonl>
import { createReadStream, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

const dir = process.argv[2]
const files = readdirSync(dir).filter((f) => f.endsWith('.jsonl')).map((f) => join(dir, f))
let badLines = 0
let totalBytes = 0
let topBytes = 0
let graphs = 0, ctorSeen = 0, customGen = 0
let top = 0, nested = 0, topFnFree = 0, topClean = 0, topErr = 0, resTrunc = 0, resFn = 0, resIter = 0, argNodeRef = 0, argCls = 0
const perGraphCalls = new Map<string, number>()
const perGraphBytes = new Map<string, number>()
const fnByMethod = new Map<string, number>()
const byMethod = new Map<string, number>()
const callerKind = new Map<string, number>()
const callerSrc = new Map<string, number>()
const graphFiles = new Map<string, number>()
let endN = 0, endAllMinted = 0, nodesTot = 0, mintedTot = 0, directW = 0, graphsDirectW = 0, mapRepl = 0, graphsMapRepl = 0
const inc = (m: Map<string, number>, k: string, n = 1) => m.set(k, (m.get(k) ?? 0) + n)

for (const f of files) {
  totalBytes += statSync(f).size
  const tag = f
  const rl = createInterface({ input: createReadStream(f), crlfDelay: Infinity })
  for await (const line of rl) {
    if (!line) continue
    let r: any
    try { r = JSON.parse(line) } catch { badLines++; continue }
    const gk = `${tag}#${r.g}`
    if (r.k === 'ctor') {
      graphs++
      if (r.ctorSeen) ctorSeen++
      if (r.customGen) customGen++
      inc(graphFiles, r.file.replace(/:\d+$/, ''))
    } else if (r.k === 'n') nested++
    else if (r.k === 'c') {
      top++
      topBytes += line.length + 1
      inc(perGraphCalls, gk)
      inc(perGraphBytes, gk, line.length + 1)
      inc(byMethod, r.m)
      if (r.af.fn === 0) topFnFree++
      else inc(fnByMethod, r.m)
      if (r.af.fn === 0 && r.af.cls === 0 && r.af.iter === 0 && r.af.trunc === 0 && r.af.cycle === 0) topClean++
      if (r.af.nodeRef) argNodeRef++
      if (r.af.cls) argCls++
      if (r.e !== undefined) topErr++
      if (r.rf?.trunc) resTrunc++
      if (r.rf?.fn) resFn++
      if (r.rf?.iter) resIter++
      const c: string = r.caller
      const kind = /\/tests?\//.test(c) ? 'test' : c.includes('/src/') ? 'src' : 'other'
      inc(callerKind, kind)
      if (kind === 'src') inc(callerSrc, c.replace(/:\d+$/, '').replace(/^packages\//, ''))
    } else if (r.k === 'end') {
      endN++
      nodesTot += r.nodes
      mintedTot += r.mintedNodes
      if (r.nodes === r.mintedNodes) endAllMinted++
      directW += r.directWrites
      if (r.directWrites) graphsDirectW++
      mapRepl += r.mapReplaced
      if (r.mapReplaced) graphsMapRepl++
    }
  }
}
const pct = (a: number, b: number) => `${((100 * a) / Math.max(b, 1)).toFixed(1)}%`
const dist = (vals: number[]) => {
  vals.sort((a, b) => a - b)
  const q = (p: number) => vals[Math.min(vals.length - 1, Math.floor(p * vals.length))] ?? 0
  return `n=${vals.length} min=${vals[0] ?? 0} p50=${q(0.5)} p90=${q(0.9)} p99=${q(0.99)} max=${vals.at(-1) ?? 0}`
}
const topN = (m: Map<string, number>, n: number) => [...m].sort((a, b) => b[1] - a[1]).slice(0, n).map(([k, v]) => `${k}=${v}`).join(', ')
// graphs with zero top-level calls beyond ctor
console.log(`bad_lines=${badLines} files=${files.length} jsonl_total=${(totalBytes / 1e6).toFixed(1)}MB top_level_lines=${(topBytes / 1e6).toFixed(1)}MB`)
console.log(`graphs=${graphs} ctorSeen=${pct(ctorSeen, graphs)} customIdGen=${pct(customGen, graphs)}`)
console.log(`top_calls=${top} nested_calls=${nested} errors=${topErr}`)
console.log(`args_without_functions=${pct(topFnFree, top)} args_fully_plain=${pct(topClean, top)} args_with_node_ref=${pct(argNodeRef, top)} args_with_class_instances=${pct(argCls, top)}`)
console.log(`results_truncated=${resTrunc} results_with_fn=${resFn} results_iterators=${resIter}`)
console.log(`calls_per_graph: ${dist([...perGraphCalls.values()])} (graphs with >=1 top-level call: ${perGraphCalls.size})`)
console.log(`bytes_per_graph: ${dist([...perGraphBytes.values()])}`)
console.log(`callback_methods: ${topN(fnByMethod, 15)}`)
console.log(`top_methods: ${topN(byMethod, 30)}`)
console.log(`caller_kind: ${topN(callerKind, 5)}`)
console.log(`src_callers: ${topN(callerSrc, 25)}`)
console.log(`end: graphs=${endN} nodes=${nodesTot} minted_by_graph_gen=${pct(mintedTot, nodesTot)} graphs_all_minted=${pct(endAllMinted, endN)} direct_map_writes=${directW} in_graphs=${graphsDirectW} nodes_map_replaced=${mapRepl} in_graphs=${graphsMapRepl}`)
