import { describe, expect, test, vi } from 'bun:test'

import { createDefaultEditorState } from '@pairdraw/core'

import { createSaveActions } from '@/app/document/io/save/actions'

describe('saving after keeping a recovery copy', () => {
  test('keeps the copy before it builds the document, not after', async () => {
    const order: string[] = []
    const setSavedVersion = vi.fn()
    const actions = createSaveActions({
      state: { ...createDefaultEditorState('page'), documentName: 'Document' },
      version: () => 1,
      buildFigFile: async () => new Uint8Array(),
      buildFile: async () => {
        order.push('build')
        return { data: new Uint8Array([1]) }
      },
      beforeBuild: async () => {
        order.push('keep-copy')
      },
      getFilePath: () => '/tmp/document.fig',
      setFilePath: vi.fn(),
      getFileHandle: () => null,
      setFileHandle: vi.fn(),
      getDownloadName: () => null,
      setDownloadName: vi.fn(),
      getStorageBinding: () => null,
      setStorageBinding: vi.fn(),
      hasWritableSource: () => true,
      setSourceIdentity: vi.fn(),
      setSavedVersion,
      setLastWriteTime: vi.fn(),
      startWatchingFile: vi.fn()
    })

    await actions.saveFigFile()

    expect(order).toEqual(['keep-copy', 'build'])
    // Writing needs the desktop shell; the order is what this test pins.
    expect(setSavedVersion).not.toHaveBeenCalled()
  })
})
