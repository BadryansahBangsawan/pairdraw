import { describe, expect, test } from 'bun:test'

import {
  classifyAsset,
  type Release,
  type ReleaseFile
} from '#docs-config/theme/landing/download/releases'
import { rowsFor } from '#docs-config/theme/landing/download/rows'

const NAMES = [
  'Pairdraw_0.22.5_aarch64.dmg',
  'Pairdraw_0.22.5_x64.dmg',
  'Pairdraw_0.22.5_x64.zip',
  'Pairdraw_0.22.5_x64-setup.exe',
  'Pairdraw_0.22.5_arm64-setup.exe',
  'Pairdraw_0.22.5_x64_en-US.msi',
  'Pairdraw_0.22.5_amd64.AppImage',
  'Pairdraw_0.22.5_aarch64.AppImage',
  'Pairdraw_0.22.5_amd64.deb',
  'Pairdraw-0.22.5-1.x86_64.rpm'
]
const files = NAMES.map((name) => classifyAsset({ name, url: `https://x/${name}`, size: 1 }))
const RELEASE: Release = {
  version: '0.22.5',
  date: '2026-12-08',
  url: 'https://x',
  files: files.filter((file): file is ReleaseFile => file !== null),
  checksums: null
}
const LABELS = { arch: { appleSilicon: 'Apple silicon', intel: 'Intel', x64: 'x64', arm: 'ARM64' } }
const mine = (rows: ReturnType<typeof rowsFor>) =>
  rows.filter((row) => row.yours).flatMap((row) => row.files.map(({ file }) => file.name))

describe('the file a visitor is offered', () => {
  test('is the Apple silicon image on a Mac that does not say what it has', () => {
    const rows = rowsFor(RELEASE, 'mac', LABELS, { platform: 'mac', arch: null })
    expect(rows.map((row) => row.label)).toEqual(['Apple silicon', 'Intel'])
    expect(mine(rows)).toEqual(['Pairdraw_0.22.5_aarch64.dmg'])
  })

  test('follows the processor the browser reports', () => {
    const mac = rowsFor(RELEASE, 'mac', LABELS, { platform: 'mac', arch: 'x64' })
    expect(mine(mac)).toEqual(['Pairdraw_0.22.5_x64.dmg'])
    const windows = rowsFor(RELEASE, 'windows', LABELS, { platform: 'windows', arch: 'arm64' })
    expect(mine(windows)).toEqual(['Pairdraw_0.22.5_arm64-setup.exe'])
    const linux = rowsFor(RELEASE, 'linux', LABELS, { platform: 'linux', arch: 'arm64' })
    expect(mine(linux)).toEqual(['Pairdraw_0.22.5_aarch64.AppImage'])
  })

  test('is nobody else’s: other systems and phones mark none', () => {
    expect(mine(rowsFor(RELEASE, 'windows', LABELS, { platform: 'mac', arch: null }))).toEqual([])
    expect(mine(rowsFor(RELEASE, 'mac', LABELS, null))).toEqual([])
  })

  test('Linux has its packages in one row', () => {
    const rows = rowsFor(RELEASE, 'linux', LABELS, null)
    expect(rows.map((row) => row.label)).toEqual(['AppImage', '.deb, .rpm'])
  })
})
