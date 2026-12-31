import { expect, test } from 'bun:test'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { releaseCommands } from '#release/native/commands'
import { desktopReleasePaths } from '#release/native/context'
import { prepareSharedFrontend } from '#release/native/frontend'
import { digestFile } from '#release/native/manifest'

import { minisignPublicKey, UPSTREAM_PUBLIC_KEY } from '../helpers/minisign.ts'

const pubkey = minisignPublicKey()
const updater = {
  endpoints: [
    'https://github.com/BadryansahBangsawan/pairdraw/releases/latest/download/latest.json'
  ],
  pubkey
}

function updaterEnvironment(scenario: string): NodeJS.ProcessEnv {
  if (scenario === 'no updater key') return {}
  if (scenario === 'upstream updater key') return { UPDATER_PUBLIC_KEY: UPSTREAM_PUBLIC_KEY }
  return { UPDATER_PUBLIC_KEY: pubkey }
}

/** What the bundler and the build of the native app are told, by the version. */
const NATIVE_INPUTS = {
  '0.15.0': {
    config: {
      productName: 'Pairdraw',
      identifier: 'engineer.badry.pairdraw',
      mainBinaryName: 'Pairdraw'
    },
    mcp: 'binaries/pairdraw-mcp',
    build: '0.15.0',
    wix: undefined,
    environment: [
      'PRODUCT_NAME=Pairdraw',
      'PRODUCT_PROGRAM=Pairdraw',
      `PAIRDRAW_UPDATE_ENDPOINT=${updater.endpoints[0]}`,
      `PAIRDRAW_UPDATE_PUBLIC_KEY=${pubkey}`
    ]
  },
  '0.16.0-beta.2': {
    config: {
      productName: 'Pairdraw Native',
      identifier: 'engineer.badry.pairdraw.native',
      mainBinaryName: 'pairdraw-native'
    },
    mcp: 'binaries/pairdraw-native-mcp',
    build: '0.16.0.2',
    wix: { version: '0.16.0.2' },
    environment: [
      'PRODUCT_NAME=Pairdraw Native',
      'PRODUCT_PROGRAM=pairdraw-native',
      'PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native'
    ]
  }
}

test.each([
  'valid',
  'beta',
  'source',
  'version',
  'digest',
  'no updater key',
  'upstream updater key'
])('shared frontend validation: %s', async (scenario) => {
  const root = await mkdtemp(join(tmpdir(), 'release-frontend-'))
  const version = scenario === 'beta' ? '0.16.0-beta.2' : '0.15.0'

  try {
    const archive = join(root, 'frontend.tar')
    await writeFile(archive, 'shared frontend fixture')
    await writeFile(
      join(root, 'package.json'),
      JSON.stringify({
        name: 'pairdraw',
        version: scenario === 'version' ? '0.14.0' : version
      })
    )

    const sourceCommit = 'a'.repeat(40)
    const identity = {
      tag: `v${version}`,
      sourceCommit,
      workflowCommit: 'b'.repeat(40),
      runId: '123',
      runAttempt: '1',
      frontendSha256: (await digestFile(archive)).sha256
    }
    const context = {
      identity,
      repository: 'BadryansahBangsawan/pairdraw',
      version,
      paths: desktopReleasePaths(root)
    }
    const commands = releaseCommands(root, async () => ({
      stdout: scenario === 'source' ? 'c'.repeat(40) : sourceCommit,
      stderr: ''
    }))

    if (scenario === 'digest') await writeFile(archive, 'changed archive')

    const exported = join(root, 'github-env')
    const operation = prepareSharedFrontend(context, commands, {
      ...updaterEnvironment(scenario),
      RELEASE_TARGET: 'x86_64-pc-windows-msvc',
      GITHUB_ENV: exported
    })
    const config = join(root, 'release-build-config.json')

    if (scenario === 'valid' || scenario === 'beta') {
      await operation
      const wanted = NATIVE_INPUTS[version]
      expect(JSON.parse(await readFile(config, 'utf8'))).toMatchObject({
        ...wanted.config,
        build: { beforeBuildCommand: null },
        bundle: {
          createUpdaterArtifacts: true,
          externalBin: [wanted.mcp],
          macOS: { signingIdentity: '-', entitlements: null, bundleVersion: wanted.build },
          windows: { bundleVCRuntime: true, ...(wanted.wix && { wix: wanted.wix }) }
        },
        plugins: { updater, 'deep-link': null }
      })
      const plist = await readFile(join(root, 'release-info.plist'), 'utf8')
      expect(plist).toContain(`<string>${version.replace('-beta.2', '')}</string>`)
      expect((await readFile(exported, 'utf8')).trimEnd().split('\n')).toEqual(wanted.environment)
    } else {
      await expect(operation).rejects.toThrow()
      expect(await Bun.file(config).exists()).toBe(false)
      expect(await Bun.file(exported).exists()).toBe(false)
    }
  } finally {
    await rm(root, { recursive: true, force: true })
  }
})
