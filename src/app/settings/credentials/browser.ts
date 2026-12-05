import type { DBSchema, IDBPDatabase } from 'idb'

import {
  credentialKey,
  credentialRefFromKey,
  validateCredentialValue
} from '@/app/settings/credentials/reference'
import type {
  CredentialRef,
  CredentialStatus,
  CredentialStore,
  CredentialStoreAvailability
} from '@/app/settings/credentials/types'
import { CredentialStoreError } from '@/app/settings/credentials/types'
import {
  APP_DATABASE_NAMES,
  connectAppDatabase,
  defineAppDatabase,
  type AppDatabase
} from '@/app/storage/idb'

const credentialDatabase = defineAppDatabase<CredentialDatabase>({
  name: APP_DATABASE_NAMES.credentials,
  version: 1,
  callbacks: {
    upgrade(database) {
      if (!database.objectStoreNames.contains('credentials')) {
        database.createObjectStore('credentials')
      }
      if (!database.objectStoreNames.contains('metadata')) {
        database.createObjectStore('metadata')
      }
    }
  }
})

const MASTER_KEY_ID = 'master-key'
const IV_LENGTH = 12

interface EncryptedCredential {
  iv: ArrayBuffer
  ciphertext: ArrayBuffer
}

function ownedBuffer(bytes: Uint8Array): ArrayBuffer {
  const owned = new Uint8Array(bytes.byteLength)
  owned.set(bytes)
  return owned.buffer
}

interface CredentialDatabase extends DBSchema {
  credentials: {
    key: string
    value: EncryptedCredential
  }
  metadata: {
    key: string
    value: CryptoKey
  }
}

export class BrowserCredentialStore implements CredentialStore {
  readonly backend = 'browser' as const
  readonly #database: AppDatabase<CredentialDatabase>
  #masterKeyPromise?: Promise<CryptoKey>

  constructor() {
    this.#database = connectAppDatabase(credentialDatabase)
  }

  async availability(): Promise<CredentialStoreAvailability> {
    try {
      await this.#database.open()
      return 'available'
    } catch {
      return 'unavailable'
    }
  }

  async status(reference: CredentialRef): Promise<CredentialStatus> {
    return (await this.read(reference)) === null ? 'missing' : 'configured'
  }

  async read(reference: CredentialRef): Promise<string | null> {
    const key = credentialKey(reference)
    try {
      const database = await this.#database.open()
      const record = await database.get('credentials', key)
      if (!record) return null

      const masterKey = await this.#masterKey(database)
      const plaintext = await crypto.subtle.decrypt(
        { name: 'AES-GCM', iv: record.iv, additionalData: this.#additionalData(key) },
        masterKey,
        record.ciphertext
      )
      return new TextDecoder().decode(plaintext)
    } catch (error) {
      throw this.#normalizeError(error)
    }
  }

  async write(reference: CredentialRef, value: string): Promise<void> {
    validateCredentialValue(value)
    const key = credentialKey(reference)
    try {
      const database = await this.#database.open()
      const masterKey = await this.#masterKey(database)
      const iv = ownedBuffer(crypto.getRandomValues(new Uint8Array(IV_LENGTH)))
      const ciphertext = await crypto.subtle.encrypt(
        { name: 'AES-GCM', iv, additionalData: this.#additionalData(key) },
        masterKey,
        ownedBuffer(new TextEncoder().encode(value))
      )
      await database.put('credentials', { iv, ciphertext }, key)
    } catch (error) {
      throw this.#normalizeError(error)
    }
  }

  async list(): Promise<CredentialRef[]> {
    try {
      const database = await this.#database.open()
      return (await database.getAllKeys('credentials')).flatMap(
        (key) => credentialRefFromKey(key) ?? []
      )
    } catch (error) {
      throw this.#normalizeError(error)
    }
  }

  async remove(reference: CredentialRef): Promise<void> {
    try {
      const database = await this.#database.open()
      await database.delete('credentials', credentialKey(reference))
    } catch (error) {
      throw this.#normalizeError(error)
    }
  }

  #masterKey(database: IDBPDatabase<CredentialDatabase>): Promise<CryptoKey> {
    this.#masterKeyPromise ??= this.#loadOrCreateMasterKey(database).catch((error: unknown) => {
      // A failed attempt must not stay cached: the next operation gets to try again.
      this.#masterKeyPromise = undefined
      throw error
    })
    return this.#masterKeyPromise
  }

  async #loadOrCreateMasterKey(database: IDBPDatabase<CredentialDatabase>): Promise<CryptoKey> {
    const existing = await database.get('metadata', MASTER_KEY_ID)
    if (existing) return existing

    // Generate before the transaction: a readwrite transaction closes as soon as it is left to
    // wait on work that is not IndexedDB's own.
    const generated = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, [
      'encrypt',
      'decrypt'
    ])
    // One transaction decides the key: another store that got here first has already committed
    // its key, and this one uses that instead of overwriting it.
    const transaction = database.transaction('metadata', 'readwrite')
    try {
      const current = await transaction.store.get(MASTER_KEY_ID)
      if (current) {
        await transaction.done
        return current
      }
      await transaction.store.put(generated, MASTER_KEY_ID)
      await transaction.done
      return generated
    } catch (error) {
      transaction.done.catch(() => undefined)
      throw error
    }
  }

  #additionalData(key: string): ArrayBuffer {
    return ownedBuffer(new TextEncoder().encode(key))
  }

  #normalizeError(error: unknown): CredentialStoreError {
    if (error instanceof CredentialStoreError) return error
    return new CredentialStoreError('failed', 'Browser credential operation failed')
  }
}
