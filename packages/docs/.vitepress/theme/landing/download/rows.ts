import { archLabel, extension } from './format'
import { filesFor, type Arch, type Platform, type Release, type ReleaseFile } from './releases'
import type { VisitorSystem } from './visitor'

/** A row of a system's card: one file, or two that people choose between by their system. */
export interface Row {
  label: string
  files: { label: string; file: ReleaseFile }[]
  /** The one for the visitor. */
  yours: boolean
}

type Labels = Parameters<typeof archLabel>[0]

/** The two rows of a system's card, with the visitor's own file marked. */
export function rowsFor(
  release: Release,
  platform: Platform,
  labels: Labels,
  visitor: VisitorSystem | null
): Row[] {
  const files = filesFor(release, platform)
  const own = visitor?.platform === platform
  if (platform === 'linux') {
    const arch: Arch = own ? (visitor.arch ?? 'x64') : 'x64'
    const pick = (formats: readonly string[]) =>
      files
        .filter((file) => file.arch === arch && formats.includes(file.format))
        .map((file) => ({ label: extension(file.format).replace('.App', 'App'), file }))
    return [pick(['appimage']), pick(['deb', 'rpm'])]
      .filter((row) => row.length > 0)
      .map((row, index) => ({
        label: row.map(({ label }) => label).join(', '),
        files: row,
        yours: own && index === 0
      }))
  }
  const installer = platform === 'mac' ? 'dmg' : 'exe'
  // A Mac's browser never tells its processor; every Mac sold since 2023 has Apple's.
  const likely: Arch = platform === 'mac' ? 'arm64' : 'x64'
  return files
    .filter((file) => file.format === installer)
    .map((file) => {
      const label = archLabel(labels, platform, file.arch)
      return {
        label,
        files: [{ label, file }],
        yours: own && file.arch === (visitor.arch ?? likely)
      }
    })
}
