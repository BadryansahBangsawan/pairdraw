import 'fake-indexeddb/auto'
import { afterEach, expect, spyOn, test } from 'bun:test'

import { IDBFactory } from 'fake-indexeddb'

import { BrowserCredentialStore } from '@/app/settings/credentials/browser'
import { credentialRef } from '@/app/settings/credentials/reference'

const reference = credentialRef('pexels', 'api-key')
// Files in a shard share one process and its `indexedDB`: a key saved by another file would make
// the first write here load that key instead of creating one, so this test starts from an empty
// database of its own.
const sharedFactory = indexedDB

afterEach(() => {
  globalThis.indexedDB = sharedFactory
})

test('a key can be saved after the browser failed to create its encryption key once', async () => {
  globalThis.indexedDB = new IDBFactory()
  const store = new BrowserCredentialStore()
  const generate = spyOn(crypto.subtle, 'generateKey').mockRejectedValueOnce(
    new Error('transient failure')
  )
  try {
    await expect(store.write(reference, 'first-try')).rejects.toThrow()
  } finally {
    generate.mockRestore()
  }

  // The failure is gone; saving again in the same session must work.
  await store.write(reference, 'second-try')
  expect(await store.read(reference)).toBe('second-try')
})

test('concurrent fresh stores share a single master key instead of overwriting each other', async () => {
  globalThis.indexedDB = new IDBFactory()
  const storeA = new BrowserCredentialStore()
  const storeB = new BrowserCredentialStore()
  const refA = credentialRef('openai', 'api-key')
  const refB = credentialRef('pexels', 'api-key')

  await Promise.all([storeA.write(refA, 'secret-a'), storeB.write(refB, 'secret-b')])

  const reloaded = new BrowserCredentialStore()
  expect(await reloaded.read(refA)).toBe('secret-a')
  expect(await reloaded.read(refB)).toBe('secret-b')
  expect(await storeA.read(refB)).toBe('secret-b')
  expect(await storeB.read(refA)).toBe('secret-a')
})
