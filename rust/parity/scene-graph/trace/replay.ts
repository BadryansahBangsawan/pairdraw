// Replays traced top-level SceneGraph calls on a fresh graph that mints the recorded ids, then
// compares each call's result/error and the final snapshot hash with the trace.
// Usage: TRACE_NOPATCH=1 TRACE_ROOT=<wt> bun replay.ts <dir>
import { createReadStream, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'

const ROOT = process.env.TRACE_ROOT ?? process.cwd()
const { SceneGraph } = await import(join(ROOT, 'packages/scene-graph/src/graph.ts'))
const { ser, resetBudget, snapshotHash } = await import('./trace-preload.ts')

type G = { ctorSeen: boolean; calls: any[]; end?: any; file: string }
const dir = process.argv[2]
let dbg = 0
const BAD = ['$fn', '$iter', '$trunc', '$cycle', '$promise', '$graph']
const stats = {
  graphs: 0, scopeReinvoked: 0, noEnd: 0, notFromCtor: 0, unreplayable: 0, replayed: 0, finalMatch: 0, callsReplayed: 0, resultMatch: 0,
  errMismatch: 0, threwUnexpected: 0, mintOverrun: 0, finalMatchTestOnly: 0, testOnlyGraphs: 0
}
const unreplayReason = new Map<string, number>()
const mismatchFiles = new Map<string, number>()
const inc = (m: Map<string, number>, k: string) => m.set(k, (m.get(k) ?? 0) + 1)

function hasBad(v: any): string | null {
  if (v === null || typeof v !== 'object') return null
  if (Array.isArray(v)) {
    for (const x of v) { const b = hasBad(x); if (b) return b }
    return null
  }
  for (const k of Object.keys(v)) {
    if (BAD.includes(k)) return k
    const b = hasBad(v[k]); if (b) return b
  }
  return null
}

function de(v: any, g: any): any {
  if (v === null || typeof v !== 'object') return v
  if (Array.isArray(v)) return v.map((x) => de(x, g))
  const keys = Object.keys(v)
  if (keys.length === 1) {
    const k = keys[0]
    if (k === '$u') return undefined
    if (k === '$num') return v.$num === '-0' ? -0 : v.$num === 'NaN' ? NaN : v.$num === 'Inf' ? Infinity : -Infinity
    if (k === '$big') return BigInt(v.$big)
    if (k === '$bytes') return new Uint8Array(Buffer.from(v.$bytes, 'base64'))
    if (k === '$map') return new Map(v.$map.map(([a, b]: any) => [de(a, g), de(b, g)]))
    if (k === '$set') return new Set(v.$set.map((x: any) => de(x, g)))
    if (k === '$node') return g.getNode(v.$node)
  }
  const o: Record<string, unknown> = {}
  for (const k of keys) o[k] = de(v[k], g)
  return o
}

async function run(file: string) {
  const graphs = new Map<number, G>()
  const rl = createInterface({ input: createReadStream(file), crlfDelay: Infinity })
  for await (const line of rl) {
    if (!line) continue
    const r = JSON.parse(line)
    if (r.k === 'ctor') graphs.set(r.g, { ctorSeen: r.ctorSeen, calls: [], file: r.file.replace(/:\d+$/, '') })
    else if (r.k === 'c') graphs.get(r.g)?.calls.push(r)
    else if (r.k === 'end') { const g = graphs.get(r.g); if (g) g.end = r }
    else if (r.k === 'ctx') { const g = graphs.get(r.g); if (g) g.end = r }
  }
  for (const [, g] of graphs) {
    stats.graphs++
    if (!g.end) { stats.noEnd++; continue }
    if (!g.ctorSeen) { stats.notFromCtor++; continue }
    const calls = g.ctorSeen ? g.calls.filter((c: any) => !(c.s === 0 && c.m === 'addPage')) : g.calls
    let reason: string | null = null
    for (const c of calls) {
      reason = hasBad(c.a)
      if (reason) break
    }
    if (reason) { stats.unreplayable++; inc(unreplayReason, reason); continue }
    stats.replayed++
    const minted: string[] = g.end.minted
    let i = 0
    let overrun = false
    const gen = () => {
      if (i < minted.length) return minted[i++]
      overrun = true
      return `overrun:${i++}`
    }
    let graph: any
    try { graph = new SceneGraph(gen) } catch { continue }
    const testOnly = calls.every((c: any) => /\/tests?\//.test(c.caller))
    if (testOnly) stats.testOnlyGraphs++
    const kids = new Map<number | undefined, any[]>()
    for (const c of calls) {
      const list = kids.get(c.p) ?? []
      list.push(c)
      kids.set(c.p, list)
    }
    for (const list of kids.values()) list.sort((x, y) => x.s - y.s)
    const runList = (list: any[] | undefined) => {
      for (const c of list ?? []) {
        stats.callsReplayed++
        let res: any, err: string | undefined
        try {
          const args = de(c.a, graph).map((x: any) => (x && typeof x === 'object' && x.$scope === 1 ? (() => { let ran = false; return () => { if (ran) { stats.scopeReinvoked++; return } ran = true; runList(kids.get(c.s)) } })() : x))
          res = graph[c.m](...args)
        } catch (e: any) {
          err = String(e?.message ?? e)
        }
        if ((err === undefined) !== (c.e === undefined)) {
          stats.errMismatch++
          if (err !== undefined) stats.threwUnexpected++
          continue
        }
        if (err !== undefined) { stats.resultMatch++; continue }
        resetBudget()
        const rs = ser(res, graph, [], false)
        const got = c.r && typeof c.r === 'object' && '$h' in c.r ? { $h: String(Bun.hash(JSON.stringify(rs) ?? 'u')) } : rs
        if (JSON.stringify(got) === JSON.stringify(c.r)) stats.resultMatch++
        else if (process.env.DEBUG && dbg++ < 3) console.log('MISMATCH', c.s, c.m, c.caller, JSON.stringify(c.a).slice(0, 200), '\n want', JSON.stringify(c.r).slice(0, 600), '\n got ', JSON.stringify(got).slice(0, 600))
      }
    }
    runList(kids.get(undefined))
    if (overrun) stats.mintOverrun++
    if (snapshotHash(graph) === g.end.hash) {
      stats.finalMatch++
      if (testOnly) stats.finalMatchTestOnly++
    } else inc(mismatchFiles, g.file)
  }
}

for (const f of readdirSync(dir).filter((f) => f.endsWith('.jsonl'))) await run(join(dir, f))
const pct = (a: number, b: number) => `${((100 * a) / Math.max(b, 1)).toFixed(1)}%`
console.log(JSON.stringify(stats))
console.log(`replayable graphs=${pct(stats.replayed, stats.graphs - stats.noEnd - stats.notFromCtor)} final_snapshot_match=${pct(stats.finalMatch, stats.replayed)} (test-caller-only graphs: ${pct(stats.finalMatchTestOnly, stats.testOnlyGraphs)}) per_call_result_match=${pct(stats.resultMatch, stats.callsReplayed)}`)
console.log('unreplayable reasons:', JSON.stringify([...unreplayReason]))
console.log('top mismatch test files:', [...mismatchFiles].sort((a, b) => b[1] - a[1]).slice(0, 15).map(([k, v]) => `${k}=${v}`).join(', '))
