import { copyFile, mkdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import * as v from 'valibot'

import { bundlePaths, resolveReportedAssets } from './artifacts.ts'
import { bundlerDirectory } from './bundle.ts'
import { desktopAssets, desktopTargets } from './catalog.ts'
import { releaseCommands } from './commands.ts'
import { createReleaseContext } from './context.ts'
import { digestFile, targetManifestSchema } from './manifest.ts'
import { packAsset } from './pack.ts'

const { identity, paths, version } = createReleaseContext()
const target = v.parse(v.picklist(desktopTargets), process.env.RELEASE_TARGET)
const expected = desktopAssets(target, version)
const assets = await resolveReportedAssets(
  bundlePaths(expected, bundlerDirectory(paths.root, target)),
  expected,
  paths.root
)
const commands = releaseCommands(paths.root)

await mkdir(paths.nativeOutput, { recursive: true })

for (const asset of assets) {
  if (asset.pack) await packAsset(asset, paths.nativeOutput, commands)
  else await copyFile(asset.source, join(paths.nativeOutput, asset.name))
}

const files = await Promise.all(
  assets.map(async ({ name }) => ({
    name,
    ...(await digestFile(join(paths.nativeOutput, name)))
  }))
)
const manifest = v.parse(targetManifestSchema, { ...identity, target, files })

await writeFile(join(paths.nativeOutput, 'manifest.json'), JSON.stringify(manifest, null, 2))
console.log(`Collected ${files.length} bundled and packed files for ${target}`)
