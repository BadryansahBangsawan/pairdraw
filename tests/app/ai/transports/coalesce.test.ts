import { expect, test } from 'bun:test'

import type { UIMessageChunk } from 'ai'

import { coalesceDeltaStream } from '@/app/ai/transports/coalesce'

type Chunk = UIMessageChunk

/** A stream that opens with `chunks`, then stays quiet until the test closes it. */
function heldStream(chunks: Chunk[]): {
  stream: ReadableStream<Chunk>
  close: () => void
  cancelled: () => boolean
} {
  let cancelled = false
  let controller: ReadableStreamDefaultController<Chunk>
  const stream = new ReadableStream<Chunk>({
    start(value) {
      controller = value
      for (const chunk of chunks) controller.enqueue(chunk)
    },
    cancel() {
      cancelled = true
    }
  })
  return {
    stream,
    close: () => controller.close(),
    cancelled: () => cancelled
  }
}

async function readChunks(stream: ReadableStream<Chunk>): Promise<Chunk[]> {
  const reader = stream.getReader()
  const values: Chunk[] = []
  try {
    for (;;) {
      const next = await reader.read()
      if (next.done) return values
      values.push(next.value)
    }
  } finally {
    reader.releaseLock()
  }
}

async function firstChunk(stream: ReadableStream<Chunk>): Promise<Chunk> {
  const reader = stream.getReader()
  try {
    const next = await reader.read()
    if (next.done) throw new Error('The stream ended before its first chunk')
    return next.value
  } finally {
    reader.releaseLock()
  }
}

test('adjacent text deltas reach the chat as one update', async () => {
  const { stream, close } = heldStream([
    { type: 'text-start', id: 'reply' },
    { type: 'text-delta', id: 'reply', delta: 'Hel' },
    { type: 'text-delta', id: 'reply', delta: 'lo' },
    { type: 'text-delta', id: 'reply', delta: ' there' },
    { type: 'text-end', id: 'reply' }
  ])
  close()
  const chunks = await readChunks(coalesceDeltaStream(stream, 10))
  expect(chunks.map((chunk) => chunk.type)).toEqual(['text-start', 'text-delta', 'text-end'])
  const delta = chunks[1]
  if (delta?.type !== 'text-delta') throw new Error('expected the merged text delta')
  expect(delta.delta).toBe('Hello there')
})

test('a reasoning delta and a text delta stay separate updates', async () => {
  const { stream, close } = heldStream([
    { type: 'reasoning-delta', id: 'thought', delta: 'Looking' },
    { type: 'text-delta', id: 'reply', delta: 'Done' }
  ])
  close()
  const chunks = await readChunks(coalesceDeltaStream(stream, 10))
  expect(chunks).toHaveLength(2)
  const [reasoning, text] = chunks
  if (reasoning?.type !== 'reasoning-delta' || text?.type !== 'text-delta')
    throw new Error('expected one reasoning delta and one text delta')
  expect(reasoning.delta).toBe('Looking')
  expect(text.delta).toBe('Done')
})

test('deltas flush when the window ends even if the provider is still quiet', async () => {
  const { stream } = heldStream([
    { type: 'text-delta', id: 'reply', delta: 'One ' },
    { type: 'text-delta', id: 'reply', delta: 'two' }
  ])
  const reader = coalesceDeltaStream(stream, 20).getReader()
  try {
    const next = await reader.read()
    expect(next.value?.type).toBe('text-delta')
    if (next.value?.type !== 'text-delta') throw new Error('expected a text delta')
    expect(next.value.delta).toBe('One two')
  } finally {
    await reader.cancel()
  }
})

test('a tool call is not held back by the delta window', async () => {
  const { stream, close } = heldStream([
    { type: 'tool-input-start', toolCallId: 'call-1', toolName: 'update_node' }
  ])
  const startedAt = performance.now()
  const chunk = await firstChunk(coalesceDeltaStream(stream, 500))
  expect(chunk.type).toBe('tool-input-start')
  expect(performance.now() - startedAt).toBeLessThan(250)
  close()
})

test('cancelling the chat stream cancels the provider stream', async () => {
  const { stream, cancelled } = heldStream([{ type: 'text-delta', id: 'reply', delta: 'x' }])
  const reader = coalesceDeltaStream(stream, 500).getReader()
  await reader.cancel()
  expect(cancelled()).toBe(true)
})
