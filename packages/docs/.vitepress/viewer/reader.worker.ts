/// <reference lib="webworker" />
import type { Answer, Question } from './reader'

/** What the Rust reader exports (`rust/site-viewer/src/ffi.rs`). */
interface Reader {
  memory: WebAssembly.Memory
  take: (length: number) => number
  ask: (question: number) => number
  answer: () => number
}

declare const self: DedicatedWorkerGlobalScope

/** The most memory the reader may take is 1 GB (`rust/site-viewer/build.sh`); near it, it is full. */
const FULL = 0.9 * 1024 ** 3

let reader: Reader | null = null

function isReader(exports: object): exports is Reader {
  return 'memory' in exports && 'take' in exports && 'ask' in exports && 'answer' in exports
}

function load(code: WebAssembly.Module): void {
  const instance = new WebAssembly.Instance(code)
  if (!isReader(instance.exports)) throw new Error('This is not the reader')
  reader = instance.exports
}

function ask(from: Reader, question: string, bytes: Uint8Array): string {
  const asked = new TextEncoder().encode(question)
  const at = from.take(asked.length + bytes.length)
  // Each call may move the memory, so its buffer is read anew.
  const input = new Uint8Array(from.memory.buffer, at, asked.length + bytes.length)
  input.set(asked)
  input.set(bytes, asked.length)
  const length = from.ask(asked.length)
  const text = new TextDecoder().decode(
    new Uint8Array(from.memory.buffer, from.answer(), Math.abs(length))
  )
  if (length < 0) throw new Error(text)
  return text
}

self.onmessage = (event: MessageEvent<Question>) => {
  const { id, name, argument, bytes, code } = event.data
  let answer: Answer
  try {
    if (code) {
      load(code)
      answer = { id, value: null }
    } else {
      if (!reader) throw new Error('The reader is not loaded')
      const value = JSON.parse(ask(reader, `${name} ${argument}`, bytes ?? new Uint8Array()))
      // A picture may hold megabytes of photos; as a blob the page need not copy them.
      if (value?.svg) value.svg = new Blob([value.svg], { type: 'image/svg+xml' })
      answer = { id, value }
    }
  } catch (error) {
    // A trap leaves the reader in an unknown state; the page ends this worker then.
    answer = {
      id,
      error: error instanceof Error ? error.message : String(error),
      full: (reader?.memory.buffer.byteLength ?? 0) > FULL,
      broken: error instanceof WebAssembly.RuntimeError || error instanceof RangeError
    }
  }
  self.postMessage(answer, { transfer: [] })
}
