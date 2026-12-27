import { expect, test } from 'bun:test'
import { mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { releaseCommands } from '#release/native/commands'
import { assertReleaseProgram, placeProgram } from '#release/native/program'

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
