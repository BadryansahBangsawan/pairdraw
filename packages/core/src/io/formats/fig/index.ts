export { readFigFile, parseFigFile, type ParseFigFileOptions } from './read'
export { exportFigFile, compressFigData, type FigFileExtrasOptions } from './write'
export { figThumbnailPageId } from './thumbnail-page'
export {
  isReaderPagePending as isFigPagePending,
  pendingReaderPageOfNode as pendingFigPageOfNode,
  populateFigPage,
  populateAllFigPages,
  readerDiagnosticComponents,
  readerDiagnosticCounts,
  type ReaderDiagnosticComponent,
  type ReaderDiagnosticCount,
  type ReaderDiagnosticReason,
  readerDiagnostics
} from '#core/kiwi/fig/session/document-state'
export type { FigReaderDiagnostic } from '#core/kiwi/fig/session/options'
export { buildFontDigestMap } from '#core/kiwi/fig/node-change/font/digests'
