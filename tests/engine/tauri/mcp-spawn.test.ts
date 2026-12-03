import { afterEach, describe, expect, test, vi } from 'bun:test'

import {
  getAutomationAuthToken,
  getAutomationHealthFailure,
  getAutomationStartupFailure,
  readAutomationHealth,
  spawnMCPIfNeeded
} from '@/app/automation/mcp/spawn'
import { diagnostics } from '@/app/diagnostics'

import { fetchStub } from '#tests/helpers/fetch'
import { saveGlobals } from '#tests/helpers/global-state'
import { clearTauriMocks, installTauriMockWindow, mockTauriIPC } from '#tests/helpers/tauri/mocks'

const DISCOVERY_PATH = '/mock/home/.pairdraw/mcp.json'
const DISCOVERY_INFO = {
  pid: 1234,
  socketPath: '/mock/home/.pairdraw/mcp.sock',
  httpPort: 7600,
  authRequired: true,
  authToken: 'discovery-token',
  version: '0.0.0-test',
  startedAt: new Date().toISOString()
}
const DISCOVERY_JSON = JSON.stringify(DISCOVERY_INFO)

const restoreGlobals = saveGlobals('window', 'navigator', 'location')

afterEach(async () => {
  await clearTauriMocks()
  vi.restoreAllMocks()
  restoreGlobals()
})

describe('MCP health probe diagnostics', () => {
  test('records a rejected token separately from an unreachable server', async () => {
    installTauriMockWindow()
    const reject = vi
      .spyOn(globalThis, 'fetch')
      .mockResolvedValue(new Response('', { status: 401 }))

    await expect(readAutomationHealth('stale-token')).resolves.toBeNull()
    expect(getAutomationHealthFailure()).toEqual({ code: 'rejected', detail: 'HTTP 401' })

    reject.mockResolvedValue(new Response('', { status: 500 }))
    await expect(readAutomationHealth('stale-token')).resolves.toBeNull()
    expect(getAutomationHealthFailure()).toEqual({ code: 'malformed', detail: 'HTTP 500' })

    reject.mockRejectedValue(new Error('connection refused'))
    await expect(readAutomationHealth('stale-token')).resolves.toBeNull()
    expect(getAutomationHealthFailure()).toEqual({
      code: 'unreachable',
      detail: expect.any(String)
    })
  })

  test('records an unexpected health payload and clears the failure on success', async () => {
    installTauriMockWindow()
    const fetchMock = vi
      .spyOn(globalThis, 'fetch')
      .mockResolvedValue(new Response(JSON.stringify({ unexpected: true }), { status: 200 }))

    await expect(readAutomationHealth()).resolves.toBeNull()
    expect(getAutomationHealthFailure()).toEqual({ code: 'malformed', detail: 'HTTP 200' })

    fetchMock.mockResolvedValue(
      new Response(JSON.stringify({ status: 'ok', version: '0.0.0-test' }), { status: 200 })
    )
    await expect(readAutomationHealth()).resolves.toMatchObject({ status: 'ok' })
    expect(getAutomationHealthFailure()).toBeNull()
  })
})

