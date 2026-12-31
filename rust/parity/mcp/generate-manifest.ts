import { mkdir, writeFile } from 'node:fs/promises'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { InMemoryTransport, createConsolidatedServer } from './shim.ts'

interface TransportLike {
  onmessage?: (message: Record<string, unknown>) => void
  onerror?: (error: Error) => void
  onclose?: () => void
  start(): Promise<void>
  send(message: Record<string, unknown>): Promise<void>
  close(): Promise<void>
}

export class InMemoryJsonRpcClient {
  private nextId = 1
  private pending = new Map<
    number,
    { resolve: (val: Record<string, unknown>) => void; reject: (err: Error) => void }
  >()
  private transport: TransportLike

  constructor(transport: TransportLike) {
    this.transport = transport
    this.transport.onmessage = (msg) => {
      const id = msg.id
      if (typeof id === 'number' && this.pending.has(id)) {
        const entry = this.pending.get(id)!
        this.pending.delete(id)
        entry.resolve(msg)
      }
    }
  }

  async start(): Promise<void> {
    await this.transport.start()
  }

  async request(method: string, params?: Record<string, unknown>): Promise<Record<string, unknown>> {
    const id = this.nextId++
    const promise = new Promise<Record<string, unknown>>((res, rej) => {
      this.pending.set(id, { resolve: res, reject: rej })
    })
    await this.transport.send({
      jsonrpc: '2.0',
      id,
      method,
      ...(params !== undefined ? { params } : {})
    })
    return promise
  }

  async notify(method: string, params?: Record<string, unknown>): Promise<void> {
    await this.transport.send({
      jsonrpc: '2.0',
      method,
      ...(params !== undefined ? { params } : {})
    })
  }

  async close(): Promise<void> {
    await this.transport.close()
  }
}

export async function generateManifest(filesystemEnabled = true): Promise<Record<string, unknown>> {
  const server = createConsolidatedServer({
    filesystemEnabled,
    scope: 'document',
    runtime: {}
  })
  const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair() as [
    TransportLike,
    TransportLike
  ]
  const client = new InMemoryJsonRpcClient(clientTransport)
  await server.connect(serverTransport)
  await client.start()

  const initResp = await client.request('initialize', {
    protocolVersion: '2025-11-25',
    capabilities: {},
    clientInfo: { name: 'pairdraw-oracle', version: '1.0.0' }
  })
  await client.notify('notifications/initialized')
  const listResp = await client.request('tools/list', {})

  await client.close()
  await server.close()

  return {
    initialize: initResp.result,
    tools: (listResp.result as { tools: unknown[] }).tools
  }
}

/** Core describes its tools by the names of the command line, which agents of this server do not have. */
const SERVER_NAMES: [string, string][] = [
  ['Use get_reactions to read them back.', 'Read them back with the reactions view of get_node.'],
  ['so get_reactions reads it back', 'so get_node reads it back'],
  ['A CSS gradient string from get_css, e.g.', 'A CSS gradient string from get_code, e.g.']
]

function withServerNames(manifest: string): string {
  return SERVER_NAMES.reduce((text, [core, server]) => text.replaceAll(core, server), manifest)
}

if (fileURLToPath(import.meta.url) === resolve(process.argv[1] ?? '')) {
  const outPath = resolve(
    process.argv[2] ??
      fileURLToPath(new URL('../../mcp-cases/manifest.json', import.meta.url))
  )
  const manifest = await generateManifest(true)
  await mkdir(dirname(outPath), { recursive: true })
  await writeFile(outPath, `${withServerNames(JSON.stringify(manifest, null, 2))}\n`, 'utf8')
  const tools = manifest.tools as { name: string }[]
  console.log(`Wrote ${outPath} (${tools.length} tools)`)
}
