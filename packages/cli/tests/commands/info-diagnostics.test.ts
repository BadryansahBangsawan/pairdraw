import { describe, expect, test } from 'bun:test'

import { CLI_ENTRY } from '#cli-tests/helpers/paths'

async function cli(args: string[]) {
  const proc = Bun.spawn([process.execPath, CLI_ENTRY, ...args], { stdout: 'pipe', stderr: 'pipe' })
  const [stdout, stderr] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text()
  ])
  return { stdout: stdout.trim(), stderr: stderr.trim(), exitCode: await proc.exited }
}

describe('info CLI diagnostics', () => {
  test('carries the reader diagnostics in its JSON', async () => {
    const run = await cli(['info', 'tests/fixtures/slots.fig', '--json'])
    expect(run.stderr).toBe('')
    expect(run.exitCode).toBe(0)
    const data = JSON.parse(run.stdout) as { diagnostics?: unknown }
    expect(Array.isArray(data.diagnostics)).toBe(true)
    // slots.fig is a healthy Figma file: its derived metadata must not read as broken parts.
    expect(data.diagnostics).toEqual([])
    expect((data as { diagnosticComponents?: unknown }).diagnosticComponents).toEqual([])
  })
})
