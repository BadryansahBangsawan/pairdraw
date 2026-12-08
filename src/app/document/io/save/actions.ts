import { dirname } from 'pathe'

import type { EditorState } from '@pairdraw/core'
import type { WriteDocumentWarning } from '@pairdraw/core/io'
import { filesMessages } from '@pairdraw/vue/i18n'

import { downloadBlob } from '@/app/document/io/browser'
import { isFileWriteRefused } from '@/app/document/io/capability'
import { documentNameFromFigPath } from '@/app/document/io/names'
import { saveFileName, saveFormatForPath, type SaveFormat } from '@/app/document/io/save/format'
import { chooseBrowserFigSaveHandle, chooseTauriFigSavePath } from '@/app/document/io/save/targets'
import type { ExportGate } from '@/app/document/io/source/export-gate'
import type { DocumentSourceAccess } from '@/app/document/io/types'
import { createDocumentWriter } from '@/app/document/io/write'
import { IS_TAURI } from '@/constants'

type SaveDocumentState = EditorState & { documentName: string }

type SaveActionsOptions = Omit<DocumentSourceAccess, 'getSavedVersion'> & {
  state: SaveDocumentState
  /** The document's content revision, recorded as the saved version. */
  version: () => number
  buildFigFile: () => Uint8Array | Promise<Uint8Array>
  /** Builds the bytes for the format a save targets; defaults to the Figma builder. */
  buildFile?: (
    format: SaveFormat
  ) => Promise<{ data: Uint8Array; warnings?: WriteDocumentWarning[] }>
  getSaveFormat?: () => SaveFormat
  setSaveFormat?: (format: SaveFormat) => void
  reportWarnings?: (warnings: readonly WriteDocumentWarning[]) => void
  startWatchingFile: () => void
  /** Stops following the file the document used to save to, such as after Save As elsewhere. */
  stopWatchingFile?: () => void
  onWriteSuccess?: (version: number) => void | Promise<void>
  /** Serializes full document builds with autosave and recovery on the same document. */
  runExport?: ExportGate
  /**
   * Runs before the document is built for a save, such as keeping a recovery copy of the same
   * changes: the build is the largest allocation the editor makes, and the page may not survive it.
   * It runs outside `runExport`, because the recovery copy is itself built through that gate.
   */
  beforeBuild?: () => Promise<void>
}

