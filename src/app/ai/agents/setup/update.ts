import { StorageSerializers, useLocalStorage } from '@vueuse/core'
import { computed, readonly, ref, type Ref } from 'vue'

import { IS_TAURI } from '@pairdraw/core/constants'

import { agentHost } from '@/app/ai/agents/host/current'
import type { AgentHost } from '@/app/ai/agents/host/types'
import { HARNESS_EXECUTABLE, HARNESS_PACKAGE } from '@/app/ai/agents/pi/companion'
import { MCP_EXECUTABLE, MCP_PACKAGE_NAME } from '@/app/automation/mcp/failure'
import { appRuntimeConfig } from '@/app/runtime/config'
import { APP_VERSION } from '@/app/runtime/version'

import {
  CLI_EXECUTABLE,
  CLI_PACKAGE,
  companionPackageManager,
  type Companion,
  type PackageManager
} from './companions'
import { agentDiscovery, restartAppMCPServer } from './discovery'
import type { AgentLookup } from './native'

/** Each companion, by the program that shows it is installed and the package it comes from. */
const COMPANIONS: { companion: Companion; executable: string; packageName: string }[] = [
  { companion: 'mcp', executable: MCP_EXECUTABLE, packageName: MCP_PACKAGE_NAME },
  { companion: 'harness', executable: HARNESS_EXECUTABLE, packageName: HARNESS_PACKAGE },
  { companion: 'cli', executable: CLI_EXECUTABLE, packageName: CLI_PACKAGE }
]

/** One installed companion that does not match the app, and whether the app can update it. */
type OutdatedCompanion = { companion: Companion; manager: PackageManager; updatable: boolean }

/**
 * The installed companions whose version is not the app's, each with the package manager that
 * installed it, marked updatable unless that manager is missing or needs administrator rights;
 * those are left to guided setup, which names the command.
 */
function outdatedCompanions(lookup: AgentLookup, appVersion: string): OutdatedCompanion[] {
  return COMPANIONS.flatMap(({ companion, executable, packageName }) => {
    const path = lookup.executables[executable]
    if (!path) return []
    const version = lookup.versions[packageName] ?? null
    // Another program of the same name, such as the Linux desktop app, has no CLI package.
    if (companion === 'cli' && version === null) return []
    if (version === appVersion) return []
    const manager = companionPackageManager(path)
    const updatable =
      Boolean(lookup.executables[manager]) &&
      !(manager === 'npm' && lookup.npmGlobalWritable === false)
    return [{ companion, manager, updatable }]
  })
}

/** Whether an update is running, finished, or failed; idle when there was nothing to update. */
export type CompanionUpdateState = 'idle' | 'updating' | 'updated' | 'failed'

/** What earlier launches did for one app version, kept so a failure is retried but a crash is not. */
export interface CompanionUpdateProgress {
  version: string
  /** Automatic attempts started for this version, including ones that did not finish. */
  attempts: number
  /** When the last attempt started, in milliseconds since the epoch. */
  lastAttemptAt: number
  /** The last attempt brought every outdated companion it tried to the app's version. */
  succeeded: boolean
}

/** Automatic attempts per app version; after these, guided setup updates by hand. */
export const COMPANION_UPDATE_MAX_ATTEMPTS = 5

/** How long a chat or Settings waits before retrying a failed automatic update. */
export const COMPANION_UPDATE_RETRY_INTERVAL_MS = 15 * 60 * 1000

/** Longest package-manager message the alert shows as the reason an update failed. */
const FAILURE_REASON_LIMIT = 300

const PROGRESS_PREFIX = 'v1'

/** A compact storage value: the app version, attempts, the last attempt, and whether it worked. */
export function encodeCompanionUpdateProgress(progress: CompanionUpdateProgress): string {
  return [
    PROGRESS_PREFIX,
    encodeURIComponent(progress.version),
    progress.attempts,
    progress.lastAttemptAt,
    progress.succeeded ? '1' : '0'
  ].join(':')
}

