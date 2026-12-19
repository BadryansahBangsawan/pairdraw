/**
 * Parity driver for the pure TS logic of desktop services (lane U5C, milestone 4).
 *
 * One async entry `runDesktopServicesScript(script)` takes a JSON script and returns a JSON
 * result. Each op calls the TS function at `003ed1ce49` (or drives its controller with fake
 * timers and an in-memory store); `rust/desktop-services-rs/src/port.rs` implements the same
 * script on `rust/shared/desktop-services`.
 */
import { ref } from 'vue'

import { createAutosave } from '../../../src/app/document/autosave/create'
import { confirmDocumentClose, type CloseChoice, type CloseResult } from '../../../src/app/document/close/controller'
import { confirmAllDocuments } from '../../../src/app/document/close/all'
import type { ReviewUnsavedChoice } from '../../../src/app/document/close/native'
import { saveFormatForPath, directSaveFormatForSource } from '../../../src/app/document/io/save/format'
import { watchEventAction } from '../../../src/app/document/io/watch/targets'
import {
  FILE_BACKUP_UNCLAIMED_MS,
  findFileBackups,
  listedAtStartup,
  removeFileBackups,
  takeFileBackup
} from '../../../src/app/document/recovery/backups'
import { recoverySnapshotMeta } from '../../../src/app/document/recovery/meta'
import type { RecoverySnapshotMeta, RecoveryStore } from '../../../src/app/document/recovery/types'
import {
  parseDocumentWriteError,
  reportSaveFailure,
  type SaveFailure
} from '../../../src/app/document/save-failure'
import {
  fileIdentitiesMatch,
  hasFileIdentity,
  storedIdentityMatchesFile
} from '../../../src/app/tabs/open/identity'

type JsonObject = Record<string, unknown>

function identityFromJson(value: unknown): { handle: { name: string } | null; path: string | null } {
  const object = (value ?? {}) as JsonObject
  const handleName = object.handleName
  return {
    handle: typeof handleName === 'string' ? { name: handleName } : null,
    path: typeof object.path === 'string' ? object.path : null
  }
}

function errorFromJson(value: unknown): unknown {
  const object = (value ?? {}) as JsonObject
  if ('structured' in object) return object.structured
  if ('domException' in object) {
    const dom = (object.domException ?? {}) as JsonObject
    return new DOMException(String(dom.message ?? ''), String(dom.name ?? 'Error'))
  }
  if ('message' in object) return new Error(String(object.message))
  if ('value' in object) return object.value
  return object
}

function metaListFromJson(value: unknown): RecoverySnapshotMeta[] {
  return Array.isArray(value) ? (value as RecoverySnapshotMeta[]) : []
}

function fakeStore(entries: RecoverySnapshotMeta[]): {
  store: RecoveryStore
  remaining: () => RecoverySnapshotMeta[]
} {
  let current = [...entries]
  const store: RecoveryStore = {
    async list() {
      return current.map((meta) => structuredClone(meta))
    },
    async read(id: string) {
      const meta = current.find((candidate) => candidate.id === id)
      return meta ? { ...structuredClone(meta), figBytes: new Uint8Array(0) } : null
    },
    async write() {
      throw new Error('not used by the driver')
    },
    async remove(id: string) {
      current = current.filter((meta) => meta.id !== id)
    },
    async clear() {
      current = []
    }
  }
  return { store, remaining: () => current }
}

type AutosaveStep = {
  kind: string
  version?: number
  ms?: number
  autosaveEnabled?: boolean
  writable?: boolean
  saveFailure?: SaveFailure | null
  savedVersion?: number
  result?: 'ok' | 'fail' | 'skip'
  latestVersion?: number
}

