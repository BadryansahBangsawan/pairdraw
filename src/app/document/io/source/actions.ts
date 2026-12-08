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
import { saveFormatForPath, type SaveFormat } from '@/app/document/io/save/format'
import { createDocumentSourceState } from '@/app/document/io/source/state'
import type { DocumentSourceAccess } from '@/app/document/io/types'
import { reportWriteWarnings } from '@/app/document/io/write/warnings'
import { createDocumentRecovery } from '@/app/document/recovery'
import { removeFileBackups } from '@/app/document/recovery/backups'
import { recoveryEnabled } from '@/app/document/recovery/preferences'
import type { SaveFailure } from '@/app/document/save-failure'
import { notificationMessages } from '@/app/i18n/notifications'
import { storageLocationOf } from '@/app/integrations/storage/location'
import type { StorageDocumentBinding, StorageLocation } from '@/app/integrations/storage/types'
import { forgetRecentFile, rememberRecentFile } from '@/app/recent-files'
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
  getRenderer: () => Editor['renderer']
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
  getRenderer
}: DocumentSourceOptions) {
  const changes = createDocumentChanges(editor)

  /** Runs a save, marking the revision it started from saved if it succeeds, releasing it if not. */
  async function saveAndTrack(save: () => Promise<boolean>) {
    const revision = changes.capture()
    let saved = false
    try {
      saved = await save()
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

  const draft = createDocumentDraft({
    state,
    version: changes.revision,
    buildFigFile,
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
    autosaveCovers: () => state.autosaveEnabled && !isDiskChangePending(),
    keptElsewhere: () => draft.keepsChanges(),
    hasChanges: changes.hasUnsavedChanges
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
    onWriteSuccess: afterSave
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
      const { data } = await buildFile(saveFormat)
      await saveAndTrack(async () => writeFile(data, version))
    }
  })

  function markDocumentSaved() {
    changes.markSaved()
    setSavedVersion(changes.revision())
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
    const isFig = sourceFormat === 'fig'
    saveFormat = isFig ? 'fig' : 'pen'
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
    saveFigFileAs: () => saveAndTrack(saveFigFileAs),
    hasUnsavedChanges: changes.hasUnsavedChanges,
    markDocumentSaved,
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
      await recovery.persistNow()
    },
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
