import { describe, expect, setDefaultTimeout, test } from 'bun:test'
import { access, mkdtemp } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { CLI_ENTRY, FIXTURES } from '#cli-tests/helpers/paths'

setDefaultTimeout(60_000)

const FIXTURE = join(FIXTURES, 'gold-preview.fig')

async function cli(args: string[]) {
  const proc = Bun.spawn([process.execPath, CLI_ENTRY, ...args], { stdout: 'pipe', stderr: 'pipe' })
  const [stdout, stderr] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text()
  ])
  return { stdout, stderr, exitCode: await proc.exited }
}

async function exists(path: string): Promise<boolean> {
  return access(path).then(
    () => true,
    () => false
  )
}

describe('tool call with an export path', () => {
  // export_svg describes `path` as "Write exported data to this path instead of returning it".
  // A call that exits 0 must have written the file; otherwise it must fail and say why.
  test('export_svg either writes the path it was given or fails', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'pairdraw-tool-path-'))
    const out = join(dir, 'out.svg')
    const result = await cli([
      'tool',
      'call',
      'export_svg',
      FIXTURE,
      '--args',
      JSON.stringify({ ids: ['1:3463'], path: out })
    ])
    const written = await exists(out)
    expect({ exitCode: result.exitCode, written }).not.toEqual({ exitCode: 0, written: false })
  })
})
