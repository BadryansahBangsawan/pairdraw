import { afterEach, describe, expect, test, vi } from 'bun:test'
import { mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import {
  isDiscoveredServer,
  parseDiscoveryInfo,
  stopDiscoveredServer,
  type DiscoveryInfo
} from '@pairdraw/mcp/discovery'

// A package's `imports` cannot leave its folder, so this mirrors tests/helpers/fetch.ts: Bun's
// global fetch carries `preconnect`, which a stub needs to satisfy `typeof fetch`.
function fetchStub(
  handler: (input: string | URL | Request, init?: BunFetchRequestInit) => Promise<Response>
): typeof fetch {
  return Object.assign(handler, { preconnect: fetch.preconnect })
}

const VALID = {
  pid: 4242,
  socketPath: '/tmp/pairdraw.sock',
  httpPort: 7600,
  authRequired: true,
  authToken: 'token',
  version: '1.0.0',
  startedAt: '2026-01-01T00:00:00.000Z'
}

describe('parseDiscoveryInfo', () => {
  test('defaults disabledTools to an empty list and the scope to the document', () => {
    expect(parseDiscoveryInfo(JSON.stringify(VALID))).toEqual({
      ...VALID,
      disabledTools: [],
      scope: 'document'
    })
    expect(
      parseDiscoveryInfo(JSON.stringify({ ...VALID, disabledTools: ['eval'], scope: 'selection' }))
    ).toEqual({ ...VALID, disabledTools: ['eval'], scope: 'selection' })
  })

  test.each([
    ['malformed JSON', '{not json'],
    ['a non-object', '[]'],
    ['a non-string token', JSON.stringify({ ...VALID, authToken: 42 })],
    ['an empty socket path', JSON.stringify({ ...VALID, socketPath: '' })],
    ['an out-of-range port', JSON.stringify({ ...VALID, httpPort: 70_000 })],
    ['a non-positive pid', JSON.stringify({ ...VALID, pid: 0 })],
    ['non-string disabled tools', JSON.stringify({ ...VALID, disabledTools: [1] })]
  ])('rejects %s', (_label, raw) => {
    expect(parseDiscoveryInfo(raw)).toBeNull()
  })
})

/** The discovery info a healthy server writes, with fields a test can change. */
function discovered(overrides: Partial<DiscoveryInfo> = {}): DiscoveryInfo {
  return { ...VALID, disabledTools: [], scope: 'document', ...overrides }
}

describe('isDiscoveredServer', () => {
  afterEach(() => vi.restoreAllMocks())

  test('refuses a PID the discovery file does not name', async () => {
    expect(await isDiscoveredServer(1, discovered())).toBe(false)
  })

  test('matches the server answering the recorded port with the recorded version', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(
        JSON.stringify({
          status: 'ok',
          version: VALID.version,
          authRequired: true,
          agentSessionEvents: true,
          tools: []
        }),
        { status: 200 }
      )
    )
    expect(await isDiscoveredServer(VALID.pid, discovered())).toBe(true)
    fetchMock.mockResolvedValue(
      new Response(JSON.stringify({ status: 'ok', version: '0.9.0' }), { status: 200 })
    )
    expect(await isDiscoveredServer(VALID.pid, discovered())).toBe(false)
  })

  test('refuses a socket-only entry, which cannot prove identity over HTTP', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch')
    expect(await isDiscoveredServer(VALID.pid, discovered({ httpPort: 0 }))).toBe(false)
    expect(fetchMock).not.toHaveBeenCalled()
  })

  test('rejects a foreign server that answers only status and version', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(JSON.stringify({ status: 'ok', version: VALID.version }), { status: 200 })
    )
    expect(await isDiscoveredServer(VALID.pid, discovered())).toBe(false)
  })

  test('authenticates the health check and rejects a wrong token', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async (_input, init) => {
        const authorization = new Headers(init?.headers).get('authorization')
        if (authorization !== `Bearer ${VALID.authToken}`) return new Response('', { status: 401 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: VALID.version,
            authRequired: true,
            agentSessionEvents: true,
            tools: []
          }),
          { status: 200 }
        )
      })
    )
    expect(await isDiscoveredServer(VALID.pid, discovered())).toBe(true)
    expect(fetchMock).toHaveBeenCalledWith(
      `http://127.0.0.1:${VALID.httpPort}/health`,
      expect.objectContaining({ headers: { Authorization: `Bearer ${VALID.authToken}` } })
    )
    expect(await isDiscoveredServer(VALID.pid, discovered({ authToken: 'another-token' }))).toBe(
      false
    )
  })

  test('refuses an entry that needs auth but carries no token', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch')
    expect(await isDiscoveredServer(VALID.pid, discovered({ authToken: null }))).toBe(false)
    expect(fetchMock).not.toHaveBeenCalled()
  })

  test('requires the authenticated payload to carry the tools list', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(
        JSON.stringify({
          status: 'ok',
          version: VALID.version,
          authRequired: true,
          agentSessionEvents: true
        }),
        { status: 200 }
      )
    )
    expect(await isDiscoveredServer(VALID.pid, discovered())).toBe(false)
  })

  test('refuses to stop a PID Pairdraw’s discovery file does not name', async () => {
    const directory = await mkdtemp(join(tmpdir(), 'pairdraw-stop-'))
    const discoveryPath = join(directory, 'mcp.json')
    await writeFile(discoveryPath, JSON.stringify({ ...VALID, pid: process.pid, version: '1.0.0' }))
    const previous = process.env.PAIRDRAW_MCP_DISCOVERY_PATH
    process.env.PAIRDRAW_MCP_DISCOVERY_PATH = discoveryPath
    try {
      expect(await stopDiscoveredServer(process.pid + 1)).toBe(false)
    } finally {
      if (previous === undefined) delete process.env.PAIRDRAW_MCP_DISCOVERY_PATH
      else process.env.PAIRDRAW_MCP_DISCOVERY_PATH = previous
      await rm(directory, { recursive: true, force: true })
    }
  })
})
