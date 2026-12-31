import { expect, test } from 'bun:test'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'

import { bundleConfig, openWithFragment } from '#release/native/bundle'
import type { DesktopTarget } from '#release/native/catalog'
import * as v from 'valibot'

import { resolveWorkspaceRoot } from '@pairdraw/package-artifacts-tools'

const installedSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({ bundle: v.object({ fileAssociations: v.array(v.object({ name: v.string() })) }) })
)
const FEED = { endpoint: 'https://example.com/latest.json', pubkey: 'the public key' }

const FILES = { infoPlist: 'Info.plist', openWith: 'open-with.wxs' }
const config = (version: string, target: DesktopTarget) =>
  bundleConfig(version, FEED, FILES, target).bundle
const names = (version: string) =>
  config(version, 'aarch64-apple-darwin').fileAssociations.map(({ name }) => name)

// The Windows installer keeps a document type under its name alone, whatever the product: two apps
// that use one name share the entry, and removing either takes it from the other.
test('a pre-release registers document types under names of its own', async () => {
  const root = await resolveWorkspaceRoot(process.cwd())
  const installed = v.parse(
    installedSchema,
    await readFile(join(root, 'desktop', 'tauri.conf.json'), 'utf8')
  ).bundle.fileAssociations
  const released = new Set(installed.map(({ name }) => name))

  expect(names('1.0.0-beta.1').filter((name) => released.has(name))).toEqual([])
  // The release that replaces the installed app takes its entries over.
  expect(names('1.0.0').filter((name) => !released.has(name))).toEqual([])
})

const extensions = (target: DesktopTarget) =>
  config('1.0.0', target).fileAssociations.flatMap(({ ext }) => ext)

test('draw.io diagrams are offered and never the default, HTML pages are not offered', () => {
  for (const target of ['aarch64-apple-darwin', 'x86_64-unknown-linux-gnu'] as const) {
    expect(extensions(target)).toContain('drawio')
    expect(extensions(target)).toContain('dio')
    expect(extensions(target)).not.toContain('html')
  }
  // An association of either Windows installer takes the default; they get "Open with" entries.
  expect(extensions('x86_64-pc-windows-msvc')).not.toContain('drawio')
  const { windows } = config('1.0.0', 'x86_64-pc-windows-msvc')
  expect(windows.nsis.installerHooks).toEndWith('open-with.nsh')
  expect(windows.wix.fragmentPaths).toEqual(['open-with.wxs'])

  const fragment = openWithFragment('1.0.0-beta.1')
  for (const extension of ['drawio', 'dio']) {
    const key = `Software\\Classes\\.${extension}`
    expect(fragment).toContain(`Key="${key}\\OpenWithProgids"`)
    expect(fragment).not.toContain(`Key="${key}"`)
  }
})
