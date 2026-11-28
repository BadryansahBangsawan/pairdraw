import type { DocumentKind } from '@pairdraw/scene-graph'

import { pickBrowserSaveFile } from '@/app/document/io/capability'
import { saveFileName, saveFilters, type SaveFormat } from '@/app/document/io/save/format'

export async function chooseTauriFigSavePath(
  kind: DocumentKind,
  options: { name?: string; format?: SaveFormat } = {}
) {
  const { save } = await import('@tauri-apps/plugin-dialog')
  return save({
    defaultPath: saveFileName(options.name ?? 'Untitled', kind, options.format ?? 'fig'),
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
