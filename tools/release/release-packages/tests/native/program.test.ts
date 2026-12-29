import { expect, test } from 'bun:test'
import { mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { releaseCommands } from '#release/native/commands'
import { assertReleaseProgram, placeMcpProgram, placeProgram } from '#release/native/program'

const FEED = { endpoint: 'https://example.com/latest.json', pubkey: 'the public key' }
const STABLE = Buffer.from(`\0engineer.badry.pairdraw\0${FEED.endpoint}\0${FEED.pubkey}\0`)
const BETA = Buffer.from('\0engineer.badry.pairdraw.native\0')

test('takes a stable program with the feed and the released data, and no other', () => {
  expect(() => assertReleaseProgram(STABLE, '1.0.0', FEED)).not.toThrow()
  expect(() => assertReleaseProgram(BETA, '1.0.0', FEED)).toThrow('without PAIRDRAW_DATA_ID')
  expect(() => assertReleaseProgram(Buffer.from('nothing'), '1.0.0', FEED)).toThrow(
    'lacks an update feed: PAIRDRAW_UPDATE_ENDPOINT'
  )
  expect(() => assertReleaseProgram(Buffer.from(FEED.endpoint), '1.0.0', FEED)).toThrow(
    'lacks an update feed: PAIRDRAW_UPDATE_PUBLIC_KEY'
  )
})

test('takes a pre-release with data of its own and no feed, and no other', () => {
  expect(() => assertReleaseProgram(BETA, '1.0.0-beta.1', FEED)).not.toThrow()
  expect(() => assertReleaseProgram(STABLE, '1.0.0-beta.1', FEED)).toThrow(
    "uses the released app's data"
  )
  expect(() => assertReleaseProgram(Buffer.concat([BETA, STABLE]), '1.0.0-beta.1', FEED)).toThrow(
    'has an update feed'
  )
})

test('puts the program where the bundler looks, by its released name', async () => {
  const root = await mkdtemp(join(tmpdir(), 'release-program-'))
  const stripped: string[] = []
  const commands = releaseCommands(root, async ({ args = [] }) => {
    stripped.push(args.at(-1) ?? '')
    return { stdout: '', stderr: '' }
  })
  try {
    const built = join(root, 'pairdraw-desktop')
    await writeFile(built, STABLE)
    const release = (target: string) => join(root, 'desktop', 'target', target, 'release')

    const linux = 'x86_64-unknown-linux-gnu'
    const program = await placeProgram(built, linux, '1.0.0', root, FEED, commands)
    expect(program).toBe(join(release(linux), 'Pairdraw'))
    expect((await stat(program)).mode & 0o111).toBe(0o111)
    expect(await readFile(program)).toEqual(STABLE)

    const windows = 'x86_64-pc-windows-msvc'
    expect(await placeProgram(built, windows, '1.0.0', root, FEED, commands)).toBe(
      join(release(windows), 'Pairdraw.exe')
    )
    expect(stripped).toEqual([program])
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})

test('puts the MCP program where the bundler takes the sidecar of a target, by the app it serves', async () => {
  const root = await mkdtemp(join(tmpdir(), 'release-mcp-program-'))
  const stripped: string[] = []
  const commands = releaseCommands(root, async ({ args = [] }) => {
    stripped.push(args.at(-1) ?? '')
    return { stdout: '', stderr: '' }
  })
  try {
    const built = join(root, 'pairdraw-mcp')
    await writeFile(built, 'a released program')
    const binaries = join(root, 'desktop', 'binaries')

    const linux = 'x86_64-unknown-linux-gnu'
    const program = await placeMcpProgram(built, linux, '1.0.0', root, commands)
    expect(program).toBe(join(binaries, `pairdraw-mcp-${linux}`))
    expect((await stat(program)).mode & 0o111).toBe(0o111)
    expect(stripped).toEqual([program])
    const windows = 'aarch64-pc-windows-msvc'
    expect(await placeMcpProgram(built, windows, '1.0.0', root, commands)).toBe(
      join(binaries, `pairdraw-mcp-${windows}.exe`)
    )

    // The program that looks for the pre-release's app is another one, with a name of its own.
    await expect(placeMcpProgram(built, linux, '1.0.0-beta.1', root, commands)).rejects.toThrow(
      "looks for the released app's"
    )
    await writeFile(built, BETA)
    expect(await placeMcpProgram(built, linux, '1.0.0-beta.1', root, commands)).toBe(
      join(binaries, `pairdraw-native-mcp-${linux}`)
    )
    await expect(placeMcpProgram(built, linux, '1.0.0', root, commands)).rejects.toThrow(
      'without PAIRDRAW_DATA_ID'
    )
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})