export function createSaveActions({
  state,
  version: currentVersion,
  buildFigFile,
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
  startWatchingFile,
  stopWatchingFile = () => undefined,
  onWriteSuccess,
  beforeBuild = async () => undefined,
  buildFile,
  getSaveFormat = () => 'fig',
  setSaveFormat = () => undefined,
  reportWarnings,
  runExport = (run) => run()
}: SaveActionsOptions) {
  const writeFile = createDocumentWriter({
    state,
    getFilePath,
    getFileHandle,
    getStorageBinding,
    setSavedVersion,
    setLastWriteTime,
    onWriteSuccess
  })

  async function buildVersionedFile(format: SaveFormat) {
    await beforeBuild()
    return runExport(async () => {
      const version = currentVersion()
      const built = buildFile ? await buildFile(format) : { data: await buildFigFile() }
      return { data: built.data, warnings: built.warnings ?? [], version }
    })
  }

  /** A save to a real target follows it for disk changes, in either format. */
  function watchSavedTarget() {
    startWatchingFile()
  }

  function report(warnings: readonly WriteDocumentWarning[]) {
    if (warnings.length > 0) reportWarnings?.(warnings)
  }

  async function saveFigFile() {
    const filePath = getFilePath()
    const fileHandle = getFileHandle()
    const storageBinding = getStorageBinding()
    const downloadName = getDownloadName()
    const format = getSaveFormat()
    if (hasWritableSource()) {
      const { data, warnings, version } = await buildVersionedFile(format)
      const wrote = await writeFile(data, version)
      if (wrote) {
        report(warnings)
        if (!storageBinding) setSourceIdentity({ handle: fileHandle, path: filePath })
      }
      return wrote
    }
    if (downloadName) {
      const { data, warnings } = await buildVersionedFile(format)
      downloadBlob(new Uint8Array(data), downloadName, 'application/octet-stream')
      report(warnings)
      return true
    }
    return saveFigFileAs()
  }

  async function saveFigFileAs() {
    const format = getSaveFormat()

    if (IS_TAURI) {
      const currentPath = getFilePath()
      const path = await chooseTauriFigSavePath(state.documentKind, {
        name: state.documentName,
        format,
        directory: currentPath ? dirname(currentPath) : null
      })
      if (!path) return false
      const chosen = saveFormatForPath(path, format)
      const { data, warnings, version } = await buildVersionedFile(chosen)
      const previous = {
        filePath: getFilePath(),
        fileHandle: getFileHandle(),
        storageBinding: getStorageBinding(),
        documentName: state.documentName
      }
      // A failed write leaves the document on the source it had.
      const restore = () => {
        setStorageBinding(previous.storageBinding)
        setFileHandle(previous.fileHandle)
        setFilePath(previous.filePath)
        state.documentName = previous.documentName
        if (previous.filePath || previous.fileHandle) startWatchingFile()
      }
      setStorageBinding(null)
      setFilePath(path)
      setFileHandle(null)
      state.documentName = documentNameFromFigPath(path)
      let wrote: boolean
      try {
        wrote = await writeFile(data, version)
      } catch (error) {
        restore()
        throw error
      }
      if (!wrote) {
        restore()
        return false
      }
      setSaveFormat(chosen)
      report(warnings)
      setSourceIdentity({ handle: null, path })
      watchSavedTarget()
      return true
    }

    // The picker helper returns null when the browser has no File System Access API.
    const handle = await chooseBrowserFigSaveHandle(state.documentKind, {
      name: state.documentName,
      format
    })
    if (handle) {
      const chosen = saveFormatForPath(handle.name, format)
      const { data, warnings, version } = await buildVersionedFile(chosen)
      setStorageBinding(null)
      setFileHandle(handle)
      setFilePath(null)
      state.documentName = documentNameFromFigPath(handle.name)
      try {
        const wrote = await writeFile(data, version)
        if (wrote) {
          setSaveFormat(chosen)
          report(warnings)
          setSourceIdentity({ handle, path: null })
          watchSavedTarget()
        }
        return wrote
      } catch (error) {
        if (!isFileWriteRefused(error)) throw error
        // The browser gave out the file but will not write to it: download it under that name,
        // and forget the file, so the tab is not taken for it.
        setSaveFormat(chosen)
        report(warnings)
        setFileHandle(null)
        setSourceIdentity({ handle: null, path: null })
        stopWatchingFile()
        return downloadAs(handle.name, data)
      }
    }

    const filename = prompt(
      filesMessages.get().saveAsPrompt,
      getDownloadName() ?? saveFileName(state.documentName, state.documentKind, format)
    )
    if (!filename) return false
    const chosen = saveFormatForPath(filename, format)
    const finalName = /\.(fig|jam|pen)$/i.test(filename)
      ? filename
      : saveFileName(filename.replace(/\.[^.]*$/, ''), state.documentKind, chosen)
    const { data, warnings } = await buildVersionedFile(chosen)
    setSaveFormat(chosen)
    report(warnings)
    // A download is not a target to follow; the document keeps no writable source here.
    stopWatchingFile()
    return downloadAs(finalName, data)
  }

  function downloadAs(filename: string, data: Uint8Array) {
    setStorageBinding(null)
    setDownloadName(filename)
    state.documentName = documentNameFromFigPath(filename)
    downloadBlob(new Uint8Array(data), filename, 'application/octet-stream')
    return true
  }

  return { saveFigFile, saveFigFileAs, writeFile }
}
