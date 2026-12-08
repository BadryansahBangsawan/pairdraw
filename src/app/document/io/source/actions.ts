import { createEventHook } from '@vueuse/core'

import type { Editor, EditorState } from '@pairdraw/core'
import {
  BUILTIN_IO_FORMATS,
  IORegistry,
  type ExportResult,
  type WriteDocumentWarning
} from '@pairdraw/core/io'
import { exportFigFile } from '@pairdraw/core/io/formats/fig'

import { createAutosave } from '@/app/document/autosave'
import { createDocumentDraft, draftsAvailable } from '@/app/document/drafts'
import { createDocumentChanges } from '@/app/document/io/changes'
import {
  documentFileName,
  documentNameFromFigPath,
  downloadNameFromPath,
  figDownloadName
} from '@/app/document/io/names'
import { createSaveActions } from '@/app/document/io/save/actions'
import {
  directSaveFormatForSource,
  saveFormatForPath,
  type SaveFormat
} from '@/app/document/io/save/format'
import { createExportGate } from '@/app/document/io/source/export-gate'
import { createDocumentSourceState } from '@/app/document/io/source/state'
import type { DocumentSourceAccess } from '@/app/document/io/types'
import { reportWriteWarnings } from '@/app/document/io/write/warnings'
import { createDocumentRecovery } from '@/app/document/recovery'
import { removeFileBackups } from '@/app/document/recovery/backups'
import { recoveryEnabled } from '@/app/document/recovery/preferences'
import { reportSaveFailure, type SaveFailure } from '@/app/document/save-failure'
import { notificationMessages } from '@/app/i18n/notifications'
import { storageLocationOf } from '@/app/integrations/storage/location'
import type { StorageDocumentBinding, StorageLocation } from '@/app/integrations/storage/types'
import { forgetRecentFile, rememberRecentFile } from '@/app/recent-files'
import { appPreferences } from '@/app/settings/preferences/store'
import { toast } from '@/app/shell/ui'
import { createCanvasId } from '@/app/storage/id'
import { isTauri } from '@/app/tauri/env'

const penIO = new IORegistry(BUILTIN_IO_FORMATS)

type DocumentSourceState = EditorState & {
  documentName: string
  autosaveEnabled: boolean
  saveFailure: SaveFailure | null
}

export { createDocumentSourceState }

type DocumentSourceOptions = DocumentSourceAccess & {
  editor: Editor
  state: DocumentSourceState
  stopWatchingFile: () => void
  startWatchingFile: () => Promise<void>
  /** Whether the file changed on disk and the person has not chosen what to keep yet. */
  isDiskChangePending?: () => boolean
  /** Raises the existing disk-change flow when autosave detects an external edit before writing. */
  onDiskChange?: () => void
  getRenderer: () => Editor['renderer']
}

type FileFingerprint = { mtimeMs: number; size: number }

async function readFileFingerprint(
  path: string | null,
  handle: FileSystemFileHandle | null
): Promise<FileFingerprint | null> {
  try {
    if (path && isTauri()) {
      const { stat } = await import('@tauri-apps/plugin-fs')
      const info = await stat(path)
      return info.mtime ? { mtimeMs: info.mtime.getTime(), size: info.size } : null
    }
    if (handle) {
      const file = await handle.getFile()
      return { mtimeMs: file.lastModified, size: file.size }
    }
  } catch {
    return null
  }
  return null
}