/** Reads what `encodeCompanionUpdateProgress` wrote, or null for a value it cannot recognize. */
export function decodeCompanionUpdateProgress(
  value: string | null
): CompanionUpdateProgress | null {
  if (!value) return null
  const [prefix, version, attempts, lastAttemptAt, succeeded, ...rest] = value.split(':')
  if (prefix !== PROGRESS_PREFIX || rest.length || !version) return null
  const parsedAttempts = Number(attempts)
  const parsedLastAttemptAt = Number(lastAttemptAt)
  if (!Number.isSafeInteger(parsedAttempts) || parsedAttempts < 0) return null
  if (!Number.isSafeInteger(parsedLastAttemptAt) || parsedLastAttemptAt < 0) return null
  if (succeeded !== '0' && succeeded !== '1') return null
  try {
    return {
      version: decodeURIComponent(version),
      attempts: parsedAttempts,
      lastAttemptAt: parsedLastAttemptAt,
      succeeded: succeeded === '1'
    }
  } catch {
    return null
  }
}

function failureReason(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error)
  const trimmed = message.replaceAll(/\s+/g, ' ').trim()
  return (trimmed || 'The package manager failed.').slice(0, FAILURE_REASON_LIMIT)
}

/** Why an update runs: a launch always retries until the cap, a check waits out the interval. */
export interface CompanionUpdateRunOptions {
  reason?: 'launch' | 'check'
}

/**
 * Updates the companions already installed on this computer to the app's version. A failed or
 * partial update is retried on later launches and, after a pause, when a chat or Settings sees a
 * companion out of date; the attempt is recorded before it starts, so a crash counts, and the app
 * stops after a bounded number of attempts per version. A success is recorded for the version, and
 * nothing not already installed is installed; guided setup still updates by hand.
 */
