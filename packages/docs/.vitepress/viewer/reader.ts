import type { Layer } from './layers'
// oxlint-disable-next-line import/default -- Vite gives `?worker` its default export
import ReaderWorker from './reader.worker.ts?worker&inline'
import wasm from './site-viewer.wasm?url'

export interface Question {
  id: number
  name: string
  argument: string
  bytes?: Uint8Array
  /** The reader's code, with the first question. */
  code?: WebAssembly.Module
}

export type Answer =
  | { id: number; value: unknown }
  | { id: number; error: string; broken: boolean; full: boolean }

let code: Promise<WebAssembly.Module> | undefined

/**
 * The reader's code, fetched once. Every reader starts from it, so after the first file another
 * one opens without the network.
 */
export function readerCode(): Promise<WebAssembly.Module> {
  code ??= WebAssembly.compileStreaming(fetch(wasm)).catch((error: unknown) => {
    code = undefined
    throw error
  })
  return code
}

/** The file needs more memory than the reader may take. */
export class TooHeavyError extends Error {
  override name = 'TooHeavyError'
}

export interface PageLayers {
  layers: Layer[]
  /** Font families the file names and does not carry the letters of. */
  missing: string[]
}

export interface Picture {
  x: number
  y: number
  svg: Blob
}

export interface Details {
  name: string
  width: number
  height: number
  color: { hex: string; alpha: number; name: string | null } | null
  corners: string | null
  css: string
}

/** Reads a file in a worker of its own. Nothing it is given leaves the tab. */
export class FileReaderClient {
  #worker: Worker
  #next = 0
  #waiting = new Map<
    number,
    { resolve: (value: unknown) => void; reject: (error: Error) => void }
  >()

  constructor(module: WebAssembly.Module) {
    this.#worker = new ReaderWorker()
    this.#worker.onmessage = (event: MessageEvent<Answer>) => {
      const answer = event.data
      const asked = this.#waiting.get(answer.id)
      this.#waiting.delete(answer.id)
      if ('error' in answer) {
        asked?.reject(new (answer.broken && answer.full ? TooHeavyError : Error)(answer.error))
        if (answer.broken) this.close()
      } else asked?.resolve(answer.value)
    }
    this.#worker.onerror = (event) => this.#fail(new Error(event.message || 'The reader stopped'))
    this.#worker.postMessage(
      {
        id: -1,
        name: 'load',
        argument: '',
        code: module
      } satisfies Question,
      { transfer: [] }
    )
  }

  #fail(error: Error): void {
    for (const asked of this.#waiting.values()) asked.reject(error)
    this.#waiting.clear()
  }

  #ask(name: string, argument: string, bytes?: Uint8Array): Promise<unknown> {
    const question: Question = { id: this.#next++, name, argument, bytes }
    return new Promise((resolve, reject) => {
      this.#waiting.set(question.id, { resolve, reject })
      this.#worker.postMessage(question, bytes ? [bytes.buffer] : [])
    })
  }

  async open(kind: string, bytes: Uint8Array): Promise<{ id: string; name: string }[]> {
    const { pages } = (await this.#ask('open', kind, bytes)) as {
      pages: { id: string; name: string }[]
    }
    return pages
  }

  async page(id: string): Promise<PageLayers> {
    return (await this.#ask('page', id)) as PageLayers
  }

  async picture(id: string): Promise<Picture | null> {
    return (await this.#ask('picture', id)) as Picture | null
  }

  async inspect(id: string): Promise<Details> {
    return (await this.#ask('inspect', id)) as Details
  }

  close(): void {
    this.#worker.terminate()
    this.#fail(new Error('The reader is closed'))
  }
}