async function runAutosave(script: JsonObject): Promise<unknown> {
  const config = (script.config ?? {}) as JsonObject
  const steps = (Array.isArray(script.steps) ? script.steps : []) as AutosaveStep[]
  const savedVersion = config.savedVersion as number | undefined
  const initialVersion = (config.initialVersion as number | undefined) ?? savedVersion ?? 0

  let now = 1_700_000_000_000
  let nextTimerId = 1
  const timers: { id: number; at: number; fn: () => void }[] = []
  const realSetTimeout = globalThis.setTimeout
  const realClearTimeout = globalThis.clearTimeout
  const realNow = Date.now
  ;(globalThis as { setTimeout: typeof setTimeout }).setTimeout = ((fn: () => void, ms?: number) => {
    const id = nextTimerId++
    timers.push({ id, at: now + (ms ?? 0), fn })
    return id as unknown as ReturnType<typeof setTimeout>
  }) as typeof setTimeout
  ;(globalThis as { clearTimeout: typeof clearTimeout }).clearTimeout = ((id: number) => {
    const index = timers.findIndex((timer) => timer.id === id)
    if (index >= 0) timers.splice(index, 1)
  }) as typeof clearTimeout
  Date.now = () => now

  const flushMicro = async () => {
    for (let i = 0; i < 20; i++) await Promise.resolve()
  }
  const advance = async (ms: number) => {
    const target = now + ms
    for (;;) {
      timers.sort((a, b) => a.at - b.at)
      const timer = timers[0]
      if (!timer || timer.at > target) break
      timers.shift()
      now = timer.at
      timer.fn()
      await flushMicro()
    }
    now = target
    await flushMicro()
  }

  const revision = ref(initialVersion)
  let saved = savedVersion ?? 0
  let enabled = config.autosaveEnabled !== false
  let writable = config.writable !== false
  let failure: SaveFailure | null = null
  const saves: number[] = []
  const pending: { version: number; resolve: (ok: boolean) => void }[] = []

  const state = {
    get autosaveEnabled() {
      return enabled
    },
    set autosaveEnabled(value: boolean) {
      enabled = value
    },
    documentName: 'Document',
    get saveFailure() {
      return failure
    },
    set saveFailure(value: SaveFailure | null) {
      failure = value
    }
  }

  const autosave = createAutosave({
    state,
    version: () => revision.value,
    getSavedVersion: () => saved,
    hasWritableSource: () => writable,
    saveCurrentDocument: async (version: number) => {
      saves.push(version)
      await new Promise<void>((resolve, reject) => {
        pending.push({
          version,
          resolve: (ok) => (ok ? resolve() : reject({ code: 'disk_full', message: 'disk full' }))
        })
      })
    }
  })

  try {
    for (const step of steps) {
      if (step.kind === 'change') {
        revision.value = step.version ?? 0
        await flushMicro()
      } else if (step.kind === 'advance') {
        await advance(step.ms ?? 0)
      } else if (step.kind === 'set') {
        if (step.autosaveEnabled !== undefined) enabled = step.autosaveEnabled
        if (step.writable !== undefined) writable = step.writable
        if (step.saveFailure !== undefined) failure = step.saveFailure
        if (step.savedVersion !== undefined) saved = step.savedVersion
        await flushMicro()
      } else if (step.kind === 'requestSave') {
        // The watch callback and the finally loop both report a failed save the same way.
        void autosave.requestSave(step.version ?? revision.value).catch((error) => {
          reportSaveFailure(state, error)
        })
        await flushMicro()
      } else if (step.kind === 'flush') {
        void autosave.flush()
        await flushMicro()
      } else if (step.kind === 'save') {
        const next = pending.shift()
        if (next) {
          if (step.result === 'fail') {
            next.resolve(false)
          } else if (step.result === 'skip') {
            next.resolve(true)
          } else {
            saved = step.latestVersion ?? Math.max(next.version, revision.value)
            failure = null
            next.resolve(true)
          }
          // A real write clears the failure in writeFile; the skip path leaves it as set.
          await flushMicro()
        }
      } else if (step.kind === 'dispose') {
        autosave.disposeAutosave()
        await flushMicro()
      }
    }
  } finally {
    autosave.disposeAutosave()
    Date.now = realNow
    ;(globalThis as { setTimeout: typeof setTimeout }).setTimeout = realSetTimeout
    ;(globalThis as { clearTimeout: typeof clearTimeout }).clearTimeout = realClearTimeout
  }

  return {
    saves,
    savedVersion: saved,
    saveFailure: failure,
    autosaveEnabled: enabled,
    pending: pending.length
  }
}

