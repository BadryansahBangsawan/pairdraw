import type { DocumentKind } from '@pairdraw/scene-graph'
import { join } from 'pathe'

import { pickBrowserSaveFile } from '@/app/document/io/capability'
import { saveFileName, saveFilters, type SaveFormat } from '@/app/document/io/save/format'

export interface SavePathOptions {
  name?: string
  format?: SaveFormat
  /** The folder the document's file is in; a document without a file passes none. */
  directory?: string | null
}

/**
 * What the desktop save panel opens on: the document's folder with its current name, or a bare
 * file name for a document that has no file yet. NSSavePanel opens where `defaultPath` points.
 */
export function saveDialogDefaultPath(kind: DocumentKind, options: SavePathOptions = {}): string {
  const name = saveFileName(options.name ?? 'Untitled', kind, options.format ?? 'fig')
  return options.directory ? join(options.directory, name) : name
}

export async function chooseTauriFigSavePath(
  kind: DocumentKind,
  options: SavePathOptions = {}
) {
  const { save } = await import('@tauri-apps/plugin-dialog')
  return save({
    defaultPath: saveDialogDefaultPath(kind, options),
    filters: saveFilters(kind)
  })
}

export async function chooseBrowserFigSaveHandle(
  kind: DocumentKind,
  options: { name?: string; format?: SaveFormat } = {}
) {
  try {
    return await pickBrowserSaveFile({
      suggestedName: saveFileName(options.name ?? 'Untitled', kind, options.format ?? 'fig'),
      types: [
        {
          description: 'Design document',
          accept: {
            'application/octet-stream': [`.${kind === 'board' ? 'jam' : 'fig'}`, '.pen']
          }
        }
      ]
    })
  } catch (error) {
    if ((error as Error).name === 'AbortError') return null
    throw error
  }
}
