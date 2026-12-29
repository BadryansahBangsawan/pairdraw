import { chmod, copyFile, mkdir, readFile } from 'node:fs/promises'
import { join } from 'node:path'

import * as v from 'valibot'

import {
  bundlerDirectory,
  FALLBACK_FOLDER,
  FALLBACK_LIBRARIES,
  FALLBACK_OWNERS,
  SIDECARS
} from './bundle.ts'
import {
  BESIDE_RELEASED,
  desktopProduct,
  desktopTargets,
  mcpProgramName,
  type DesktopTarget
} from './catalog.ts'
import { releaseCommands } from './commands.ts'
import { createReleaseContext } from './context.ts'
import { updaterFeed, type UpdaterFeed } from './updater.ts'

/**
 * The data folder and the feed are compiled into the program and nothing shows them afterwards: a
 * stable app built like a pre-release would open without the person's documents, a pre-release
 * built like a stable one would write into them.
 */
export function assertReleaseProgram(program: Buffer, version: string, feed: UpdaterFeed): void {
  const { identifier, dataId } = desktopProduct(version)
  const beside = dataId !== undefined
  // `DATA_MARK` of `rust/shared/desktop-services/src/scope.rs`.
  if (!program.includes(`pairdraw-data-id=${dataId ?? identifier};`)) {
    throw new Error(
      beside
        ? `The program uses the released app's data: build it with PAIRDRAW_DATA_ID=${BESIDE_RELEASED.dataId}`
        : "The program does not use the released app's data: build it without PAIRDRAW_DATA_ID"
    )
  }
  for (const [name, value] of [
    ['PAIRDRAW_UPDATE_ENDPOINT', feed.endpoint],
    ['PAIRDRAW_UPDATE_PUBLIC_KEY', feed.pubkey]
  ] as const) {
    if (program.includes(value) === beside) {
      throw new Error(`The program ${beside ? 'has' : 'lacks'} an update feed: ${name}`)
    }
  }
}

/** Puts the built native program where Tauri's bundler looks for the one it packs. */
export async function placeProgram(
  built: string,
  target: DesktopTarget,
  version: string,
  root: string,
  feed: UpdaterFeed,
  commands = releaseCommands(root)
): Promise<string> {
  const suffix = target.endsWith('windows-msvc') ? '.exe' : ''
  const directory = bundlerDirectory(root, target)
  const program = join(directory, `${desktopProduct(version).program}${suffix}`)

  assertReleaseProgram(await readFile(built), version, feed)
  await mkdir(directory, { recursive: true })
  await copyFile(built, program)
  if (!suffix) await chmod(program, 0o755)
  if (target.endsWith('linux-gnu')) await commands.stripSymbols(program)
  return program
}

/**
 * Copies the libraries a Linux package carries, and their licence texts, from the computer that
 * built the program.
 */
export async function placeFallbackLibraries(
  target: DesktopTarget,
  root: string,
  system = '/'
): Promise<void> {
  const libraries = join(system, 'usr', 'lib', `${target.split('-')[0]}-linux-gnu`)
  const folder = join(root, 'desktop', FALLBACK_FOLDER)

  await mkdir(folder, { recursive: true })
  for (const name of FALLBACK_LIBRARIES) {
    await copyFile(join(libraries, name), join(folder, name))
  }
  for (const owner of FALLBACK_OWNERS) {
    const licence = join(system, 'usr', 'share', 'doc', owner, 'copyright')
    await copyFile(licence, join(folder, `${owner}.copyright`))
  }
}

/**
 * Puts the built MCP program (`rust/mcp/stdio`) where the bundler takes it from. It finds the app
 * through the folder compiled into it, so it is checked like the app.
 */
export async function placeMCPProgram(
  built: string,
  target: DesktopTarget,
  version: string,
  root: string,
  commands = releaseCommands(root)
): Promise<string> {
  const suffix = target.endsWith('windows-msvc') ? '.exe' : ''
  const directory = join(root, 'desktop', SIDECARS)
  const program = join(directory, `${mcpProgramName(version)}-${target}${suffix}`)

  const beside = desktopProduct(version).dataId !== undefined
  if ((await readFile(built)).includes(BESIDE_RELEASED.dataId) !== beside) {
    throw new Error(
      beside
        ? `The MCP program looks for the released app's data: build it with PAIRDRAW_DATA_ID=${BESIDE_RELEASED.dataId}`
        : "The MCP program does not look for the released app's data: build it without PAIRDRAW_DATA_ID"
    )
  }
  await mkdir(directory, { recursive: true })
  await copyFile(built, program)
  if (!suffix) await chmod(program, 0o755)
  if (target.endsWith('linux-gnu')) await commands.stripSymbols(program)
  return program
}

if (import.meta.main) {
  const { version, repository, paths } = createReleaseContext()
  const target = v.parse(v.picklist(desktopTargets), process.env.RELEASE_TARGET)
  const suffix = target.endsWith('windows-msvc') ? '.exe' : ''
  const folder = v.parse(v.pipe(v.string(), v.nonEmpty()), process.env.CARGO_TARGET_DIR)
  const program = await placeProgram(
    join(folder, target, 'release', `pairdraw-desktop${suffix}`),
    target,
    version,
    paths.root,
    updaterFeed(process.env, repository)
  )
  const mcp = await placeMCPProgram(
    join(folder, target, 'release', `pairdraw-mcp${suffix}`),
    target,
    version,
    paths.root
  )
  if (target.endsWith('linux-gnu')) await placeFallbackLibraries(target, paths.root)
  console.log(`Placed ${program} and ${mcp}`)
}
