import { DOCUMENT_EXTENSIONS } from '@pairdraw/core/io'
import type { DocumentKind } from '@pairdraw/scene-graph'

/** The document formats a Save can write. PNG and SVG are exports, not saves. */
export type SaveFormat = 'fig' | 'pen'

/** The format a target name asks for by its extension; other names keep the fallback. */
export function saveFormatForPath(path: string, fallback: SaveFormat = 'fig'): SaveFormat {
  const lower = path.toLowerCase()
  if (lower.endsWith('.pen')) return 'pen'
  if (lower.endsWith('.fig') || lower.endsWith('.jam')) return 'fig'
  return fallback
}

/** The default file name for a format; `.fig`/`.jam` follow the document kind. */
export function saveFileName(name: string, kind: DocumentKind, format: SaveFormat): string {
  return format === 'pen' ? `${name}.pen` : `${name}.${DOCUMENT_EXTENSIONS[kind]}`
}

/** The save dialog's labelled filters, offering both the Figma and the Pencil.dev format. */
export function saveFilters(kind: DocumentKind): Array<{ name: string; extensions: string[] }> {
  return [
    {
      name: kind === 'board' ? 'FigJam board' : 'Figma file',
      extensions: [DOCUMENT_EXTENSIONS[kind]]
    },
    { name: 'Pencil.dev file', extensions: ['pen'] }
  ]
}