async function runConfirmAllDocuments(script: JsonObject): Promise<unknown> {
  type DocJson = { id: number; documentName: string; dirty: boolean }
  const initial = (Array.isArray(script.documents) ? script.documents : []) as DocJson[]
  let current = initial.map((doc) => ({ ...doc }))
  const confirmChoices = (Array.isArray(script.confirm) ? script.confirm : []) as string[]
  let confirmIndex = 0
  const reviewChoice = (script.review as string | undefined) ?? 'cancel'
  const mutate = (script.mutate ?? null) as { at: string; to: DocJson[] } | null
  const actions: [string, number][] = []

  const makeDocument = (snapshot: { id: number; documentName: string; dirty: boolean }) => ({
    state: { documentName: snapshot.documentName },
    hasUnsavedChanges: () => {
      const live = current.find((doc) => doc.id === snapshot.id)
      return live ? live.dirty : snapshot.dirty
    },
    saveFigFile: async () => true,
    persistRecoveryNow: async () => {
      actions.push(['persist', snapshot.id])
    },
    discardRecovery: async () => {
      actions.push(['discard', snapshot.id])
    }
  })

  // The objects the initial call sees must stay the same objects `discarded` keys by identity.
  const documents = initial.map((doc) => makeDocument(doc))
  const byId = new Map(documents.map((doc, index) => [initial[index].id, doc]))

  const agree = await confirmAllDocuments(
    () => current.map((doc) => byId.get(doc.id) ?? makeDocument(doc)),
    async (document: { hasUnsavedChanges: () => boolean }) => {
      const choice = confirmChoices[confirmIndex++] ?? 'cancel'
      if (mutate && mutate.at === 'confirm') {
        current = mutate.to.map((doc) => ({ ...doc }))
      }
      const snapshot = initial.find((doc) => byId.get(doc.id) === document)
      if (!snapshot) return 'cancel' as CloseResult
      const live = current.find((doc) => doc.id === snapshot.id)
      if (choice === 'cancel') return 'cancel' as CloseResult
      if (choice === 'discard') return 'discard' as CloseResult
      if (choice === 'save-fail') return 'cancel' as CloseResult
      if (live) live.dirty = false
      else if (current.some((doc) => doc.id === snapshot.id) === false) {
        // The document is still in the initial set; mark it clean in a shadow map.
      }
      return 'saved' as CloseResult
    },
    async (count: number) => {
      void count
      if (mutate && mutate.at === 'review') {
        current = mutate.to.map((doc) => ({ ...doc }))
      }
      return reviewChoice as ReviewUnsavedChoice
    }
  )

  void documents
  return { outcome: agree ? 'close' : 'cancel', actions }
}

