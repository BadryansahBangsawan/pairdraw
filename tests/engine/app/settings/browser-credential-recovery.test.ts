import 'fake-indexeddb/auto'
import { expect, spyOn, test } from 'bun:test'

import { BrowserCredentialStore } from '@/app/settings/credentials/browser'
import { credentialRef } from '@/app/settings/credentials/reference'

const reference = credentialRef('pexels', 'api-key')

test('a key can be saved after the browser failed to create its encryption key once', async () => {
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
