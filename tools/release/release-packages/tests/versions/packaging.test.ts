import { expect, test } from 'bun:test'
import { copyFile, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { resolveWorkspaceRoot, runCommand } from '@pairdraw/package-artifacts-tools'

/** `rust/desktop/packaging/version.sh`, asked for every form of a version in Cargo.toml. */
async function forms(version: string): Promise<string[]> {
  const root = await mkdtemp(join(tmpdir(), 'release-version-sh-'))
  try {
    const script = join(root, 'packaging', 'version.sh')
    await mkdir(join(root, 'packaging'))
    await copyFile(
      join(await resolveWorkspaceRoot(import.meta.dir), 'rust/desktop/packaging/version.sh'),
      script
    )
    await writeFile(
      join(root, 'Cargo.toml'),
      `[package]\nname = "x"\nversion = "${version}"\n\n[dependencies]\ny = "9.9.9"\n`
    )
    const printed: string[] = []
    for (const form of [[], ['plain'], ['build']]) {
      const { stdout } = await runCommand({ command: 'sh', args: [script, ...form], cwd: root })
      printed.push(stdout.trim())
    }
    return printed
  } finally {
    await rm(root, { recursive: true, force: true })
  }
}

test('developer packages take a release and a pre-release', async () => {
  expect(await forms('1.0.0')).toEqual(['1.0.0', '1.0.0', '1.0.0'])
  expect(await forms('1.0.0-beta.12')).toEqual(['1.0.0-beta.12', '1.0.0', '1.0.0.12'])
})

test('and nothing else', async () => {
  await expect(forms('1.0')).rejects.toThrow()
  await expect(forms('1.0.0-rc.1')).rejects.toThrow()
})
