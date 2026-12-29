import { isPrerelease } from '#release/version'

import { releaseVersion } from './context.ts'

/**
 * `folder` holds the build folder and the compiler cache; it is short because Skia's paths are long.
 * The Linux packages need the C library of the machine that built them or a newer one, so that
 * machine stays the one 0.22.5 was built on: a newer one would hand its users an update that does
 * not start.
 */
export const desktopBuilds = [
  {
    target: 'aarch64-apple-darwin',
    platform: 'macos-15',
    label: 'macos-arm64',
    folder: '/Users/runner/',
    saveBunCache: true
  },
  {
    target: 'x86_64-apple-darwin',
    platform: 'macos-15-intel',
    label: 'macos-x64',
    folder: '/Users/runner/',
    saveBunCache: true
  },
  {
    target: 'x86_64-pc-windows-msvc',
    platform: 'windows-latest',
    label: 'windows-x64',
    folder: 'D:\\',
    saveBunCache: true
  },
  {
    target: 'aarch64-pc-windows-msvc',
    platform: 'windows-latest',
    label: 'windows-arm64',
    folder: 'D:\\',
    saveBunCache: false
  },
  {
    target: 'x86_64-unknown-linux-gnu',
    platform: 'ubuntu-22.04',
    label: 'linux-x64',
    folder: '/home/runner/',
    saveBunCache: true
  },
  {
    target: 'aarch64-unknown-linux-gnu',
    platform: 'ubuntu-22.04-arm',
    label: 'linux-arm64',
    folder: '/home/runner/',
    saveBunCache: true
  }
] as const

export const desktopTargets = desktopBuilds.map((build) => build.target)

export type DesktopTarget = (typeof desktopTargets)[number]

/** Archives the release tooling packs itself, since Tauri's bundler makes neither (`native/pack.ts`). */
export type ArchiveFormat = 'zip' | 'tar.gz'

export interface DesktopAsset {
  /** The bundle Tauri's bundler writes, or for a packed archive the bundle it is packed from. */
  source: string
  /** The bundler's folder for this kind, below `bundle`. */
  folder: 'dmg' | 'macos' | 'nsis' | 'msi' | 'appimage' | 'deb' | 'rpm'
  /** The published file name. */
  name: string
  updaterKeys: string[]
  signed: boolean
  pack?: ArchiveFormat
}

/** What an installed app is known by to the system and to the version that replaces it. */
export interface DesktopProduct {
  name: string
  identifier: string
  /** The program's file name, without `.exe`. */
  program: string
  /** `PAIRDRAW_DATA_ID` of the build; without one the app uses the released app's data. */
  dataId?: string
}

/**
 * The program's name matters too: on Linux the updater of 0.22.5 starts it again by its path. On
 * macOS it reads `CFBundleExecutable` of the new app.
 */
const RELEASED: DesktopProduct = {
  name: 'Pairdraw',
  identifier: 'engineer.badry.pairdraw',
  program: 'Pairdraw'
}

/**
 * A pre-release is the app the developer builds are, with their name and data, so that it can be
 * tried beside the installed Pairdraw. No file of it may have the name of one of that app's.
 */
export const BESIDE_RELEASED = {
  name: 'Pairdraw Native',
  identifier: 'engineer.badry.pairdraw.native',
  program: 'pairdraw-native',
  dataId: 'engineer.badry.pairdraw.native'
} satisfies DesktopProduct

export function desktopProduct(version: string): DesktopProduct {
  return isPrerelease(version) ? BESIDE_RELEASED : RELEASED
}

/**
 * The file name of the MCP stdio program a package puts beside the app's, without `.exe`: the one
 * the app looks for there (`system_mcp_program`). The packages of both apps install into
 * `/usr/bin`, so their programs differ in name too.
 */
export function mcpProgramName(version: string): string {
  return desktopProduct(version).dataId ? 'pairdraw-native-mcp' : 'pairdraw-mcp'
}

/** Bundles are named after the product; the published files are `Pairdraw` whatever it is. */
const RELEASE_NAME = 'Pairdraw'

/** Required Pairdraw release outputs, not a discovery or packaging implementation. */
export function desktopAssets(target: DesktopTarget, version: string): DesktopAsset[] {
  releaseVersion(`v${version}`)
  const { name: product } = desktopProduct(version)

  if (target.endsWith('apple-darwin')) {
    const arch = target.startsWith('aarch64') ? 'aarch64' : 'x64'
    const platform = arch === 'x64' ? 'darwin-x86_64' : 'darwin-aarch64'
    return [
      {
        source: `${product}_${version}_${arch}.dmg`,
        folder: 'dmg',
        name: `${RELEASE_NAME}_${version}_${arch}.dmg`,
        updaterKeys: [],
        signed: false
      },
      {
        source: `${product}.app`,
        folder: 'macos',
        name: `${RELEASE_NAME}_${version}_${arch}.zip`,
        updaterKeys: [],
        signed: false,
        pack: 'zip'
      },
      {
        source: `${product}.app.tar.gz`,
        folder: 'macos',
        name: `${RELEASE_NAME}_${arch}.app.tar.gz`,
        updaterKeys: [platform, `${platform}-app`],
        signed: true
      }
    ]
  }
  if (target.endsWith('windows-msvc')) {
    const arch = target.startsWith('aarch64') ? 'arm64' : 'x64'
    const platform = target.startsWith('aarch64') ? 'windows-aarch64' : 'windows-x86_64'
    return [
      {
        source: `${product}_${version}_${arch}-setup.exe`,
        folder: 'nsis',
        name: `${RELEASE_NAME}_${version}_${arch}-setup.exe`,
        updaterKeys: [`${platform}-nsis`],
        signed: true
      },
      {
        source: `${product}_${version}_${arch}_en-US.msi`,
        folder: 'msi',
        name: `${RELEASE_NAME}_${version}_${arch}_en-US.msi`,
        updaterKeys: [platform, `${platform}-msi`],
        signed: true
      }
    ]
  }
  // Each Linux format spells the architecture its own way, as Tauri's bundler does.
  const arm = target.startsWith('aarch64')
  const appImageArch = arm ? 'aarch64' : 'amd64'
  const debArch = arm ? 'arm64' : 'amd64'
  const rpmArch = arm ? 'aarch64' : 'x86_64'
  const platform = arm ? 'linux-aarch64' : 'linux-x86_64'
  const deb = `${product}_${version}_${debArch}.deb`
  return [
    {
      source: `${product}_${version}_${appImageArch}.AppImage`,
      folder: 'appimage',
      name: `${RELEASE_NAME}_${version}_${appImageArch}.AppImage`,
      updaterKeys: [platform, `${platform}-appimage`],
      signed: true
    },
    {
      source: deb,
      folder: 'deb',
      name: `${RELEASE_NAME}_${version}_${debArch}.deb`,
      updaterKeys: [`${platform}-deb`],
      signed: true
    },
    {
      source: `${product}-${version}-1.${rpmArch}.rpm`,
      folder: 'rpm',
      name: `${RELEASE_NAME}-${version}-1.${rpmArch}.rpm`,
      updaterKeys: [`${platform}-rpm`],
      signed: true
    },
    // The Debian package's files, so the app runs from any folder without installing.
    {
      source: deb,
      folder: 'deb',
      name: `${RELEASE_NAME}_${version}_${appImageArch}.tar.gz`,
      updaterKeys: [],
      signed: false,
      pack: 'tar.gz'
    }
  ]
}
