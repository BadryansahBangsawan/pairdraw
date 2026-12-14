/**
 * Compares two renders of every calibration fixture (`capture.ts` manifest), pixel by pixel on
 * premultiplied RGBA: per fixture and per class, the largest channel difference and the share of
 * pixels whose largest channel difference exceeds 0, 1, 2, 4, 8 and 16.
 *
 *   bun rust/parity/render/calib/compare.ts <capture-dir> <a> <b> [--json]
 *
 * `<a>` and `<b>` are file suffixes: `direct`, `replay`, `m158`, `m150` (`<name>.<suffix>.rgba`).
 */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const [dir, a, b] = process.argv.slice(2)
if (!dir || !a || !b) throw new Error('usage: compare.ts <capture-dir> <a> <b> [--json]')
const THRESHOLDS = [0, 1, 2, 4, 8, 16] as const

interface Entry {
  name: string
  class: string
  width: number
  height: number
}

interface Stat {
  name: string
  class: string
  pixels: number
  max: number
  /** Pixels whose largest channel difference is above each threshold. */
  over: number[]
}

const manifest = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8')) as Entry[]
const stats: Stat[] = []
for (const entry of manifest) {
  const pa = join(dir, `${entry.name}.${a}.rgba`)
  const pb = join(dir, `${entry.name}.${b}.rgba`)
  if (!existsSync(pa) || !existsSync(pb)) continue
  const x = readFileSync(pa)
  const y = readFileSync(pb)
  const pixels = entry.width * entry.height
  if (x.length !== pixels * 4 || y.length !== pixels * 4) {
    throw new Error(`${entry.name}: size mismatch ${x.length} ${y.length} ${pixels * 4}`)
  }
  const over = THRESHOLDS.map(() => 0)
  let max = 0
  for (let i = 0; i < x.length; i += 4) {
    let d = 0
    for (let c = 0; c < 4; c++) {
      const v = Math.abs((x[i + c] ?? 0) - (y[i + c] ?? 0))
      if (v > d) d = v
    }
    if (d > max) max = d
    for (let t = 0; t < THRESHOLDS.length; t++) if (d > (THRESHOLDS[t] ?? 0)) over[t] = (over[t] ?? 0) + 1
  }
  stats.push({ name: entry.name, class: entry.class, pixels, max, over })
}

const pct = (n: number, of: number) => ((100 * n) / of).toFixed(3).padStart(7)
if (process.argv.includes('--json')) {
  console.log(JSON.stringify(stats))
} else {
  const head = THRESHOLDS.map((t) => `>${t}`.padStart(8)).join('')
  console.log(`${'fixture'.padEnd(36)} max${head}   (% of pixels, ${a} vs ${b})`)
  for (const s of stats) {
    console.log(
      `${s.name.padEnd(36)} ${String(s.max).padStart(3)}${s.over.map((n) => ` ${pct(n, s.pixels)}`).join('')}`
    )
  }
  const classes = [...new Set(stats.map((s) => s.class))]
  console.log('')
  for (const klass of classes) {
    const group = stats.filter((s) => s.class === klass)
    const pixels = group.reduce((sum, s) => sum + s.pixels, 0)
    const max = Math.max(...group.map((s) => s.max))
    const over = THRESHOLDS.map((_, t) => group.reduce((sum, s) => sum + (s.over[t] ?? 0), 0))
    console.log(
      `${`class ${klass}`.padEnd(36)} ${String(max).padStart(3)}${over.map((n) => ` ${pct(n, pixels)}`).join('')}`
    )
  }
}
