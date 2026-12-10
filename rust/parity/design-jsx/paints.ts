/**
 * Parity driver for the design JSX shader paints (ADR-024, update 2026-12-10; ADR-027): runs the
 * unchanged `shader` and `shaderSource` of `packages/design-jsx/src/paints.ts` with
 * `crypto.getRandomValues` seeded, so the paint's `randomHex(20)` image name is reproducible.
 *
 * For the length of one call only, `globalThis.crypto.getRandomValues` fills the bytes of the
 * array it is given from splitmix64 seeded with `seed`; the original is put back in a `finally`.
 *
 * splitmix64 (the Rust port in `rust/design-jsx-shader-rs/src/port.rs` is the same):
 *
 *     state = (state + 0x9E3779B97F4A7C15) mod 2^64
 *     z = state
 *     z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) mod 2^64
 *     z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) mod 2^64
 *     output z ^ (z >> 31)
 *
 * The state starts at `seed`. Each output fills the next 8 bytes, least significant byte first;
 * the bytes of an output a fill does not use are dropped, and the next fill in the same call
 * starts with a new output. `seed` must be a non-negative safe integer.
 */
import { shader, shaderSource } from '../../../packages/design-jsx/src/paints.ts'

const MASK = (1n << 64n) - 1n

/** A splitmix64 byte source seeded with `seed`. */
function seededFill(seed: number): <T extends ArrayBufferView>(array: T) => T {
  let state = BigInt(seed)
  const next = (): bigint => {
    state = (state + 0x9e3779b97f4a7c15n) & MASK
    let z = state
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & MASK
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & MASK
    return z ^ (z >> 31n)
  }
  return (array) => {
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    for (let at = 0; at < bytes.length; at += 8) {
      let word = next()
      for (let i = at; i < Math.min(at + 8, bytes.length); i++) {
        bytes[i] = Number(word & 0xffn)
        word >>= 8n
      }
    }
    return array
  }
}

/** Runs `call` with `crypto.getRandomValues` seeded from `seed`, then restores it. */
function withSeed<R>(seed: number, call: () => R): R {
  if (!Number.isSafeInteger(seed) || seed < 0) {
    throw new RangeError('seed must be a non-negative safe integer')
  }
  const random = globalThis.crypto
  const own = Object.hasOwn(random, 'getRandomValues')
  const saved = random.getRandomValues
  random.getRandomValues = seededFill(seed) as Crypto['getRandomValues']
  try {
    return call()
  } finally {
    if (own) random.getRandomValues = saved
    else Reflect.deleteProperty(random, 'getRandomValues')
  }
}

/** `shader(preset, options)` with seeded random bytes. */
export function seededShader(seed: number, preset: unknown, options: unknown): unknown {
  return withSeed(seed, () => shader(preset as Parameters<typeof shader>[0], options as Parameters<typeof shader>[1]))
}

/** `shaderSource(source, options)` with seeded random bytes. */
export function seededShaderSource(seed: number, source: unknown, options: unknown): unknown {
  return withSeed(seed, () =>
    shaderSource(source as string, options as Parameters<typeof shaderSource>[1])
  )
}