describe('Tauri MCP spawning', () => {
  test('retains an early startup failure for MCP-dependent features', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'Win32', userAgent: 'Windows' }
    })

    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 404 }))
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:fs|exists') return false
      if (cmd === 'plugin:shell|spawn') {
        const onEvent = (args as { onEvent: { onmessage: (event: unknown) => void } }).onEvent
          .onmessage
        queueMicrotask(() => {
          onEvent({
            event: 'Stderr',
            payload: Array.from(
              new TextEncoder().encode('El sistema no puede encontrar el archivo especificado.')
            )
          })
          onEvent({ event: 'Terminated', payload: { code: 1, signal: null } })
        })
        return 88
      }
      return null
    })

    expect(await spawnMCPIfNeeded()).toBeNull()
    expect(getAutomationAuthToken()).rejects.toThrow('MCP server exited before startup completed')
    expect(getAutomationStartupFailure()).toMatchObject({
      code: 'exited',
      detail: expect.stringContaining('code=')
    })
  })

  test('retains unexpected spawn errors for MCP-dependent features', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 404 }))
    await mockTauriIPC((cmd) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:fs|exists') return false
      if (cmd === 'plugin:shell|spawn') throw new Error('shell permission denied')
      return null
    })

    expect(await spawnMCPIfNeeded()).toBeNull()
    expect(getAutomationAuthToken()).rejects.toThrow('shell permission denied')
    expect(getAutomationStartupFailure()).toMatchObject({ code: 'permission-denied' })
  })

  test('retains a language-independent missing executable diagnostic', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 404 }))
    await mockTauriIPC((cmd) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:fs|exists') return false
      if (cmd === 'mcp_lookup')
        return { available: false, path: null, searched: ['/usr/local/bin', '/mock/home/.bun/bin'] }
      return null
    })

    expect(await spawnMCPIfNeeded()).toBeNull()
    expect(getAutomationAuthToken()).rejects.toThrow('MCP automation is not installed')
    expect(getAutomationStartupFailure()).toMatchObject({
      code: 'not-installed',
      // The searched directories let a report show where the app looked.
      detail: expect.stringContaining('/mock/home/.bun/bin')
    })
  })

  test('reports an older running server as outdated with the install command for this app', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () =>
        Response.json({
          status: 'ok',
          version: '0.15.1',
          installCommand: 'npm i -g @pairdraw/mcp@0.15.1'
        })
      )
    )
    await mockTauriIPC((cmd) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:fs|exists') return true
      return null
    })

    expect(await spawnMCPIfNeeded()).toBeNull()
    expect(getAutomationStartupFailure()).toEqual({ code: 'outdated', detail: '0.15.1' })
    // The old server names its own version; the fix must name this app's.
    const error = await getAutomationAuthToken().catch((reason: unknown) => reason)
    expect(error).toBeInstanceOf(Error)
    expect(String(error)).toContain('npm i -g @pairdraw/mcp@0.0.0-test')
    expect(String(error)).not.toContain('@pairdraw/mcp@0.15.1')
  })

  test('spawns MCP server with shell plugin when health check is missing', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel' }
    })

    let healthChecks = 0
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        healthChecks += 1
        if (healthChecks === 1) return new Response('', { status: 404 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: '0.0.0-test',
            authRequired: true,
            discoveryPath: DISCOVERY_PATH
          }),
          { status: 200 }
        )
      })
    )

    const spawned: { onEvent: ((event: unknown) => void) | null } = { onEvent: null }
    const calls: Array<{ cmd: string; args: unknown }> = []
    await mockTauriIPC((cmd, args) => {
      calls.push({ cmd, args })
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:shell|spawn') {
        expect(args).toMatchObject({
          program: 'pairdraw-mcp-http',
          args: [],
          options: {
            env: {
              PORT: '7600',
              PAIRDRAW_MCP_AUTH_TOKEN: expect.any(String),
              PAIRDRAW_MCP_CORS_ORIGIN: 'tauri://localhost',
              PAIRDRAW_MCP_TCP: '1',
              PAIRDRAW_MCP_ROOT: '/mock/home',
              PAIRDRAW_MCP_APP_TIMEOUT_MS: '30000',
              PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE: '1'
            }
          }
        })
        spawned.onEvent = (
          args as { onEvent: { onmessage: (event: unknown) => void } }
        ).onEvent.onmessage
        return 77
      }
      const pathArg = (args as { path?: string })?.path
      if (cmd === 'plugin:fs|exists') {
        return pathArg === DISCOVERY_PATH
      }
      if (cmd === 'plugin:fs|read_text_file') {
        // Only return discovery data when reading the expected discovery path
        if (pathArg === DISCOVERY_PATH) return new TextEncoder().encode(DISCOVERY_JSON)
        return null
      }
      // Handle homeDir() IPC call from resolveTauriHomeDir
      if (cmd === 'plugin:path|resolve_directory') {
        return '/mock/home'
      }
      return null
    })

    const handle = await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 })
    await expect(getAutomationAuthToken()).resolves.toBe('discovery-token')
    spawned.onEvent?.({ event: 'Stderr', payload: [119, 97, 114, 110] })
    handle?.disconnect()
    await Promise.resolve()

    expect(handle?.authToken).toBe('discovery-token')
    expect(calls.some((c) => c.cmd === 'plugin:shell|spawn')).toBe(true)
    expect(
      calls.some(
        (c) =>
          c.cmd === 'plugin:fs|read_text_file' &&
          (c.args as { path?: string })?.path === DISCOVERY_PATH
      )
    ).toBe(true)
    expect(calls.at(-1)).toEqual({ cmd: 'plugin:shell|kill', args: { cmd: 'killChild', pid: 77 } })
  })

  test('keeps waiting for a server that is slow to answer while its child runs', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'Win32', userAgent: 'Windows' }
    })

    let healthChecks = 0
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        healthChecks += 1
        // Slower than the five fixed tries the app used to allow.
        if (healthChecks <= 9) return new Response('', { status: 404 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: '0.0.0-test',
            authRequired: true,
            discoveryPath: DISCOVERY_PATH
          }),
          { status: 200 }
        )
      })
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:shell|spawn') return 77
      const pathArg = (args as { path?: string })?.path
      if (cmd === 'plugin:fs|exists') return pathArg === DISCOVERY_PATH
      if (cmd === 'plugin:fs|read_text_file')
        return pathArg === DISCOVERY_PATH ? new TextEncoder().encode(DISCOVERY_JSON) : null
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      return null
    })

    const handle = await spawnMCPIfNeeded({
      earlyExitMs: 5,
      healthPollMs: 5,
      healthDeadlineMs: 5000
    })
    expect(handle?.managed).toBe(true)
    expect(healthChecks).toBeGreaterThan(9)
  })

  test('reports a child that exits while the app waits as exited, not as a timeout', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 404 }))
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:fs|exists') return false
      if (cmd === 'plugin:shell|spawn') {
        const onEvent = (args as { onEvent: { onmessage: (event: unknown) => void } }).onEvent
          .onmessage
        // Past the early-exit window, before the deadline.
        setTimeout(() => onEvent({ event: 'Terminated', payload: { code: 3, signal: null } }), 40)
        return 88
      }
      return null
    })

    const handle = await spawnMCPIfNeeded({
      earlyExitMs: 5,
      healthPollMs: 5,
      healthDeadlineMs: 5000
    })
    expect(handle).toBeNull()
    expect(getAutomationStartupFailure()).toMatchObject({
      code: 'exited',
      detail: expect.stringContaining('code=3')
    })
  })

  test('records why an app-owned server exited after it came up', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    let healthChecks = 0
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        healthChecks += 1
        if (healthChecks === 1) return new Response('', { status: 404 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: '0.0.0-test',
            authRequired: true,
            discoveryPath: DISCOVERY_PATH
          }),
          { status: 200 }
        )
      })
    )

    const spawned: { onEvent: ((event: unknown) => void) | null } = { onEvent: null }
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:shell|spawn') {
        spawned.onEvent = (
          args as { onEvent: { onmessage: (event: unknown) => void } }
        ).onEvent.onmessage
        return 91
      }
      const pathArg = (args as { path?: string })?.path
      if (cmd === 'plugin:fs|exists') return pathArg === DISCOVERY_PATH
      if (cmd === 'plugin:fs|read_text_file') {
        return pathArg === DISCOVERY_PATH ? new TextEncoder().encode(DISCOVERY_JSON) : null
      }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      return null
    })

    const handle = await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 })
    expect(handle).not.toBeNull()
    const before = diagnostics.recent().length
    spawned.onEvent?.({ event: 'Terminated', payload: { code: 0, signal: null } })
    expect(diagnostics.recent().length).toBe(before + 1)
    expect(diagnostics.recent()[0]).toMatchObject({
      category: 'mcp',
      name: 'mcp.server.exited',
      level: 'warning',
      attributes: { code: 0, signal: null, intentional: false }
    })
    await handle?.disconnect()
  })

  test('stops a server left by a previous app version before starting the installed one', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const oldDiscovery = JSON.stringify({
      ...DISCOVERY_INFO,
      pid: 4242,
      version: '0.1.0'
    })
    let stopped = false
    let installed = false
    const spawns: { args: string[]; env?: Record<string, string> }[] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        if (installed) {
          return new Response(
            JSON.stringify({
              status: 'ok',
              version: '0.0.0-test',
              authRequired: true,
              discoveryPath: macDiscoveryPath
            }),
            { status: 200 }
          )
        }
        if (stopped) return new Response('', { status: 404 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: '0.1.0',
            authRequired: true,
            discoveryPath: macDiscoveryPath
          }),
          { status: 200 }
        )
      })
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as {
        path?: string
        args?: string[]
        options?: { env?: Record<string, string> }
        onEvent?: { onmessage: (event: unknown) => void }
      }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(oldDiscovery) : null
      }
      if (cmd === 'plugin:shell|spawn') {
        spawns.push({ args: raw.args ?? [], env: raw.options?.env })
        const onEvent = raw.onEvent?.onmessage
        if ((raw.args ?? []).includes('--stop')) {
          queueMicrotask(() => {
            stopped = true
            onEvent?.({ event: 'Terminated', payload: { code: 0, signal: null } })
          })
        } else {
          installed = true
        }
        return 100 + spawns.length
      }
      return null
    })

    const handle = await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 })
    expect(handle?.managed).toBe(true)
    expect(spawns).toHaveLength(2)
    expect(spawns[0].args).toEqual(expect.arrayContaining(['--stop', '4242']))
    expect(spawns[0].env).toMatchObject({
      PAIRDRAW_MCP_DISCOVERY_PATH: macDiscoveryPath,
      PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE: '1'
    })
    expect(getAutomationStartupFailure()).toBeNull()
    await handle?.disconnect()
  })

  test('replaces a server whose patch version differs from the installed one on launch', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const oldDiscovery = JSON.stringify({
      ...DISCOVERY_INFO,
      pid: 4242,
      version: '0.0.0-old'
    })
    let stopped = false
    let started = false
    const spawns: { args: string[]; env?: Record<string, string> }[] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        if (started) {
          return new Response(
            JSON.stringify({
              status: 'ok',
              version: '0.0.0-test',
              authRequired: true,
              discoveryPath: macDiscoveryPath
            }),
            { status: 200 }
          )
        }
        if (stopped) return new Response('', { status: 404 })
        return new Response(
          JSON.stringify({
            status: 'ok',
            version: '0.0.0-old',
            authRequired: true,
            discoveryPath: macDiscoveryPath
          }),
          { status: 200 }
        )
      })
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as {
        path?: string
        args?: string[]
        options?: { env?: Record<string, string> }
        onEvent?: { onmessage: (event: unknown) => void }
      }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(oldDiscovery) : null
      }
      if (cmd === 'plugin:shell|spawn') {
        spawns.push({ args: raw.args ?? [], env: raw.options?.env })
        const onEvent = raw.onEvent?.onmessage
        if ((raw.args ?? []).includes('--stop')) {
          queueMicrotask(() => {
            stopped = true
            onEvent?.({ event: 'Terminated', payload: { code: 0, signal: null } })
          })
        } else {
          started = true
        }
        return 100 + spawns.length
      }
      return null
    })

    const handle = await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 })
    expect(handle?.managed).toBe(true)
    expect(spawns).toHaveLength(2)
    expect(spawns[0].args).toEqual(expect.arrayContaining(['--stop', '4242']))
    expect(spawns[0].env).toMatchObject({
      PAIRDRAW_MCP_DISCOVERY_PATH: macDiscoveryPath,
      PAIRDRAW_MCP_EXIT_ON_STDIN_CLOSE: '1'
    })
    expect(spawns[1].args).not.toContain('--stop')
    expect(getAutomationStartupFailure()).toBeNull()
    await handle?.disconnect()
  })

  test('adopts a server already at the installed version on launch', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const discovery = JSON.stringify({ ...DISCOVERY_INFO, pid: 4242 })
    const spawns: string[][] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () =>
        Response.json({
          status: 'ok',
          version: '0.0.0-test',
          authRequired: true,
          discoveryPath: macDiscoveryPath
        })
      )
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as { path?: string; args?: string[] }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(discovery) : null
      }
      if (cmd === 'plugin:shell|spawn') spawns.push(raw.args ?? [])
      return null
    })

    const handle = await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 })
    expect(handle?.managed).toBe(false)
    expect(handle?.authToken).toBe('discovery-token')
    expect(spawns).toEqual([])
    expect(getAutomationStartupFailure()).toBeNull()
  })

  test('fails a restart when the server it must replace cannot be stopped', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const discovery = JSON.stringify({
      ...DISCOVERY_INFO,
      pid: 4242,
      version: '0.0.0-old'
    })
    const spawns: string[][] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () =>
        Response.json({
          status: 'ok',
          version: '0.0.0-old',
          authRequired: true,
          discoveryPath: macDiscoveryPath
        })
      )
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as {
        path?: string
        args?: string[]
        onEvent?: { onmessage: (event: unknown) => void }
      }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(discovery) : null
      }
      if (cmd === 'plugin:shell|spawn') {
        spawns.push(raw.args ?? [])
        const onEvent = raw.onEvent?.onmessage
        if ((raw.args ?? []).includes('--stop')) {
          queueMicrotask(() =>
            onEvent?.({ event: 'Terminated', payload: { code: 1, signal: null } })
          )
        }
        return 100 + spawns.length
      }
      return null
    })

    expect(
      await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 }, { replaceExisting: true })
    ).toBeNull()
    // The failed stop is reported, and nothing starts over the server that still answers.
    expect(spawns).toHaveLength(1)
    // A server from a previous version reads as outdated while the automatic update runs.
    expect(getAutomationStartupFailure()?.code).toBe('outdated')
  })

  test('never stops a server the discovery file does not name', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    // A stale socket-only entry names a different server than the one answering health.
    const discovery = JSON.stringify({
      ...DISCOVERY_INFO,
      pid: 4242,
      httpPort: 0,
      socketPath: '/mock/home/Library/Application Support/Pairdraw/mcp.sock'
    })
    const spawns: string[][] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () =>
        Response.json({
          status: 'ok',
          version: '0.0.0-test',
          authRequired: true,
          discoveryPath: macDiscoveryPath
        })
      )
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as { path?: string; args?: string[] }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(discovery) : null
      }
      if (cmd === 'plugin:shell|spawn') spawns.push(raw.args ?? [])
      return null
    })

    expect(
      await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 }, { replaceExisting: true })
    ).toBeNull()
    expect(spawns).toEqual([])
    // The server that answers is at our version; the entry just cannot prove it is that one.
    expect(getAutomationStartupFailure()?.code).toBe('restart-exhausted')
  })

  test('reports a stop failure at the installed version as restart-exhausted', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const discovery = JSON.stringify({ ...DISCOVERY_INFO, pid: 4242 })
    const spawns: string[][] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () =>
        Response.json({
          status: 'ok',
          version: '0.0.0-test',
          authRequired: true,
          agentSessionEvents: true,
          tools: []
        })
      )
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as {
        path?: string
        args?: string[]
        onEvent?: { onmessage: (event: unknown) => void }
      }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(discovery) : null
      }
      if (cmd === 'plugin:shell|spawn') {
        spawns.push(raw.args ?? [])
        const onEvent = raw.onEvent?.onmessage
        if ((raw.args ?? []).includes('--stop')) {
          queueMicrotask(() =>
            onEvent?.({ event: 'Terminated', payload: { code: 1, signal: null } })
          )
        }
        return 100 + spawns.length
      }
      return null
    })

    expect(
      await spawnMCPIfNeeded({ earlyExitMs: 5, healthPollMs: 5 }, { replaceExisting: true })
    ).toBeNull()
    expect(spawns).toHaveLength(1)
    expect(getAutomationStartupFailure()?.code).toBe('restart-exhausted')
  })

  test('a restart replaces a server already at the installed version', async () => {
    installTauriMockWindow()
    Object.assign(globalThis.window, { location: { origin: 'tauri://localhost' } })
    Object.defineProperty(globalThis, 'navigator', {
      configurable: true,
      value: { platform: 'MacIntel', userAgent: 'Macintosh' }
    })

    const macDiscoveryPath = '/mock/home/Library/Application Support/Pairdraw/mcp.json'
    const discovery = JSON.stringify({ ...DISCOVERY_INFO, pid: 4242 })
    let stopped = false
    let restarted = false
    const spawns: string[][] = []
    vi.spyOn(globalThis, 'fetch').mockImplementation(
      fetchStub(async () => {
        if (restarted)
          return Response.json({
            status: 'ok',
            version: '0.0.0-test',
            authRequired: true,
            agentSessionEvents: true,
            tools: []
          })
        if (stopped) return new Response('', { status: 404 })
        return Response.json({
          status: 'ok',
          version: '0.0.0-test',
          authRequired: true,
          agentSessionEvents: true,
          tools: []
        })
      })
    )
    await mockTauriIPC((cmd, args) => {
      if (cmd === 'mcp_lookup')
        return { available: true, path: '/mock/bin/pairdraw-mcp-http', searched: ['/mock/bin'] }
      if (cmd === 'plugin:path|resolve_directory') return '/mock/home'
      if (cmd === 'plugin:path|join') {
        const paths =
          args && typeof args === 'object' && 'paths' in args && Array.isArray(args.paths)
            ? args.paths
            : []
        return paths.filter((part): part is string => typeof part === 'string').join('/')
      }
      const raw = args as {
        path?: string
        args?: string[]
        onEvent?: { onmessage: (event: unknown) => void }
      }
      if (cmd === 'plugin:fs|exists') return raw.path === macDiscoveryPath
      if (cmd === 'plugin:fs|read_text_file') {
        return raw.path === macDiscoveryPath ? new TextEncoder().encode(discovery) : null
      }
      if (cmd === 'plugin:shell|spawn') {
        spawns.push(raw.args ?? [])
        const onEvent = raw.onEvent?.onmessage
        if ((raw.args ?? []).includes('--stop')) {
          queueMicrotask(() => {
            stopped = true
            onEvent?.({ event: 'Terminated', payload: { code: 0, signal: null } })
          })
        } else {
          restarted = true
        }
        return 100 + spawns.length
      }
      return null
    })

    const handle = await spawnMCPIfNeeded(
      { earlyExitMs: 5, healthPollMs: 5 },
      { replaceExisting: true }
    )
    expect(handle?.managed).toBe(true)
    expect(spawns).toHaveLength(2)
    expect(spawns[0]).toEqual(expect.arrayContaining(['--stop', '4242']))
    expect(spawns[1]).not.toContain('--stop')
    expect(getAutomationStartupFailure()).toBeNull()
    await handle?.disconnect()
  })
})