async function runScript(script: JsonObject): Promise<unknown> {
  const op = script.op
  switch (op) {
    case 'watchEventAction':
      return watchEventAction(script.type)
    case 'hasFileIdentity': {
      const identity = identityFromJson(script.identity)
      return hasFileIdentity(identity)
    }
    case 'storedIdentityMatchesFile': {
      const stored = {
        handleName:
          typeof (script.stored as JsonObject)?.handleName === 'string'
            ? ((script.stored as JsonObject).handleName as string)
            : null,
        path:
          typeof (script.stored as JsonObject)?.path === 'string'
            ? ((script.stored as JsonObject).path as string)
            : null
      }
      return storedIdentityMatchesFile(stored, identityFromJson(script.identity))
    }
    case 'listedAtStartup': {
      const snapshot = script.snapshot as RecoverySnapshotMeta
      return listedAtStartup(snapshot, script.now as number)
    }
    case 'unclaimedMs':
      return FILE_BACKUP_UNCLAIMED_MS
    case 'recoverySnapshotMeta': {
      const input = (script.input ?? {}) as JsonObject
      const source = input.source as JsonObject | null | undefined
      const figBytes = new Uint8Array((input.byteLength as number | undefined) ?? 0)
      return recoverySnapshotMeta({
        id: input.id as string,
        documentName: input.documentName as string,
        figBytes,
        source: source
          ? ('handleName' in source
              ? (source as never)
              : {
                  handle: null,
                  path: (source.path as string | null) ?? null
                })
          : source === null
            ? null
            : undefined
      })
    }
    case 'parseDocumentWriteError': {
      const error = errorFromJson(script.error)
      const parsed = parseDocumentWriteError(error)
      return parsed ? { name: parsed.name, code: parsed.code, message: parsed.message } : null
    }
    case 'reportSaveFailure': {
      const state: { saveFailure?: SaveFailure | null } = {}
      const failure = reportSaveFailure(state, errorFromJson(script.error))
      return { failure, state }
    }
    case 'saveFormatForPath': {
      const fallback = (script.fallback as 'fig' | 'pen' | undefined) ?? 'fig'
      return saveFormatForPath(script.path as string, fallback)
    }
    case 'directSaveFormatForSource':
      return directSaveFormatForSource(script.name as string, script.sourceFormat as string)
    case 'fileIdentitiesMatch': {
      const first = identityFromJson(script.first)
      const second = identityFromJson(script.second)
      const rows = (script.stat ?? undefined) as { path: string; dev: number | null; ino: number | null }[] | undefined
      const stat = rows
        ? async (path: string) => {
            const row = rows.find((candidate) => candidate.path === path)
            if (!row) throw new Error('stat failed')
            return { dev: row.dev, ino: row.ino }
          }
        : null
      return fileIdentitiesMatch(first, second, { stat })
    }
    case 'findFileBackups': {
      const { store } = fakeStore(metaListFromJson(script.entries))
      return findFileBackups(identityFromJson(script.identity), store)
    }
    case 'removeFileBackups': {
      const { store, remaining } = fakeStore(metaListFromJson(script.entries))
      const except = typeof script.except === 'string' ? script.except : undefined
      await removeFileBackups(identityFromJson(script.identity), { except, store })
      return { remaining: remaining() }
    }
    case 'takeFileBackup': {
      const { store, remaining } = fakeStore(metaListFromJson(script.entries))
      const modifiedAt = typeof script.modifiedAt === 'number' ? script.modifiedAt : undefined
      const backup = await takeFileBackup(identityFromJson(script.identity), {
        modifiedAt,
        store
      })
      return { backup, remaining: remaining() }
    }
    case 'confirmDocumentClose': {
      let dirty = Boolean(script.hasUnsaved)
      const result: CloseResult = await confirmDocumentClose(
        {
          hasUnsavedChanges: () => dirty,
          saveFigFile: async () => {
            dirty = script.hasUnsavedAfterSave === undefined ? false : Boolean(script.hasUnsavedAfterSave)
            return Boolean(script.saved)
          }
        },
        async () => script.choice as CloseChoice
      )
      return result
    }
    case 'confirmAllDocuments':
      return runConfirmAllDocuments(script)
    case 'autosave':
      return runAutosave(script)
    default:
      return { error: 'unknown op' }
  }
}

export async function runDesktopServicesScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    const out = JSON.stringify(await runScript(parsed as JsonObject))
    return out === undefined ? 'null' : out
  } catch (error) {
    return JSON.stringify({ error: error instanceof Error ? error.message : String(error) })
  }
}
