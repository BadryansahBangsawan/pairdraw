import { credentialKey } from '@/app/settings/credentials/reference'
import {
  CredentialStoreError,
  type CredentialRef,
  type CredentialStore
} from '@/app/settings/credentials/types'

export type CredentialStoreSwitchOptions = {
  clearPrevious?: boolean
}

export class SwitchableCredentialStore implements CredentialStore {
  #delegate: CredentialStore
  /** Every change runs after the one before it, so a switch never races another one or a write. */
  #changes: Promise<unknown> = Promise.resolve()
  /** Stores a failed cleanup left holding credentials that still have to be cleared. */
  #leftovers: CredentialStore[] = []

  constructor(delegate: CredentialStore) {
    this.#delegate = delegate
  }

  get backend() {
    return this.#delegate.backend
  }

  availability() {
    return this.#delegate.availability()
  }

  status(reference: CredentialRef) {
    return this.#delegate.status(reference)
  }

  read(reference: CredentialRef) {
    return this.#delegate.read(reference)
  }

  list(): Promise<CredentialRef[]> {
    return this.#delegate.list?.() ?? Promise.resolve([])
  }

  write(reference: CredentialRef, value: string) {
    return this.#enqueue(() => this.#delegate.write(reference, value))
  }

  remove(reference: CredentialRef) {
    return this.#enqueue(() => this.#delegate.remove(reference))
  }

  switchTo(
    next: CredentialStore,
    known: CredentialRef[],
    options: CredentialStoreSwitchOptions = {}
  ): Promise<void> {
    return this.#enqueue(() => this.#switch(next, known, options))
  }

  #enqueue<T>(change: () => Promise<T>): Promise<T> {
    const settled = this.#changes.then(change)
    this.#changes = settled.catch(() => undefined)
    return settled
  }

  async #switch(
    next: CredentialStore,
    known: CredentialRef[],
    options: CredentialStoreSwitchOptions
  ): Promise<void> {
    const previous = this.#delegate

    if (next.backend === previous.backend) {
      // Turning off again after a failed cleanup: the values are already in the active store, and
      // the stores the cleanup could not empty still hold theirs.
      if (options.clearPrevious) await this.#clearLeftovers(known)
      return
    }

    // What the caller knows of, and whatever else the store holds: sign-ins and secrets that
    // features keep under their own references must move with the rest.
    const stored = (await previous.list?.()) ?? []
    const references = [
      ...new Map([...known, ...stored].map((ref) => [credentialKey(ref), ref])).values()
    ]

    const values = await Promise.all(references.map((reference) => previous.read(reference)))
    try {
      for (const [index, reference] of references.entries()) {
        const value = values[index]
        if (value === null) continue
        await next.write(reference, value)
        if ((await next.read(reference)) !== value) {
          throw new CredentialStoreError('failed', 'Credential copy verification failed')
        }
      }
    } catch (error) {
      await Promise.allSettled(references.map((reference) => next.remove(reference)))
      throw error
    }

    if (options.clearPrevious) {
      try {
        await Promise.all(references.map((reference) => previous.remove(reference)))
      } catch (error) {
        const restoration = await Promise.allSettled(
          references.map(async (reference, index) => {
            const value = values[index]
            if (value !== null) await previous.write(reference, value)
          })
        )
        const restored = restoration.every((result) => result.status === 'fulfilled')
        if (restored) {
          await Promise.allSettled(references.map((reference) => next.remove(reference)))
        } else {
          this.#delegate = next
          this.#leftovers.push(previous)
        }
        throw error
      }
    }

    this.#delegate = next
  }

  async #clearLeftovers(known: CredentialRef[]): Promise<void> {
    while (this.#leftovers.length > 0) {
      const leftover = this.#leftovers[0]
      const stored = (await leftover.list?.()) ?? []
      const references = [
        ...new Map([...known, ...stored].map((ref) => [credentialKey(ref), ref])).values()
      ]
      // A store that fails here stays listed, so the next attempt clears it too.
      await Promise.all(references.map((reference) => leftover.remove(reference)))
      this.#leftovers.shift()
    }
  }
}
