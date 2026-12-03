import { describe, expect, mock, test, type Mock } from 'bun:test'

import { ref, type Ref } from 'vue'

import type { AgentInstallOptions } from '@/app/ai/agents/host/types'
import type { Companion } from '@/app/ai/agents/setup/companions'
import type { AgentLookup } from '@/app/ai/agents/setup/native'
import {
  COMPANION_UPDATE_MAX_ATTEMPTS,
  COMPANION_UPDATE_RETRY_INTERVAL_MS,
  createCompanionUpdate,
  decodeCompanionUpdateProgress,
  encodeCompanionUpdateProgress,
  type CompanionUpdateProgress
} from '@/app/ai/agents/setup/update'
import { createDeferred } from '@/app/runtime/deferred'

const APP = '0.19.0'

/** What the computer reports: each companion's program, its package's version, and the tools. */
function computer(
  installed: { program: string; path: string; packageName?: string; version?: string | null }[],
  extra: Partial<AgentLookup> = {}
): AgentLookup {
  return {
    searchPath: '/test/bin',
    executables: Object.fromEntries(installed.map(({ program, path }) => [program, path])),
    versions: Object.fromEntries(
      installed.flatMap(({ packageName, version = null }) =>
        packageName ? [[packageName, version]] : []
      )
    ),
    ...extra
  }
}

const npm = { program: 'npm', path: '/usr/local/bin/npm' }
const bun = { program: 'bun', path: '/home/me/.bun/bin/bun' }
const mcp = (version: string | null, path = '/usr/local/bin/pairdraw-mcp-http') => ({
  program: 'pairdraw-mcp-http',
  path,
  packageName: '@pairdraw/mcp',
  version
})
const cli = (version: string | null, path = '/usr/local/bin/pairdraw') => ({
  program: 'pairdraw',
  path,
  packageName: '@pairdraw/cli',
  version
})
const harness = (version: string | null, path = '/usr/local/bin/pairdraw-harness') => ({
  program: 'pairdraw-harness',
  path,
  packageName: '@pairdraw/harness',
  version
})

type Install = { companion: string; manager: string }

type InstallTarget = { kind: 'adapter' } | { kind: 'companion'; companion: Companion }

interface ComputerHost {
  installs: Install[]
  detect: Mock<() => Promise<AgentLookup>>
  install: Mock<(target: InstallTarget, options: AgentInstallOptions) => Promise<void>>
}

/**
 * A computer whose installs set the companion to the app's version, unless told to fail: each
 * entry in `failures` is the number of installs of that companion to reject.
 */
function host(before: AgentLookup, { failures = {} as Record<string, number> } = {}): ComputerHost {
  let current = structuredClone(before)
  const remaining = { ...failures }
  const installs: Install[] = []
  const packages: Record<string, string> = {
    mcp: '@pairdraw/mcp',
    cli: '@pairdraw/cli',
    harness: '@pairdraw/harness'
  }
  return {
    installs,
    detect: mock(async () => structuredClone(current)),
    install: mock(async (target: InstallTarget, { manager }: AgentInstallOptions) => {
      if (target.kind !== 'companion') throw new Error('Only companions update.')
      installs.push({ companion: target.companion, manager })
      if ((remaining[target.companion] ?? 0) > 0) {
        remaining[target.companion] -= 1
        throw new Error('npm failed')
      }
      current = {
        ...current,
        versions: { ...current.versions, [packages[target.companion]]: APP }
      }
    })
  }
}

function update(
  computerHost: ComputerHost,
  {
    progress = ref<CompanionUpdateProgress | null>(null),
    now = () => 1_000_000,
    enabled = true,
    restartBridge = async () => undefined
  }: {
    progress?: Ref<CompanionUpdateProgress | null>
    now?: () => number
    enabled?: boolean
    restartBridge?: () => Promise<void>
  } = {}
) {
  return createCompanionUpdate(computerHost, {
    enabled,
    appVersion: APP,
    progress,
    now,
    refresh: async () => undefined,
    restartBridge
  })
}