export function createCompanionUpdate(
  host: Pick<AgentHost, 'detect' | 'install'>,
  options: {
    enabled: boolean
    appVersion?: string
    /** What earlier launches did for this app version, kept across launches. */
    progress: Ref<CompanionUpdateProgress | null>
    now?: () => number
    /** Looks the companions up again for the rest of setup. */
    refresh: () => Promise<void>
    /** Restarts the app's MCP server, so the updated one runs. */
    restartBridge: () => Promise<void>
  }
) {
  const appVersion = options.appVersion ?? APP_VERSION
  const now = options.now ?? Date.now
  const state = ref<CompanionUpdateState>(initialState(options.progress.value, appVersion))
  const error = ref<string | null>(null)
  let running: Promise<void> | null = null

  function record(attempts: number, lastAttemptAt: number, succeeded: boolean): void {
    options.progress.value = { version: appVersion, attempts, lastAttemptAt, succeeded }
  }

  function attemptsFor(): number {
    const progress = options.progress.value
    return progress?.version === appVersion ? progress.attempts : 0
  }

  /** Keeps a recorded failure visible, without showing last version's success as this one's. */
  function settleState(): void {
    const progress = options.progress.value
    if (progress?.version !== appVersion || progress.attempts === 0) return
    if (!progress.succeeded) state.value = 'failed'
    else if (state.value === 'failed') state.value = 'updated'
  }

  function retryAllowed(reason: 'launch' | 'check'): boolean {
    const progress = options.progress.value
    if (progress?.version !== appVersion) return true
    if (progress.succeeded) return false
    if (progress.attempts >= COMPANION_UPDATE_MAX_ATTEMPTS) return false
    // A launch is a fresh chance; Settings and chats retry only after the pause.
    return (
      reason === 'launch' || now() - progress.lastAttemptAt >= COMPANION_UPDATE_RETRY_INTERVAL_MS
    )
  }

  /** Finishes a run with nothing to install; an earlier failed restart is retried first. */
  async function settleWithoutUpdates(
    lookup: AgentLookup,
    outdated: OutdatedCompanion[]
  ): Promise<void> {
    if (outdated.length) {
      settleState()
      return
    }
    const previous = options.progress.value
    // The version is installed; an earlier attempt that failed to restart the server is still
    // owed, and a launch (or a due check) tries it again before marking success.
    if (
      previous?.version === appVersion &&
      !previous.succeeded &&
      lookup.executables[MCP_EXECUTABLE]
    ) {
      try {
        await options.restartBridge()
      } catch (caught) {
        state.value = 'failed'
        error.value = failureReason(caught)
        // The retry itself is the attempt: recording the previous time would let every later
        // check retry at once instead of waiting out the pause.
        record(attemptsFor() + 1, now(), false)
        return
      }
    }
    // Nothing is behind: the version is settled, so later launches need not look again.
    record(0, now(), true)
    error.value = null
    if (state.value === 'failed') state.value = 'updated'
  }

  /** Restarts the server after a successful install; returns why it failed, if it did. */
  async function restartIfInstalled(
    updates: OutdatedCompanion[],
    failed: Set<Companion>
  ): Promise<string | null> {
    if (!updates.some(({ companion }) => companion === 'mcp') || failed.has('mcp')) return null
    try {
      await options.restartBridge()
      return null
    } catch (caught) {
      return failureReason(caught)
    }
  }

  async function update(): Promise<void> {
    const lookup = await host.detect().catch(() => null)
    if (!lookup) {
      state.value = 'failed'
      error.value = 'Could not check the installed companions.'
      return
    }
    const outdated = outdatedCompanions(lookup, appVersion)
    const updates = outdated.filter((entry) => entry.updatable)
    if (!updates.length) {
      await settleWithoutUpdates(lookup, outdated)
      return
    }
    const attempts = attemptsFor() + 1
    const startedAt = now()
    // Recorded before the first install, so an attempt that crashes the app still counts.
    record(attempts, startedAt, false)
    state.value = 'updating'
    error.value = null
    let failure: string | null = null
    const failed = new Set<Companion>()
    for (const { companion, manager } of updates) {
      try {
        await host.install(
          { kind: 'companion', companion },
          { searchPath: lookup.searchPath, manager }
        )
      } catch (caught) {
        failed.add(companion)
        failure ??= failureReason(caught)
      }
    }
    // Another copy earlier on the search path would still answer with its old version.
    const after = await host.detect().catch(() => null)
    const remaining = after ? outdatedCompanions(after, appVersion) : outdated
    const attempted = new Set(updates.map(({ companion }) => companion))
    for (const left of remaining) {
      if (attempted.has(left.companion)) failed.add(left.companion)
    }
    if (remaining.some((left) => attempted.has(left.companion))) {
      failure ??= 'The installed version did not change.'
    }
    await options.refresh().catch(() => undefined)
    // A restart of an install that failed would leave the old server answering; the update is
    // reported as failed, and the next run installs it before restarting.
    const restartFailure = await restartIfInstalled(updates, failed)
    if (restartFailure) failure ??= restartFailure
    if (failure) {
      state.value = 'failed'
      error.value = failure
      return
    }
    record(attempts, startedAt, true)
    state.value = 'updated'
  }

  return {
    state: readonly(state),
    /** Why the last automatic update failed, when this session knows; null otherwise. */
    error: readonly(error),
    /**
     * Updates outdated companions unless this app version already succeeded or used its
     * attempts, and unless a check is inside the retry pause.
     */
    run({ reason = 'launch' }: CompanionUpdateRunOptions = {}): Promise<void> {
      if (!options.enabled) return Promise.resolve()
      // A running update already covers any reason to run; a check must wait for it, not race it.
      if (running) return running
      if (!retryAllowed(reason)) {
        settleState()
        return Promise.resolve()
      }
      running = update().finally(() => {
        running = null
      })
      return running
    },
    /** Resolves once a running update finished, at once when none is running. */
    settled(): Promise<void> {
      return running ?? Promise.resolve()
    }
  }
}

function initialState(
  progress: CompanionUpdateProgress | null,
  appVersion: string
): CompanionUpdateState {
  if (progress?.version === appVersion && progress.attempts > 0 && !progress.succeeded) {
    return 'failed'
  }
  return 'idle'
}

/**
 * The desktop app's companion update, which the workspace starts once the MCP server started.
 * Development, native-test, and test runs leave the person's global packages alone.
 */
export const companionUpdate = createCompanionUpdate(agentHost(), {
  enabled:
    IS_TAURI &&
    !import.meta.env.DEV &&
    import.meta.env.MODE !== 'native-test' &&
    !appRuntimeConfig.test,
  progress: progressStore(),
  refresh: () => agentDiscovery.refresh(true),
  restartBridge: restartAppMCPServer
})

/** The attempts earlier launches made, kept in local storage on the desktop. */
function progressStore(): Ref<CompanionUpdateProgress | null> {
  if (!IS_TAURI) return ref<CompanionUpdateProgress | null>(null)
  const stored = useLocalStorage<string | null>('pairdraw:companions-update', null, {
    serializer: StorageSerializers.string,
    writeDefaults: false
  })
  return computed({
    get: () => decodeCompanionUpdateProgress(stored.value),
    set: (progress) => {
      stored.value = progress ? encodeCompanionUpdateProgress(progress) : null
    }
  })
}
