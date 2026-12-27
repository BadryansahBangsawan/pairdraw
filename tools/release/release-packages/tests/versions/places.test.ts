import { afterEach, beforeEach, expect, test } from 'bun:test'
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'

import {
  findVersionProblems,
  readRootManifest,
  versionPlaces,
  writeVersion
} from '#release/versions/places'

const manifest = (version: string) => `{\n  "name": "x",\n  "version": "${version}"\n}\n`
const cargo = (version: string) =>
  `[package]\nname = "x"\nversion = "${version}"\n\n[dependencies]\nserde = { version = "9" }\n`

const FILES: Record<string, string> = {
  'package.json': `{\n  "name": "app",\n  "version": "0.1.0",\n  "workspaces": ["packages/a", "packages/docs", "tools/b"]\n}\n`,
  'packages/a/package.json': manifest('0.1.0'),
  'packages/docs/package.json': manifest('7.7.7'),
  'tools/b/package.json': '{\n  "name": "b"\n}\n',
  'bun.lock': `{\n  "workspaces": {\n    "packages/a": {\n      "name": "a",\n      "version": "0.1.0",\n    },\n    "packages/docs": {\n      "name": "docs",\n      "version": "7.7.7",\n    },\n  }\n}\n`,
  'extensions/chrome/package.json': manifest('0.1.0'),
  'extensions/vscode/package.json': manifest('0.1.0'),
  'extensions/chrome/manifest.json': `{\n  "name": "x",\n  "version": "0.1.0",\n  "icons": {}\n}\n`,
  'desktop/tauri.conf.json': manifest('0.1.0'),
  'desktop/Cargo.toml': cargo('0.1.0'),
  'rust/desktop/Cargo.toml': cargo('0.1.0'),
  'rust/mcp/Cargo.toml': `[workspace]\nmembers = ["a"]\n\n[workspace.package]\nversion = "0.1.0"\nrust-version = "1.97"\n`,
  'desktop/Cargo.lock': `[[package]]\nname = "pairdraw"\nversion = "0.1.0"\n\n[[package]]\nname = "serde"\nversion = "9.0.0"\nsource = "registry"\n`,
  'rust/desktop/Cargo.lock': `[[package]]\nname = "pairdraw-desktop"\nversion = "0.1.0"\n\n[[package]]\nname = "pairdraw-mcp-server"\nversion = "0.1.0"\ndependencies = []\n`,
  // The command line is a crate called `pairdraw` too, with a version of its own.
  'rust/app/Cargo.lock': `[[package]]\nname = "pairdraw"\nversion = "3.3.3"\n`
}
const LOCKFILES = Object.keys(FILES).filter((file) => file.endsWith('Cargo.lock'))

let root = ''
const read = (file: string) => readFile(join(root, file), 'utf8')

beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), 'release-versions-'))
  for (const [file, text] of Object.entries(FILES)) {
    await mkdir(dirname(join(root, file)), { recursive: true })
    await writeFile(join(root, file), text)
  }
})
afterEach(() => rm(root, { recursive: true, force: true }))

test('one command writes the version in every place, and only there', async () => {
  const places = await versionPlaces(root, LOCKFILES)
  expect(await findVersionProblems(root, places, '0.1.0')).toEqual([])

  const changed = await writeVersion(root, places, '1.0.0')

  expect(await findVersionProblems(root, places, '1.0.0')).toEqual([])
  expect((await readRootManifest(root)).version).toBe('1.0.0')
  const untouched = new Set([
    'packages/docs/package.json',
    'tools/b/package.json',
    'rust/app/Cargo.lock'
  ])
  expect(changed.sort()).toEqual(
    Object.keys(FILES)
      .filter((file) => !untouched.has(file))
      .sort()
  )
  for (const [file, text] of Object.entries(FILES)) {
    expect(await read(file)).toBe(untouched.has(file) ? text : text.replaceAll('0.1.0', '1.0.0'))
  }
})

test('a pre-release can be written everywhere; Chrome gets numbers and the name beside them', async () => {
  const places = await versionPlaces(root, LOCKFILES)

  await writeVersion(root, places, '1.0.0-beta.1')
  expect(await findVersionProblems(root, places, '1.0.0-beta.1')).toEqual([])
  expect(await read('extensions/chrome/manifest.json')).toContain(
    '"version": "1.0.0",\n  "version_name": "1.0.0-beta.1",\n  "icons"'
  )
  expect(await read('rust/desktop/Cargo.toml')).toContain('version = "1.0.0-beta.1"')

  await writeVersion(root, places, '1.0.0')
  expect(await read('extensions/chrome/manifest.json')).toBe(
    FILES['extensions/chrome/manifest.json']?.replace('0.1.0', '1.0.0') ?? ''
  )
})

test('names each place that says something else', async () => {
  await writeFile(join(root, 'rust/desktop/Cargo.toml'), cargo('0.0.9'))
  await writeFile(join(root, 'desktop/tauri.conf.json'), '{}')
  const places = await versionPlaces(root, LOCKFILES)

  expect(await findVersionProblems(root, places, '0.1.0')).toEqual([
    { file: 'desktop/tauri.conf.json', label: 'version', found: null, wanted: '0.1.0' },
    { file: 'rust/desktop/Cargo.toml', label: 'version', found: '0.0.9', wanted: '0.1.0' }
  ])
})

test('writes nothing for what is no release version', async () => {
  const places = await versionPlaces(root, LOCKFILES)
  await expect(writeVersion(root, places, '1.0')).rejects.toThrow()
  await expect(writeVersion(root, places, '1.0.0-rc.1')).rejects.toThrow()
  expect(await read('package.json')).toBe(FILES['package.json'] ?? '')
})