export function createDocumentSourceActions({
  editor,
  state,
  stopWatchingFile,
  startWatchingFile,
  getFileHandle,
  setFileHandle,
  getFilePath,
  setFilePath,
  getDownloadName,
  setDownloadName,
  getStorageBinding,
  setStorageBinding,
  hasWritableSource,
  setSourceIdentity,
  getSavedVersion,
  setSavedVersion,
  setLastWriteTime,
  isDiskChangePending = () => false,
  onDiskChange,
  getRenderer
}: DocumentSourceOptions) {
  const changes = createDocumentChanges(editor)
  let lastDiskFingerprint: FileFingerprint | null = null
  let fingerprintGeneration = 0

  async function refreshDiskFingerprint(): Promise<void> {
    const generation = ++fingerprintGeneration
    const next = await readFileFingerprint(getFilePath(), getFileHandle())
    if (generation === fingerprintGeneration) lastDiskFingerprint = next
  }

  /** Runs a save, marking the revision it started from saved if it succeeds, releasing it if not. */
  async function saveAndTrack(save: () => Promise<boolean>) {
    const revision = changes.capture()
    let saved = false
    try {
      saved = await save()
    } catch (error) {
      reportSaveFailure(state, error)
      throw error
    } finally {
      if (saved) changes.markSaved(revision)
      else changes.release(revision)
    }
    return saved
  }

  // The `.fig` writer reports nothing it cannot hold today. If it ever does, show it through
  // `reportWriteWarnings` here, after `writeFile` returns true, as an export does.
  let saveFormat: SaveFormat = 'fig'

  async function buildFile(format: SaveFormat) {
    if (format === 'pen') {
      const written = (await penIO.writeDocument('pen', editor.graph)) as ExportResult & {
        warningDetails?: readonly WriteDocumentWarning[]
      }
      const data =
        typeof written.data === 'string' ? new TextEncoder().encode(written.data) : written.data
      // The pen writer keeps its typed facts in `warningDetails`; `warnings` is legacy prose.
      return { data, warnings: written.warningDetails ?? [] }
    }
    return { data: await buildFigFile(), warnings: [] }
  }

  function buildFigFile() {
    const renderer = getRenderer()
    return exportFigFile(editor.graph, {
      ck: renderer?.ck,
      renderer: renderer ?? undefined,
      pageId: state.currentPageId,
      documentName: state.documentName
    })
  }

  function buildRecoveryFigFile() {
    return exportFigFile(editor.graph, {
      pageId: state.currentPageId,
      documentName: state.documentName
    })
  }

  /** The file a save writes in place, whose unsaved changes recovery backs up. */
  function writableFile() {
    if (getStorageBinding()) return null
    const handle = getFileHandle()
    if (handle) return { handle, path: null }
    const path = getFilePath()
    return path && isTauri() ? { handle: null, path } : null
  }

  // One per-document gate shared by autosave, explicit Save, Save As, recovery, and drafts so two
  // full `.fig`/`.pen` exports never overlap in memory on the same document.
  const runExport = createExportGate()

  const autosaveCoversFile = () =>
    state.autosaveEnabled && state.saveFailure === null && !isDiskChangePending()

  const draft = createDocumentDraft({
    state,
    version: changes.revision,
    buildFigFile: () => runExport(buildFigFile),
    isSourceless: () => !hasWritableSource() && !getFilePath() && !getDownloadName(),
    isEnabled: () => recoveryEnabled.value && !state.hostRestrictions.readOnly && draftsAvailable(),
    markSaved: (version) => changes.markSaved(version),
    // The draft holds what a recovery copy would, so the copy goes once it is written.
    onPersisted: () => recovery.discardRecovery()
  })

  const recovery = createDocumentRecovery({
    state,
    version: changes.revision,
    isEnabled: () => recoveryEnabled.value,
    buildFigFile: buildRecoveryFigFile,
    hasWritableSource,
    fileSource: writableFile,
    // A failed autosave wrote nothing, so the file's edits need a recovery copy even though
    // autosave is on; the write clears `saveFailure` once one lands.
    autosaveCovers: autosaveCoversFile,
    keptElsewhere: () => draft.keepsChanges(),
    hasChanges: changes.hasUnsavedChanges,
    runExport
  })

  /**
   * A save to a place of the document's own: recovery's copy and the draft are done, and so is
   * any backup of the file from an earlier session, which holds older changes than the file now.
   */
  async function afterSave(version: number) {
    await recovery.markProtectedVersion(version)
    await draft.release()
    const file = writableFile()
    if (file?.path) rememberRecentFile(file.path)
    if (file) {
      await removeFileBackups(file, { except: recovery.getRecoveryId() }).catch(
        (error: unknown) => {
          console.warn('[Recovery] Deleting the saved file’s older backups failed:', error)
        }
      )
    }
    // Rename replaces the inode. A watch started on the previous file does not see the new one.
    if (file?.path) await startWatchingFile()
    await refreshDiskFingerprint()
  }

  /**
   * A save's export is the largest allocation the editor makes; the page can die in it. The
   * changes it never wrote must already be kept, so a recovery copy lands before a save builds,
   * and a recovery failure never blocks the save itself.
   */
  async function persistRecoveryForSave(): Promise<void> {
    await recovery.persistNow().catch((error: unknown) => {
      console.warn('[Recovery] Keeping a copy before saving failed:', error)
    })
  }

  const { saveFigFile, saveFigFileAs, writeFile } = createSaveActions({
    state,
    version: changes.revision,
    buildFigFile,
    buildFile,
    getSaveFormat: () => saveFormat,
    setSaveFormat: (format) => {
      saveFormat = format
    },
    reportWarnings: reportWriteWarnings,
    getFilePath,
    setFilePath,
    getFileHandle,
    setFileHandle,
    getDownloadName,
    setDownloadName,
    getStorageBinding,
    setStorageBinding,
    hasWritableSource,
    setSourceIdentity,
    setSavedVersion,
    setLastWriteTime,
    startWatchingFile: () => {
      void startWatchingFile()
    },
    stopWatchingFile,
    // A download is not confirmed (the person can cancel the browser's prompt), so the draft and
    // recovery's copy stay until a save the app can confirm.
    onWriteSuccess: afterSave,
    runExport,
    beforeBuild: persistRecoveryForSave
  })

  const autosave = createAutosave({
    state,
    version: changes.revision,
    getSavedVersion,
    // Autosave would write over the changed file before the person chose to keep it or not.
    hasWritableSource: () => hasWritableSource() && !isDiskChangePending(),
    saveCurrentDocument: async (version) => {
      // Autosave stays quiet: the person already saw the warning on the manual save, and repeating
      // it every interval would turn a background write into a stream of toasts.
      // Captured inside the export gate; a holder keeps the type the callback can assign.
      const pending: { revision: ReturnType<typeof changes.capture> | null } = { revision: null }
      let saved = false
      try {
        const { data, latestVersion } = await runExport(async () => {
          pending.revision = changes.capture()
          const latest = Math.max(version, changes.revision())
          const built = await buildFile(saveFormat)
          return { data: built.data, latestVersion: latest }
        })
        if (lastDiskFingerprint !== null) {
          const current = await readFileFingerprint(getFilePath(), getFileHandle())
          if (current === null) {
            // Fail closed: if a file previously had a fingerprint and we cannot read it now
            // (transient stat/getFile error or missing mtime), skip this autosave without
            // prompting; the document stays dirty and recovery keeps its edits for the next retry.
            return
          }
          if (
            current.mtimeMs !== lastDiskFingerprint.mtimeMs ||
            current.size !== lastDiskFingerprint.size
          ) {
            onDiskChange?.()
            return
          }
        }
        saved = await writeFile(data, latestVersion)
      } finally {
        const { revision } = pending
        if (revision !== null) {
          if (saved) changes.markSaved(revision)
          else changes.release(revision)
        }
      }
    }
  })

  function markDocumentSaved() {
    changes.markSaved()
    setSavedVersion(changes.revision())
    void refreshDiskFingerprint()
  }

  // Only names the person gives; a save's provisional name and the room's own are no rename.
  const renamed = createEventHook<string>()

  function renameDocument(name: string) {
    const trimmed = name.trim()
    if (state.hostRestrictions.readOnly || !trimmed || trimmed === state.documentName) return
    state.documentName = trimmed
    // Storage and drafts keep the name with the document; a file's name is its path, which saving
    // leaves as is.
    if (getStorageBinding() || draft.keepsChanges()) changes.markChanged()
    void renamed.trigger(trimmed)
  }

  /**
   * Follows the document's file after a rename or a move within its folder: the title, path,
   * recent entry and watcher move with it. The edits are still unsaved, so the revision does not.
   */
  function followMovedFile(path: string): void {
    const previous = getFilePath()
    if (!previous || previous === path) return
    saveFormat = saveFormatForPath(path, saveFormat)
    setFilePath(path)
    setSourceIdentity({ handle: null, path })
    const downloadName = downloadNameFromPath(path)
    setDownloadName(downloadName)
    state.documentName = documentNameFromFigPath(downloadName)
    forgetRecentFile(previous)
    rememberRecentFile(path)
    void startWatchingFile()
  }

  /**
   * The file is gone from where it was: deleted, or moved where it cannot be found. Keep the
   * document and its edits, tell the person once, and drop the writable source so the next Save
   * goes through Save As instead of silently re-creating the old path.
   */
  function leaveMissingFile(): void {
    const previous = getFilePath()
    stopWatchingFile()
    setFilePath(null)
    setDownloadName(null)
    setSourceIdentity({ handle: null, path: null })
    if (previous) forgetRecentFile(previous)
    toast.warning(notificationMessages.get().fileMovedOrDeleted({ name: state.documentName }))
  }

  function setDocumentSource(
    fileName: string,
    sourceFormat: string,
    handle?: FileSystemFileHandle,
    path?: string
  ) {
    stopWatchingFile()
    setStorageBinding(null)
    const directFormat = directSaveFormatForSource(path ?? handle?.name ?? fileName, sourceFormat)
    if (directFormat === null) {
      // Imported formats such as `.drawio`, `.mmd`, and `.html` cannot be written back in place:
      // keep no writable target so autosave stays off and manual Save asks for a `.fig`/`.pen` name.
      saveFormat = 'fig'
      setFileHandle(null)
      setFilePath(null)
      setDownloadName(null)
      setSourceIdentity({ handle: null, path: null })
      state.autosaveEnabled = false
      markDocumentSaved()
      void recovery.markProtectedVersion(changes.revision())
      return
    }
    const isFig = directFormat === 'fig'
    saveFormat = directFormat
    // A .pen keeps a writable source so Save writes back in that format, and it is watched like a
    // Figma file: asking before a reload means external changes never replace unsaved work silently.
    setFileHandle(handle ?? null)
    setFilePath(path ?? null)
    setDownloadName(isFig ? figDownloadName(fileName, sourceFormat) : fileName)
    setSourceIdentity({ handle: handle ?? null, path: path ?? null })
    markDocumentSaved()
    void recovery.markProtectedVersion(changes.revision())
    // Both formats watch their source; the reload reader picks the parser by the file's name.
    if (handle || path) void startWatchingFile()
  }

  function setStorageDocumentSource(binding: StorageDocumentBinding, documentName: string) {
    stopWatchingFile()
    setFileHandle(null)
    setFilePath(null)
    setDownloadName(documentFileName(documentName, state.documentKind))
    setSourceIdentity({ handle: null, path: null })
    setStorageBinding(binding)
    state.documentName = documentName
    state.autosaveEnabled = true
    markDocumentSaved()
    void recovery.markProtectedVersion(changes.revision())
  }

  function setPlannedFilePath(path: string) {
    stopWatchingFile()
    setStorageBinding(null)
    setFileHandle(null)
    setFilePath(path)
    const downloadName = downloadNameFromPath(path)
    setDownloadName(downloadName)
    state.documentName = documentNameFromFigPath(downloadName)
  }

  let retargeting = false

  /**
   * Save to a new target; when the write fails, the document keeps the source it had. A second
   * retarget while one is in flight is refused, so a failure never restores another save's target.
   */
  async function saveToNewTarget(planTarget: () => void): Promise<boolean> {
    if (retargeting) return false
    retargeting = true
    const previous = {
      filePath: getFilePath(),
      fileHandle: getFileHandle(),
      storageBinding: getStorageBinding(),
      downloadName: getDownloadName(),
      documentName: state.documentName
    }
    const restore = () => {
      setStorageBinding(previous.storageBinding)
      setFileHandle(previous.fileHandle)
      setFilePath(previous.filePath)
      setDownloadName(previous.downloadName)
      state.documentName = previous.documentName
      if (previous.filePath || previous.fileHandle) void startWatchingFile()
    }
    planTarget()
    try {
      const saved = await saveAndTrack(saveFigFile)
      if (!saved) restore()
      return saved
    } catch (error) {
      restore()
      throw error
    } finally {
      retargeting = false
    }
  }

  async function saveFigFileToPath(path: string): Promise<boolean> {
    // Only the desktop app writes paths; a browser would fall back to a download.
    if (!isTauri()) return false
    const format = saveFormatForPath(path, saveFormat)
    const previousFormat = saveFormat
    const saved = await saveToNewTarget(() => {
      saveFormat = format
      setPlannedFilePath(path)
    })
    if (!saved) saveFormat = previousFormat
    // A successful write watches its file in `afterSave`, for either format; a failed one was
    // restored above and watches the target it kept.
    return saved
  }

  /**
   * Hand the document to `write`, such as an MCP server saving it to a path a browser cannot
   * reach, and count it saved as a download is. Where the document saves next does not change.
   */
  async function saveFigFileCopy(
    write: (data: Uint8Array) => Promise<void>,
    format: SaveFormat = 'fig'
  ): Promise<boolean> {
    const version = changes.revision()
    const { data, warnings } = await buildFile(format)
    await write(data)
    reportWriteWarnings(warnings)
    await recovery.markProtectedVersion(version)
    return true
  }

  /** Upload the document to storage as a new stored document and keep editing it there. */
  async function saveFigFileToStorage(location: StorageLocation): Promise<boolean> {
    const previousFormat = saveFormat
    const saved = await saveToNewTarget(() => {
      stopWatchingFile()
      saveFormat = 'fig'
      setFileHandle(null)
      setFilePath(null)
      setDownloadName(documentFileName(state.documentName, state.documentKind))
      setStorageBinding({ ...storageLocationOf(location), documentId: createCanvasId() })
    })
    if (!saved) saveFormat = previousFormat
    if (saved) {
      setSourceIdentity({ handle: null, path: null })
      state.autosaveEnabled = true
    }
    return saved
  }

  /**
   * Whether this is still the empty design its tab started with, which another document may take
   * the place of: nothing was opened into it, saved, downloaded, or kept for it, and nobody
   * edited or renamed it.
   */
  function isBlankDocument(): boolean {
    return (
      state.documentName === 'Untitled' &&
      !editor.undo.canUndo &&
      !changes.hasUnsavedChanges() &&
      !hasWritableSource() &&
      getFilePath() === null &&
      getFileHandle() === null &&
      getDownloadName() === null &&
      getStorageBinding() === null &&
      draft.getDraftId() === null &&
      !recovery.hasAdoptedCopy()
    )
  }

  function startWatchingCurrentFile() {
    void startWatchingFile()
  }

  function disposeDocumentIO() {
    changes.dispose()
    stopWatchingFile()
    autosave.disposeAutosave()
    draft.dispose()
    recovery.disposeRecovery()
  }

  return {
    renameDocument,
    onDocumentRenamed: renamed.on,
    followMovedFile,
    leaveMissingFile,
    setDocumentSource,
    setStorageDocumentSource,
    setPlannedFilePath,
    saveFigFileToPath,
    saveFigFileCopy: (write: (data: Uint8Array) => Promise<void>, format?: SaveFormat) =>
      saveAndTrack(() => saveFigFileCopy(write, format)),
    saveFigFileToStorage,
    isBlankDocument,
    startWatchingCurrentFile,
    disposeDocumentIO,
    saveFigFile: () => saveAndTrack(saveFigFile),
    saveFigFileAs: () =>
      saveAndTrack(async () => {
        const saved = await saveFigFileAs()
        if (saved && hasWritableSource()) {
          state.autosaveEnabled = appPreferences.value.files.autosave
        }
        return saved
      }),
    hasUnsavedChanges: changes.hasUnsavedChanges,
    markDocumentSaved,
    adoptDiskFingerprint: () => refreshDiskFingerprint(),
    markDocumentChanged: changes.markChanged,
    adoptChanges: changes.adopt,
    getStorageBinding,
    getRecoveryId: () => recovery.getRecoveryId(),
    adoptRecoverySnapshot: (id: string) => {
      changes.markChanged()
      return recovery.adoptRecoverySnapshot(id)
    },
    persistRecoveryNow: async () => {
      await draft.persistNow()
      if (writableFile() && autosaveCoversFile() && getSavedVersion() === changes.revision()) return
      await recovery.persistNow()
    },
    /** Writes an edit autosave still owes, such as one made just before a close. */
    flushAutosave: () => autosave.flush(),
    discardRecovery: () => recovery.discardRecovery(),
    getDraftId: () => draft.getDraftId(),
    /** Ties the document to the draft it was opened from, saved as it is now. */
    adoptDraft: (id: string) => {
      draft.adopt(id)
      markDocumentSaved()
    },
    persistDraftNow: () => draft.persistNow(),
    discardDraft: () => draft.discard(),
    suspendDraft: (suspended: boolean) => draft.suspend(suspended)
  }
}
