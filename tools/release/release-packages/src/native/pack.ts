import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import type { ReportedAsset } from './artifacts.ts'
import type { releaseCommands } from './commands.ts'

type PackCommands = Pick<
  ReturnType<typeof releaseCommands>,
  'zipApp' | 'extractDebian' | 'tarDirectory'
>

const TAR_GZ = '.tar.gz'

/**
 * Packs an archive Tauri's bundler does not make: the signed macOS app as a `.zip`, and on Linux
 * the Debian package's files as a `.tar.gz` with one top-level folder named after the archive.
 */
export async function packAsset(
  asset: ReportedAsset,
  output: string,
  commands: PackCommands
): Promise<string> {
  const archive = join(output, asset.name)

  if (asset.pack === 'zip') {
    await commands.zipApp(asset.source, archive)
    return archive
  }
  if (asset.pack !== 'tar.gz' || !asset.name.endsWith(TAR_GZ)) {
    throw new Error(`Not a packed archive: ${asset.name}`)
  }

  const temporary = await mkdtemp(join(tmpdir(), 'release-pack-'))
  try {
    const folder = asset.name.slice(0, -TAR_GZ.length)
    await commands.extractDebian(asset.source, join(temporary, folder))
    await commands.tarDirectory(temporary, folder, archive)
  } finally {
    await rm(temporary, { recursive: true, force: true })
  }
  return archive
}
