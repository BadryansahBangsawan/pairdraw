import { expect, test } from 'bun:test'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'

import { bundleConfig } from '#release/native/bundle'
import * as v from 'valibot'

import { resolveWorkspaceRoot } from '@pairdraw/package-artifacts-tools'

const installedSchema = v.pipe(
  v.string(),
  v.parseJson(),
  v.object({ bundle: v.object({ fileAssociations: v.array(v.object({ name: v.string() })) }) })
)
const FEED = { endpoint: 'https://example.com/latest.json', pubkey: 'the public key' }

const names = (version: string) =>
  bundleConfig(version, FEED, 'Info.plist').bundle.fileAssociations.map(({ name }) => name)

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
