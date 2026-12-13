// Pins `crypto.getRandomValues` for the recordings of `randomHex` (comments' reply ids): every
// buffer fills with the sequence 0x01, 0x02, ... wrapping at 0xff, and the Rust port under
// `PAIRDRAW_PIN_RANDOM=1` fills its buffers the same way. Record-only; nothing else changes.
//
//     --node-arg="--import=$PWD/rust/parity/random/load.mjs"
const real = globalThis.crypto
const fill = (buffer) => {
  for (let i = 0; i < buffer.length; i++) buffer[i] = (i + 1) & 0xff
  return buffer
}
Object.defineProperty(Object.getPrototypeOf(real), 'getRandomValues', {
  value: fill,
  configurable: true,
  writable: true
})