describe('companion update', () => {
  test('updates each installed companion that differs from the app with the manager that installed it', async () => {
    const computerHost = host(
      computer([npm, bun, mcp('0.18.0'), cli('0.18.0', '/home/me/.bun/bin/pairdraw'), harness(APP)])
    )
    const companions = update(computerHost)
    await companions.run()
    expect(computerHost.installs).toEqual([
      { companion: 'mcp', manager: 'npm' },
      { companion: 'cli', manager: 'bun' }
    ])
    expect(companions.state.value).toBe('updated')
  })

  test('never installs a companion that is not installed', async () => {
    // On Linux the desktop app's own program is also `pairdraw`; it has no CLI package.
    const computerHost = host(computer([npm, { program: 'pairdraw', path: '/usr/bin/pairdraw' }]))
    const companions = update(computerHost)
    await companions.run()
    expect(computerHost.installs).toEqual([])
    expect(companions.state.value).toBe('idle')
  })

  test('updates a server too old to report its version', async () => {
    const computerHost = host(computer([npm, mcp(null)]))
    await update(computerHost).run()
    expect(computerHost.installs).toEqual([{ companion: 'mcp', manager: 'npm' }])
  })

  test('leaves to guided setup what needs administrator rights or a missing manager', async () => {
    const computerHost = host(
      computer([npm, mcp('0.18.0'), cli('0.18.0', '/home/me/.bun/bin/pairdraw')], {
        npmGlobalWritable: false
      })
    )
    const companions = update(computerHost)
    await companions.run()
    expect(computerHost.installs).toEqual([])
    expect(companions.state.value).toBe('idle')
  })

  test('retries a failed update on the next launch and marks the version once it succeeds', async () => {
    const progress = ref<CompanionUpdateProgress | null>(null)
    const computerHost = host(computer([npm, mcp('0.18.0')]), { failures: { mcp: 1 } })
    const companions = update(computerHost, { progress })
    await companions.run()
    expect(companions.state.value).toBe('failed')
    expect(companions.error.value).toContain('npm failed')
    expect(progress.value).toMatchObject({ version: APP, attempts: 1, succeeded: false })
    await companions.run()
    expect(computerHost.installs).toHaveLength(2)
    expect(progress.value).toMatchObject({ version: APP, attempts: 2, succeeded: true })
    expect(companions.state.value).toBe('updated')
    expect(companions.error.value).toBeNull()
    await companions.run()
    expect(computerHost.installs).toHaveLength(2)
  })

  test('retries only the companion still outdated after a partial update', async () => {
    const computerHost = host(computer([npm, mcp('0.18.0'), cli('0.18.0')]), {
      failures: { cli: 1 }
    })
    const companions = update(computerHost)
    await companions.run()
    expect(companions.state.value).toBe('failed')
    await companions.run()
    expect(computerHost.installs).toEqual([
      { companion: 'mcp', manager: 'npm' },
      { companion: 'cli', manager: 'npm' },
      { companion: 'cli', manager: 'npm' }
    ])
    expect(companions.state.value).toBe('updated')
  })

  test('stops retrying after a bounded number of attempts for one version', async () => {
    const progress = ref<CompanionUpdateProgress | null>(null)
    const computerHost = host(computer([npm, mcp('0.18.0')]), { failures: { mcp: 99 } })
    const companions = update(computerHost, { progress })
    for (let attempt = 0; attempt < COMPANION_UPDATE_MAX_ATTEMPTS + 2; attempt += 1) {
      await companions.run()
    }
    expect(computerHost.installs).toHaveLength(COMPANION_UPDATE_MAX_ATTEMPTS)
    expect(progress.value?.attempts).toBe(COMPANION_UPDATE_MAX_ATTEMPTS)
    expect(companions.state.value).toBe('failed')
  })

  test('a check waits out the retry interval while a launch tries at once', async () => {
    let now = 1_000
    const computerHost = host(computer([npm, mcp('0.18.0')]), { failures: { mcp: 99 } })
    const companions = update(computerHost, {
      progress: ref<CompanionUpdateProgress | null>(null),
      now: () => now
    })
    await companions.run()
    await companions.run({ reason: 'check' })
    now += COMPANION_UPDATE_RETRY_INTERVAL_MS - 1
    await companions.run({ reason: 'check' })
    expect(computerHost.installs).toHaveLength(1)
    now += 1
    await companions.run({ reason: 'check' })
    expect(computerHost.installs).toHaveLength(2)
    await companions.run()
    expect(computerHost.installs).toHaveLength(3)
  })

  test('shows the failure a previous launch recorded before it tries again', () => {
    const companions = update(host(computer([npm, mcp('0.18.0')])), {
      progress: ref<CompanionUpdateProgress | null>({
        version: APP,
        attempts: 1,
        lastAttemptAt: 0,
        succeeded: false
      })
    })
    expect(companions.state.value).toBe('failed')
  })

  test('fails when the old copy still answers after the install', async () => {
    const computerHost = host(computer([npm, mcp('0.18.0')]))
    computerHost.install.mockImplementation(async () => undefined)
    const companions = update(computerHost)
    await companions.run()
    expect(companions.state.value).toBe('failed')
  })

  test('restarts the MCP server only when it was updated, after setup looks again', async () => {
    const calls: string[] = []
    const run = (lookup: AgentLookup) =>
      createCompanionUpdate(host(lookup), {
        enabled: true,
        appVersion: APP,
        progress: ref<CompanionUpdateProgress | null>(null),
        now: () => 1_000_000,
        refresh: async () => {
          calls.push('refresh')
        },
        restartBridge: async () => {
          calls.push('restart')
        }
      }).run()
    await run(computer([npm, cli('0.18.0')]))
    expect(calls).toEqual(['refresh'])
    calls.length = 0
    await run(computer([npm, mcp('0.18.0')]))
    expect(calls).toEqual(['refresh', 'restart'])
  })

  test('reports the update while it runs and settles once it finishes', async () => {
    const computerHost = host(computer([npm, mcp('0.18.0')]))
    const started = createDeferred<undefined>()
    const finish = createDeferred<undefined>()
    const install = computerHost.install.getMockImplementation()
    computerHost.install.mockImplementation(async (...args) => {
      started.resolve(undefined)
      await finish.promise
      return install?.(...args)
    })
    const companions = update(computerHost)
    const running = companions.run()
    let settled = false
    void companions.settled().then(() => {
      settled = true
      return undefined
    })
    await started.promise
    expect(companions.state.value).toBe('updating')
    expect(settled).toBe(false)
    // A chat checking while it runs waits for the same update instead of reading the old version.
    let checked = false
    const check = companions.run({ reason: 'check' })
    void check.then(() => {
      checked = true
      return undefined
    })
    await Promise.resolve()
    expect(checked).toBe(false)
    finish.resolve(undefined)
    await Promise.all([running, check])
    await companions.settled()
    expect(settled).toBe(true)
    expect(companions.state.value).toBe('updated')
  })

  test('does nothing where companions cannot be installed', async () => {
    const computerHost = host(computer([npm, mcp('0.18.0')]))
    const progress = ref<CompanionUpdateProgress | null>(null)
    await update(computerHost, { enabled: false, progress }).run()
    expect(computerHost.detect).not.toHaveBeenCalled()
    expect(progress.value).toBeNull()
  })

  test('does not restart the bridge when the MCP install failed', async () => {
    const computerHost = host(computer([npm, mcp('0.18.0')]), { failures: { mcp: 1 } })
    const restarts: number[] = []
    const companions = update(computerHost, {
      restartBridge: async () => {
        restarts.push(1)
      }
    })
    await companions.run()
    expect(restarts).toEqual([])
    expect(companions.state.value).toBe('failed')
  })

  test('reports a restart that throws as a failed run and retries it', async () => {
    let restartFails = true
    const progress = ref<CompanionUpdateProgress | null>(null)
    const computerHost = host(computer([npm, mcp('0.18.0')]))
    const companions = update(computerHost, {
      progress,
      restartBridge: async () => {
        if (restartFails) throw new Error('pairdraw-mcp-http --stop failed')
      }
    })
    await companions.run()
    expect(companions.state.value).toBe('failed')
    expect(companions.error.value).toContain('--stop failed')
    expect(progress.value).toMatchObject({ version: APP, succeeded: false })
    // Nothing is left to install, but the failed restart is tried again for this version.
    restartFails = false
    await companions.run()
    expect(progress.value).toMatchObject({ version: APP, succeeded: true })
    expect(companions.state.value).toBe('updated')
    expect(companions.error.value).toBeNull()
  })

  test('pauses between checks after a failed owed restart', async () => {
    let now = 1_000_000
    const progress = ref<CompanionUpdateProgress | null>({
      version: APP,
      attempts: 1,
      lastAttemptAt: now - COMPANION_UPDATE_RETRY_INTERVAL_MS,
      succeeded: false
    })
    let restarts = 0
    const computerHost = host(computer([npm, mcp(APP)]))
    const companions = update(computerHost, {
      progress,
      now: () => now,
      restartBridge: async () => {
        restarts += 1
        throw new Error('stop failed')
      }
    })
    await companions.run({ reason: 'check' })
    expect(restarts).toBe(1)
    // The failed retry records its own time, so checks inside the pause wait instead of retrying.
    expect(progress.value).toMatchObject({ attempts: 2, lastAttemptAt: now, succeeded: false })
    now += COMPANION_UPDATE_RETRY_INTERVAL_MS - 1
    await companions.run({ reason: 'check' })
    await companions.run({ reason: 'check' })
    expect(restarts).toBe(1)
    now += 1
    await companions.run({ reason: 'check' })
    expect(restarts).toBe(2)
  })
})

describe('companion update progress', () => {
  test('survives a round trip through storage', () => {
    const progress = {
      version: '0.22.0',
      attempts: 2,
      lastAttemptAt: 1_700_000_000_000,
      succeeded: false
    }
    expect(decodeCompanionUpdateProgress(encodeCompanionUpdateProgress(progress))).toEqual(progress)
    expect(
      decodeCompanionUpdateProgress(encodeCompanionUpdateProgress({ ...progress, succeeded: true }))
    ).toEqual({ ...progress, succeeded: true })
  })

  test('ignores a value it cannot read', () => {
    expect(decodeCompanionUpdateProgress(null)).toBeNull()
    expect(decodeCompanionUpdateProgress('')).toBeNull()
    expect(decodeCompanionUpdateProgress('garbage')).toBeNull()
    expect(decodeCompanionUpdateProgress('v1:0.22.0:many:1:0')).toBeNull()
    expect(decodeCompanionUpdateProgress('v1:0.22.0:1:1:yes')).toBeNull()
  })
})
