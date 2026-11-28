import { BUILTIN_IO_FORMATS, IORegistry } from '@pairdraw/core/io'
import { parseFigFile, readFigFile } from '@pairdraw/core/io/formats/fig'

import { documentAssetReader } from '@/app/document/io/assets'
import { documentImportOpener } from '@/app/document/io/imports'
import { appIcons } from '@/app/editor/icons/provider'
import { isTauri } from '@/app/tauri/env'

export type ReloadSourceOptions = {
  filePath: string | null
  fileHandle: FileSystemFileHandle | null
  signal?: AbortSignal
}

const io = new IORegistry(BUILTIN_IO_FORMATS)

/** A `.pen` reload goes through the document reader, with the assets its path can reach. */
async function readPenSource(name: string, data: Uint8Array, filePath: string | null) {
  const result = await io.readDocument(
    {
      name,
      data,
      readAsset: documentAssetReader(filePath ?? undefined),
      openImport: documentImportOpener(filePath ?? undefined)
    },
    { icons: appIcons }
  )
  return result.graph
}

export async function readReloadSource({ filePath, fileHandle, signal }: ReloadSourceOptions) {
  signal?.throwIfAborted()
  if (filePath && isTauri()) {
    const { readFile: tauriRead } = await import('@tauri-apps/plugin-fs')
    const bytes = await tauriRead(filePath)
    signal?.throwIfAborted()
    // Parsed from the bytes as read: copying them into a Blob and a File first held the file
    // three more times while the open document was still in memory.
    const buffer =
      bytes.buffer instanceof ArrayBuffer && bytes.byteLength === bytes.buffer.byteLength
        ? bytes.buffer
        : bytes.slice().buffer
    if (filePath.toLowerCase().endsWith('.pen'))
      return readPenSource(filePath, new Uint8Array(buffer), filePath)
    return parseFigFile(buffer, { populate: 'first-page', signal })
  }

  if (fileHandle) {
    const file = await fileHandle.getFile()
    signal?.throwIfAborted()
    if (file.name.toLowerCase().endsWith('.pen'))
      return readPenSource(file.name, new Uint8Array(await file.arrayBuffer()), null)
    return readFigFile(file, { populate: 'first-page', signal })
  }

  return null
}
