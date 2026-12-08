import type { Editor, EditorState } from '@pairdraw/core'
import { prefetchFigmaSchema } from '@pairdraw/core/clipboard'

import { createDocumentViewportActions, downloadBlob } from '@/app/document/io/browser'
import { createDOMOpenActions } from '@/app/document/io/dom'
import { createOpenActions, createReloadActions } from '@/app/document/io/read'
import {
  createDocumentSourceActions,
  createDocumentSourceState
} from '@/app/document/io/source/actions'
import type { ViewportInsets, ViewportSize } from '@/app/document/io/types'
import { createDiskChangeGuard } from '@/app/document/io/watch/guard'
import { createFileWatcher } from '@/app/document/io/watch/watcher'
import type { SaveFailure } from '@/app/document/save-failure'
import type { EditorPreparationController } from '@/app/editor/preparation/controller'

type DocumentIOState = EditorState & {
  documentName: string
  autosaveEnabled: boolean
  saveFailure: SaveFailure | null
}

export function createDocumentIOActions(
  editor: Editor,
  state: DocumentIOState,
  viewportSize: ViewportSize,
  viewportInsets: ViewportInsets,
  preparationController: EditorPreparationController
) {
  const sourceState = createDocumentSourceState()

  void prefetchFigmaSchema()

  const { reloadFromDisk } = createReloadActions({
    editor,
    state,
    getFilePath: sourceState.getFilePath,
    getFileHandle: sourceState.getFileHandle,
    markDocumentSaved: () => sourceActions.markDocumentSaved(),
    preparationController
  })
  const diskChange = createDiskChangeGuard({
    hasUnsavedChanges: () => sourceActions.hasUnsavedChanges(),
    getDocumentName: () => state.documentName,
    reloadFromDisk: () => {
      void reloadFromDisk()
    },
    onKeepMine: () => {
      void sourceActions.adoptDiskFingerprint()
    }
  })
  const watcher = createFileWatcher({
    getFilePath: sourceState.getFilePath,
    getFileHandle: sourceState.getFileHandle,
    getLastWriteTime: sourceState.getLastWriteTime,
    onDiskChange: () => {
      void diskChange.onDiskChange()
    },
    onMoved: (path) => {
      sourceActions.followMovedFile(path)
    },
    onGone: () => {
      sourceActions.leaveMissingFile()
    }
  })
  // A question about a file the document no longer follows has no answer worth acting on.
  const startWatchingFile = () => {
    diskChange.follow(sourceState.getFilePath() ?? sourceState.getFileHandle())
    return watcher.startWatchingFile()
  }
  const stopWatchingFile = () => {
    diskChange.follow(null)
    watcher.stopWatchingFile()
  }
  const {
    setViewportSize,
    getViewportSize,
    setViewportInsets,
    getViewportInsets,
    fitCurrentPageToViewport
  } = createDocumentViewportActions(editor, viewportSize, viewportInsets)
  const sourceActions = createDocumentSourceActions({
    editor,
    state,
    stopWatchingFile,
    startWatchingFile,
    isDiskChangePending: diskChange.isPending,
    onDiskChange: () => {
      void diskChange.onDiskChange()
    },
    getRenderer: () => editor.renderer,
    ...sourceState
  })
  const { openFigFile } = createOpenActions({
    editor,
    state,
    setDocumentSource: sourceActions.setDocumentSource,
    fitCurrentPageToViewport,
    preparationController
  })
  const { openDOMFile, importDOMText } = createDOMOpenActions({
    editor,
    state,
    setDocumentSource: sourceActions.setDocumentSource,
    fitCurrentPageToViewport,
    preparationController
  })

  return {
    renameDocument: sourceActions.renameDocument,
    onDocumentRenamed: sourceActions.onDocumentRenamed,
    downloadBlob,
    setViewportSize,
    getViewportSize,
    setViewportInsets,
    getViewportInsets,
    fitCurrentPageToViewport,
    getDocumentFilePath: sourceState.getFilePath,
    getSourceIdentity: sourceState.getSourceIdentity,
    getStorageBinding: sourceState.getStorageBinding,
    hasWritableSource: sourceState.hasWritableSource,
    getRecoveryId: sourceActions.getRecoveryId,
    adoptRecoverySnapshot: sourceActions.adoptRecoverySnapshot,
    persistRecoveryNow: sourceActions.persistRecoveryNow,
    flushAutosave: sourceActions.flushAutosave,
    discardRecovery: sourceActions.discardRecovery,
    getDraftId: sourceActions.getDraftId,
    adoptDraft: sourceActions.adoptDraft,
    persistDraftNow: sourceActions.persistDraftNow,
    discardDraft: sourceActions.discardDraft,
    suspendDraft: sourceActions.suspendDraft,
    setDocumentSource: sourceActions.setDocumentSource,
    setStorageDocumentSource: sourceActions.setStorageDocumentSource,
    setPlannedFilePath: sourceActions.setPlannedFilePath,
    saveFigFileToPath: sourceActions.saveFigFileToPath,
    saveFigFileCopy: sourceActions.saveFigFileCopy,
    saveFigFileToStorage: sourceActions.saveFigFileToStorage,
    isBlankDocument: sourceActions.isBlankDocument,
    startWatchingCurrentFile: sourceActions.startWatchingCurrentFile,
    disposeDocumentIO: sourceActions.disposeDocumentIO,
    openFigFile,
    openDOMFile,
    importDOMText,
    hasUnsavedChanges: sourceActions.hasUnsavedChanges,
    markDocumentSaved: () => sourceActions.markDocumentSaved(),
    markDocumentChanged: sourceActions.markDocumentChanged,
    adoptChanges: sourceActions.adoptChanges,
    saveFigFile: sourceActions.saveFigFile,
    saveFigFileAs: sourceActions.saveFigFileAs
  }
}
