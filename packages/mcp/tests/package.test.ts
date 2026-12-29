import { describe, expect, test } from 'bun:test'
import { fileURLToPath } from 'node:url'

import packageJSON from '../package.json'

const RETIRED = ['pairdraw-mcp', 'pairdraw-mcp-http']

describe('published package', () => {
  test('is published with pairdraw-connect, the old server names only answering', () => {
    expect('private' in packageJSON).toBe(false)
    // bunx runs the first program when none has the package's name, so it must be the notice:
    // starting the companion for a client's configuration would fill its protocol stream.
    expect(Object.entries(packageJSON.bin)).toEqual([
      ...RETIRED.map((name): [string, string] => [name, './dist/retired.mjs']),
      ['pairdraw-connect', './dist/connect.mjs']
    ])
  })

  test('an old server name fails with one line on stderr and nothing on stdout', () => {
    const script = fileURLToPath(new URL('../src/retired.ts', import.meta.url))
    const result = Bun.spawnSync([process.execPath, script, '--version'])

    expect(result.exitCode).toBe(1)
    expect(result.stdout.toString()).toBe('')
    expect(result.stderr.toString()).toMatch(
      /^[^\n]*desktop app[^\n]*Settings, AI assistants[^\n]*\n$/
    )
  })
})
