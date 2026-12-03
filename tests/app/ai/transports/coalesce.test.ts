import { expect, test } from 'bun:test'

import type { UIMessageChunk } from 'ai'

import { coalesceDeltaStream } from '@/app/ai/transports/coalesce'

type Chunk = UIMessageChunk
type ProviderMetadata = NonNullable<
  Extract<UIMessageChunk, { type: 'text-delta' }>['providerMetadata']
>

/** A stream that opens with `chunks`, then stays quiet until the test closes it. */
function heldStream(chunks: Chunk[]): {
  stream: ReadableStream<Chunk>
  close: () => void
  fail: (error: Error) => void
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
    fail: (error) => controller.error(error),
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

test('deltas carrying provider metadata are never merged away', async () => {
  const signature: ProviderMetadata = {
    openai: { reasoningId: 'reasoning-1', signature: 'sig-abc' }
  }
  const { stream, close } = heldStream([
    { type: 'reasoning-delta', id: 'thought', delta: 'Looking' },
    { type: 'reasoning-delta', id: 'thought', delta: ' closer', providerMetadata: signature },
    { type: 'reasoning-delta', id: 'thought', delta: ' still' }
  ])
  close()
  const chunks = await readChunks(coalesceDeltaStream(stream, 10))
  expect(chunks).toHaveLength(3)
  const signed = chunks[1]
  if (signed?.type !== 'reasoning-delta') throw new Error('expected the signed reasoning delta')
  expect(signed.providerMetadata).toEqual(signature)
})

test('a signed delta does not absorb the delta after it', async () => {
  const signature: ProviderMetadata = { anthropic: { signature: 'sig-xyz' } }
  const { stream, close } = heldStream([
    { type: 'text-delta', id: 'reply', delta: 'one', providerMetadata: signature },
    { type: 'text-delta', id: 'reply', delta: ' two' }
  ])
  close()
  const chunks = await readChunks(coalesceDeltaStream(stream, 10))
  expect(chunks).toHaveLength(2)
  const [signed, plain] = chunks
  if (signed?.type !== 'text-delta' || plain?.type !== 'text-delta')
    throw new Error('expected two text deltas')
  expect(signed.providerMetadata).toEqual(signature)
  expect(plain.delta).toBe(' two')
})

test('deltas received before an upstream error reach the chat, then the error', async () => {
  const { stream, fail } = heldStream([
    { type: 'text-delta', id: 'reply', delta: 'Hel' },
    { type: 'text-delta', id: 'reply', delta: 'lo' }
  ])
  const reader = coalesceDeltaStream(stream, 500).getReader()
  await new Promise((resolve) => {
    setTimeout(resolve, 20)
  })
  fail(new Error('provider stopped'))
  const next = await reader.read()
  expect(next.value?.type).toBe('text-delta')
  if (next.value?.type !== 'text-delta') throw new Error('expected the buffered text')
  expect(next.value.delta).toBe('Hello')
  let caught: unknown
  try {
    await reader.read()
  } catch (error) {
    caught = error
  }
  expect((caught as Error).message).toBe('provider stopped')
})

test('cancelling while deltas are buffered does not throw from the flush timer', async () => {
  const { stream, cancelled } = heldStream([{ type: 'text-delta', id: 'reply', delta: 'a' }])
  const reader = coalesceDeltaStream(stream, 20).getReader()
  await new Promise((resolve) => {
    setTimeout(resolve, 5)
  })
  await reader.cancel()
  // The window's flush fires after the cancel; it must not enqueue into a cancelled stream.
  await new Promise((resolve) => {
    setTimeout(resolve, 40)
  })
  expect(cancelled()).toBe(true)
})

test('an upstream failure after the chat cancelled is swallowed', async () => {
  const { stream, fail } = heldStream([{ type: 'text-delta', id: 'reply', delta: 'a' }])
  const reader = coalesceDeltaStream(stream, 500).getReader()
  await new Promise((resolve) => {
    setTimeout(resolve, 10)
  })
  await reader.cancel()
  fail(new Error('late failure'))
  await new Promise((resolve) => {
    setTimeout(resolve, 10)
  })
})
