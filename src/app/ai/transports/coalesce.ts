import type { UIMessageChunk } from 'ai'

/** How long streamed deltas may gather before the chat sees them, in milliseconds. */
const STREAM_COALESCE_MS = 50

type DeltaChunk = Extract<UIMessageChunk, { type: 'text-delta' | 'reasoning-delta' }>

function isDelta(chunk: UIMessageChunk): chunk is DeltaChunk {
  return chunk.type === 'text-delta' || chunk.type === 'reasoning-delta'
}

/**
 * Merges a window of streamed deltas into one chunk, so a long reply reaches the chat a few times
 * a frame instead of once per token: each update re-parses and re-renders the whole growing
 * message. Boundaries and tool calls pass through at once, so no step waits on the window.
 */
export function coalesceDeltaStream(
  source: ReadableStream<UIMessageChunk>,
  waitMs = STREAM_COALESCE_MS
): ReadableStream<UIMessageChunk> {
  const reader = source.getReader()
  let buffer: UIMessageChunk[] = []
  let timer: ReturnType<typeof setTimeout> | undefined
  let settled = false
  const disarm = (): void => {
    if (timer !== undefined) clearTimeout(timer)
    timer = undefined
  }
  /** Adjacent deltas of one block become one chunk; everything else keeps its place. */
  const merged = (): UIMessageChunk[] => {
    const chunks: UIMessageChunk[] = []
    for (const chunk of buffer) {
      const last = chunks.at(-1)
      if (
        last &&
        isDelta(last) &&
        isDelta(chunk) &&
        last.type === chunk.type &&
        last.id === chunk.id
      ) {
        chunks[chunks.length - 1] = { ...last, ...chunk, delta: last.delta + chunk.delta }
      } else {
        chunks.push(chunk)
      }
    }
    return chunks
  }
  return new ReadableStream<UIMessageChunk>({
    start(controller) {
      const flush = (): void => {
        disarm()
        if (buffer.length === 0) return
        const chunks = merged()
        buffer = []
        for (const chunk of chunks) controller.enqueue(chunk)
      }
      const pump = async (): Promise<void> => {
        for (;;) {
          const next = await reader.read()
          if (settled) return
          if (next.done) break
          buffer.push(next.value)
          if (isDelta(next.value)) timer ??= setTimeout(flush, waitMs)
          else flush()
        }
        settled = true
        flush()
        controller.close()
      }
      void pump().catch((error: unknown) => {
        if (settled) return
        settled = true
        disarm()
        controller.error(error)
      })
    },
    async cancel(reason) {
      settled = true
      disarm()
      buffer = []
      await reader.cancel(reason)
    }
  })
}
