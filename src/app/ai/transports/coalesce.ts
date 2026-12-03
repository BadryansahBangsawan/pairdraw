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
  // Set once the chat can receive nothing more: it cancelled, or the source ended or failed.
  let closed = false
  const disarm = (): void => {
    if (timer !== undefined) clearTimeout(timer)
    timer = undefined
  }
  /** Adjacent deltas of one block become one chunk; everything else keeps its place. */
  const merge = (chunks: UIMessageChunk[]): UIMessageChunk[] => {
    const merged: UIMessageChunk[] = []
    for (const chunk of chunks) {
      const last = merged.at(-1)
      // A signature or other provider metadata belongs to one delta; merging either side of it
      // would drop or move it, so a delta that carries any is sent on its own.
      if (
        last &&
        isDelta(last) &&
        isDelta(chunk) &&
        last.type === chunk.type &&
        last.id === chunk.id &&
        last.providerMetadata == null &&
        chunk.providerMetadata == null
      ) {
        merged[merged.length - 1] = { ...last, ...chunk, delta: last.delta + chunk.delta }
      } else {
        merged.push(chunk)
      }
    }
    return merged
  }
  return new ReadableStream<UIMessageChunk>({
    start(controller) {
      /** `desiredSize` is null once the chat cancelled or the stream ended; nothing takes more. */
      const enqueue = (chunk: UIMessageChunk): boolean => {
        if (controller.desiredSize === null) {
          closed = true
          return false
        }
        controller.enqueue(chunk)
        return true
      }
      const flush = (): void => {
        disarm()
        if (closed || buffer.length === 0) return
        const chunks = merge(buffer)
        buffer = []
        for (const chunk of chunks) if (!enqueue(chunk)) return
      }
      const finish = (): void => {
        flush()
        if (closed) return
        closed = true
        if (controller.desiredSize !== null) controller.close()
      }
      const pump = async (): Promise<void> => {
        for (;;) {
          const next = await reader.read()
          if (closed) return
          if (next.done) {
            finish()
            return
          }
          buffer.push(next.value)
          if (isDelta(next.value)) timer ??= setTimeout(flush, waitMs)
          else flush()
        }
      }
      void pump().catch((error: unknown) => {
        if (closed) return
        // Whatever arrived before the failure is still the person's text; send it, then error.
        flush()
        closed = true
        if (controller.desiredSize !== null) controller.error(error)
      })
    },
    async cancel(reason) {
      closed = true
      disarm()
      buffer = []
      await reader.cancel(reason)
    }
  })
}
