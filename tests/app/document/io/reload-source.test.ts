import { describe, expect, test } from 'bun:test'

import { writePenDocument } from '@pairdraw/pen'
import { SceneGraph } from '@pairdraw/scene-graph'

import { readReloadSource } from '@/app/document/io/reload-source'

import { asDouble } from '#tests/helpers/doubles'

function penHandle(text: string) {
  return asDouble<FileSystemFileHandle>({
    kind: 'file',
    name: 'Notes.pen',
    isSameEntry: async () => false,
    getFile: async () => new File([text], 'Notes.pen'),
    createWritable: async () => ({ write: async () => undefined, close: async () => undefined })
  })
}

describe('reloading a document from disk', () => {
  test('reads a .pen handle as Pencil.dev instead of a Figma archive', async () => {
    const graph = new SceneGraph()
    graph.createNode('RECTANGLE', graph.getPages()[0].id, {
      name: 'Reloaded',
      width: 20,
      height: 20
    })
    const handle = penHandle(writePenDocument(graph))

    const reopened = await readReloadSource({ filePath: null, fileHandle: handle })

    const names = [...(reopened?.nodes.values() ?? [])].map((node) => node.name)
    expect(names).toContain('Reloaded')
  })
})
