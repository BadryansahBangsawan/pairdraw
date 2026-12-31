import { appendFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import * as v from 'valibot'

import { readPackageManifest } from '@pairdraw/package-artifacts-tools'

import { buildEnvironment, bundleConfig, openWithFragment, releaseInfoPlist } from './bundle.ts'
import { desktopTargets } from './catalog.ts'
import { releaseCommands } from './commands.ts'
import { createReleaseContext } from './context.ts'
import { digestFile } from './manifest.ts'
import { updaterFeed } from './updater.ts'

/**
 * CI-only override; the checked-in local Tauri build remains self-contained. It is also the only
 * place a build gets an update feed and signed updater artifacts (`updater.ts`): the bundler from
 * the config, the native app from the environment of the steps that follow.
 */
export async function prepareSharedFrontend(
  context: ReturnType<typeof createReleaseContext>,
  commands = releaseCommands(context.paths.root),
  env: NodeJS.ProcessEnv = process.env
): Promise<void> {
  const { identity, version, paths, repository } = context
  const feed = updaterFeed(env, repository)
  const source = await commands.git('rev-parse', 'HEAD')
  const manifest = await readPackageManifest(join(paths.root, 'package.json'))
  const archive = await digestFile(join(paths.root, 'frontend.tar'))

  if (source !== identity.sourceCommit) throw new Error('Unexpected source checkout')
  if (manifest.version !== version) throw new Error('Source version does not match release tag')
  if (archive.sha256 !== identity.frontendSha256) throw new Error('Shared frontend digest mismatch')

  const target = v.parse(v.picklist(desktopTargets), env.RELEASE_TARGET)
  const infoPlist = join(paths.root, 'release-info.plist')
  await writeFile(infoPlist, releaseInfoPlist(version))
  const openWith = join(paths.root, 'release-open-with.wxs')
  await writeFile(openWith, openWithFragment(version))
  await writeFile(
    join(paths.root, 'release-build-config.json'),
    JSON.stringify(bundleConfig(version, feed, { infoPlist, openWith }, target))
  )
  if (env.GITHUB_ENV) {
    const lines = Object.entries(buildEnvironment(version, feed)).map(([name, value]) => {
      if (/[\r\n]/.test(value)) throw new Error(`${name} must be one line`)
      return `${name}=${value}\n`
    })
    await appendFile(env.GITHUB_ENV, lines.join(''))
  }
}

if (import.meta.main) {
  await prepareSharedFrontend(createReleaseContext())
}
