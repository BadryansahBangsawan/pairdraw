import { describe, expect, test } from 'bun:test'

import { reactive, ref } from 'vue'

import { createAutosave } from '@/app/document/autosave/create'
import { toast } from '@/app/shell/ui'

function deferred() {
  let resolve: (() => void) | null = null
  const promise = new Promise<void>((done) => {
    resolve = done
  })
  return { promise, resolve: () => resolve?.() }
}

function setup(saveCurrentDocument: (version: number) => Promise<void>) {
  const state = reactive<{
    autosaveEnabled: boolean
    documentName: string
    saveFailure: { error: string } | null
  }>({
    autosaveEnabled: true,
    documentName: 'Card',
    saveFailure: null
  })
  const version = ref(0)
  let savedVersion = 0
  let writable = true
  const autosave = createAutosave({
    state,
    version: () => version.value,
    getSavedVersion: () => savedVersion,
    hasWritableSource: () => writable,
    saveCurrentDocument: async (version) => {
      await saveCurrentDocument(version)
      savedVersion = version
    }
  })
  return {
    state,
    version,
    autosave,
    getSavedVersion: () => savedVersion,
    setWritable: (value: boolean) => {
      writable = value
    }
  }
}

describe('document autosave', () => {
  test('skips saved versions and documents without writable sources', async () => {
    const versions: number[] = []
    const { version, autosave, setWritable } = setup(async (saved) => {
      versions.push(saved)
    })

    await autosave.requestSave(0)
    setWritable(false)
    version.value = 1
    await autosave.requestSave(1)
    expect(versions).toEqual([])

    setWritable(true)
    await autosave.requestSave(1)
    version.value = 0
    await autosave.requestSave(0)
    await autosave.requestSave(1)
    expect(versions).toEqual([1])
    autosave.disposeAutosave()
  })

  test('coalesces 100 edits during an in-flight save into the latest version', async () => {
    const firstSave = deferred()
    const started: number[] = []
    const { version, autosave } = setup(async (saved) => {
      started.push(saved)
      if (started.length === 1) await firstSave.promise
    })

    version.value = 1
    const pending = autosave.requestSave(1)
    await Promise.resolve()
    for (let next = 2; next <= 101; next++) {
      version.value = next
      void autosave.requestSave(next)
    }
    firstSave.resolve()
    await pending

    expect(started).toEqual([1, 101])
    autosave.disposeAutosave()
  })

  test('retries the current version after a failed save', async () => {
    let attempts = 0
    const { version, autosave } = setup(async () => {
      attempts++
      if (attempts === 1) throw new Error('write failed')
    })
    version.value = 1

    await expect(autosave.requestSave(1)).rejects.toThrow('write failed')
    await autosave.requestSave(1)

    expect(attempts).toBe(2)
    autosave.disposeAutosave()
  })

  test('preserves a newer requested version when the active save fails', async () => {
    const firstSave = deferred()
    const started: number[] = []
    const { version, autosave } = setup(async (saved) => {
      started.push(saved)
      if (saved === 1) {
        await firstSave.promise
        throw new Error('write failed')
      }
    })

    version.value = 1
    const failed = autosave.requestSave(1)
    await Promise.resolve()
    version.value = 2
    void autosave.requestSave(2)
    firstSave.resolve()
    await expect(failed).rejects.toThrow('write failed')
    await Promise.resolve()

    expect(started).toEqual([1, 2])
    autosave.disposeAutosave()
  })

  test('reports a swallowed save failure and leaves the document unsaved', async () => {
    for (const entry of toast.toasts.value) toast.remove(entry.id)
    const { state, version, autosave, getSavedVersion } = setup(async () => {
      throw new Error('disk full')
    })
    version.value = 1
    const first = autosave.requestSave(1)
    version.value = 2
    void autosave.requestSave(2)

    await expect(first).rejects.toThrow('disk full')
    await Promise.resolve()
    await Promise.resolve()

    expect(getSavedVersion()).toBe(0)
    expect(toast.toasts.value).toHaveLength(0)
    expect(state.saveFailure).toEqual({ error: 'disk full' })
    autosave.disposeAutosave()
  })
})

describe('flushing autosave', () => {
  test('writes the latest edit now instead of waiting for the debounce', async () => {
    const saved: number[] = []
    const { version, autosave } = setup(async (at) => {
      saved.push(at)
    })
    version.value = 4

    await autosave.flush()

    expect(saved).toEqual([4])
    autosave.disposeAutosave()
  })

  test('reports a failed flush on the document and keeps it unsaved', async () => {
    const { state, version, autosave, getSavedVersion } = setup(async () => {
      throw new Error('The volume is read-only.')
    })
    version.value = 2

    await autosave.flush()

    expect(state.saveFailure).toEqual({ error: 'The volume is read-only.' })
    expect(getSavedVersion()).toBe(0)
    autosave.disposeAutosave()
  })

  test('does not write when autosave is off or the document has no writable source', async () => {
    const saved: number[] = []
    const { state, version, autosave, setWritable } = setup(async (at) => {
      saved.push(at)
    })
    version.value = 1
    state.autosaveEnabled = false
    await autosave.flush()
    state.autosaveEnabled = true
    setWritable(false)
    await autosave.flush()

    expect(saved).toEqual([])
    autosave.disposeAutosave()
  })
})
