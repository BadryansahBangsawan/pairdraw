import { count, params } from '@nanostores/i18n'

import { i18n } from '#vue/i18n/create'

export const filesMessageDefaults = {
  newTab: 'New tab',
  home: 'Home',
  closeTab: params('Close {name}'),
  unsavedChanges: 'Unsaved changes',
  saveBeforeClosing: params('Save changes to “{name}”?'),
  saveBeforeClosingDescription: 'Your changes will be discarded if you close without saving.',
  discard: 'Don’t Save',
  reviewUnsavedDocuments: params(
    'You have {count} documents with unsaved changes. Do you want to review these changes before quitting?'
  ),
  reviewUnsavedDocumentsDescription:
    'If you don’t review your documents, all your changes will be lost.',
  reviewChanges: 'Review Changes…',
  discardChanges: 'Discard Changes',
  clipboardImageUnavailableWeb:
    'Pasted design includes 1 image that cannot be loaded in the web app. Use the desktop app to include it.',
  clipboardImagesUnavailableWeb: params(
    'Pasted design includes {count} images that cannot be loaded in the web app. Use the desktop app to include them.'
  ),
  clipboardImageFetchFailed:
    'Failed to fetch 1 image from Figma. Check that the source file is accessible and try again.',
  clipboardImagesFetchFailed: params(
    'Failed to fetch {count} images from Figma. Check that the source file is accessible and try again.'
  ),
  clipboardPatternSourceMissing:
    'Pasted design includes a pattern fill whose source layer is not in this file, so it draws its colour instead; copy the design together with the layer its pattern uses to keep it.',
  clipboardPatternSourcesMissing: params(
    'Pasted design includes {count} pattern fills whose source layers are not in this file, so they draw their colour instead; copy the design together with the layers their patterns use to keep them.'
  ),
  mermaidPasteFailed: params('Could not read the Mermaid diagram. {error}'),
  codePasteUnreadable: 'This text is not code Pairdraw can read as layers.',
  codePasteTooLarge: 'This paste is too large to read as layers. Paste a smaller part of it.',
  codePasteLayers: params('Pasted {count} layers'),
  codePasteComponents: params('{count} components as frames'),
  codePastePlaceholders: params('{count} placeholders'),
  codePasteDropped: params('{count} dropped'),
  codePasteTokens: params('{count} tokens bound'),
  codePasteImages: params('{count} images as placeholders'),
  webPasteFailed: params('Could not paste the web content. {error}'),
  webCaptureUnreadable: 'The copied web capture could not be read. Capture the page again.',
  webCaptureNewer:
    'The copied web capture is from a newer capture extension. Update Pairdraw to paste it.',
  webCaptureTruncated: 'The page was too large to capture whole, so part of it was left out.',
  recentFiles: 'Recent files',
  recentFilesDescription: 'Continue working on a design or start a new one.',
  noRecentFiles: 'No recent files yet',
  noRecentFilesDescription: 'Files you open in the desktop app will appear here.',
  searchFiles: 'Search files…',
  searchRecentAndStorageFiles: 'Search recent and storage files…',
  newDesign: 'New design',
  newFile: 'New file',
  createDesign: 'Design',
  createBoard: 'Board',
  createIn: params('Creates it in {place}'),
  noMatchingFiles: params('No files match “{query}”.'),
  documentActions: params('Actions for {name}'),
  deleteDocument: 'Delete',
  deleteDocumentConfirmation: params('Delete “{name}”?'),
  deleteDocumentDescription:
    'The document is deleted for everyone who can open it. This can’t be undone.',
  deleteDocumentFailed: params('Couldn’t delete “{name}”. Try again.'),
  deleteDocumentsConfirmation: count({
    one: 'Delete {count} document?',
    many: 'Delete {count} documents?'
  }),
  deleteDocumentsDescription:
    'The documents are deleted for everyone who can open them. This can’t be undone.',
  sortFiles: params('Sort by {order}'),
  sortByName: 'Name',
  sortByLastUsed: 'Last used',
  sortByCreated: 'Created',
  selectDocument: 'Select',
  deselectDocument: 'Deselect',
  documentSelected: 'Selected',
  selectAllDocuments: 'Select all',
  clearDocumentSelection: 'Clear selection',
  selectedDocuments: count({ one: '{count} selected', many: '{count} selected' }),
  selectionActions: 'Selected files',
  openSelectedDocuments: 'Open',
  removeFromRecents: 'Remove from Recents',
  saveDocumentAs: 'Save As…',
  savedDocumentAs: params('Saved a copy as “{name}”.'),
  saveDocumentAsFailed: params('Couldn’t save a copy of “{name}”. {error}'),
  designSystems: 'Design systems',
  designSystemsDescription: 'Start a new design with the components of a published library.',
  noDesignSystems: 'No design systems yet',
  noDesignSystemsDescription:
    'Publish a library from a document’s Assets panel to start new designs from it here.',
  designSystemComponents: count({ one: '{count} component', many: '{count} components' }),
  newDesignWith: params('New design with {name}'),
  loadingDesignSystems: 'Loading design systems…',
  saveAsPrompt: 'Save as:',
  preparingDocument: 'Preparing document',
  loading: 'Loading…',
  preparationReading: 'Reading document',
  preparationDecoding: 'Decoding Figma document',
  preparationMaterializing: 'Preparing layers',
  preparationPopulatingPage: 'Preparing page',
  preparationResolvingFonts: 'Resolving fonts',
  preparationResolvingFallbacks: 'Finalizing typography',
  preparationLayout: 'Computing layout',
  preparationDrawingShaders: 'Drawing shaders',
  preparationPreparingRender: 'Preparing canvas',
  browserFileAPINotSupported:
    "Your browser doesn't support the local file API. Files will be downloaded instead of saved in place.",
  fileChangedOnDisk: params('“{name}” changed on disk'),
  fileChangedOnDiskDescription:
    'Another app changed this file while you have unsaved edits. Reload to open the file’s version and discard your edits, or ignore the change and keep editing. Saving replaces the file with your version.',
  reloadFromDisk: 'Reload',
  ignoreDiskChange: 'Ignore',
  pasteImportHeading: 'Import variables and styles?',
  pasteImportDescription:
    'These layers use variables or styles from another document. Import them to keep the layers linked to them, or paste the layers as they look.',
  pasteImportConflicts: 'Already in this document',
  pasteImportConflictsHint:
    'Use the ones this document has, or add the copied ones under a new name.',
  pasteImportUseExisting: 'Use existing',
  pasteImportAddRenamed: 'Add renamed',
  pasteImportVariables: count({ one: '{count} variable', many: '{count} variables' }),
  pasteImportFillStyle: 'Color style',
  pasteImportTextStyle: 'Text style',
  pasteImportEffectStyle: 'Effect style',
  pasteImportGridStyle: 'Grid style',
  pasteImportChoiceLabel: params('{name}: use existing or add renamed'),
  pasteImportAsIs: 'Paste as is',
  pasteImportConfirm: 'Yes, import'
} as const

export const filesMessages = i18n('files', filesMessageDefaults)
