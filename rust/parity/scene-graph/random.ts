/**
 * Parity driver for `packages/scene-graph/src/random.ts`: the helpers read
 * `crypto.getRandomValues`, so each call runs against a seeded byte stream (the same LCG the
 * Rust side uses) instead of the host's entropy.
 */
import { randomHex, randomIndex, randomInt } from '../../../packages/scene-graph/src/random.ts'

/** Runs `run` with `crypto.getRandomValues` filling from a seeded LCG. */
function withEntropy<T>(seed: number, run: () => T): T {
  let state = seed >>> 0
  const getRandomValues = <V extends ArrayBufferView>(view: V): V => {
    const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength)
    for (let i = 0; i < bytes.length; i++) {
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0
      bytes[i] = state >>> 24
    }
    return view
  }
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'crypto')
  Object.defineProperty(globalThis, 'crypto', {
    value: { getRandomValues },
    configurable: true,
    writable: true
  })
  try {
    return run()
  } finally {
    if (descriptor) Object.defineProperty(globalThis, 'crypto', descriptor)
    else Reflect.deleteProperty(globalThis, 'crypto')
  }
}

/** `randomHex(Number(bytesText))`. */
export function randomHexWith(bytesText: string, seed: number): string {
  return withEntropy(seed, () => randomHex(Number(bytesText)))
}

/** `randomInt()`. */
export function randomIntWith(seed: number): number {
  return withEntropy(seed, () => randomInt())
}

/** `randomIndex(Number(lengthText))`. */
export function randomIndexWith(lengthText: string, seed: number): number {
  return withEntropy(seed, () => randomIndex(Number(lengthText)))
}
