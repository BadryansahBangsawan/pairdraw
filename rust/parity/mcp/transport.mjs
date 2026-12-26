import { spawn } from 'node:child_process'
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const REPO = resolve(process.cwd())
const SCRATCH = join(REPO, 'rust/target/lanes/lane-MCPD-scratch')
const CASES_DIR = join(REPO, 'rust/mcp-cases/transport')
const STDIO_MJS = join(REPO, 'packages/mcp/dist/stdio.mjs')
const SERVER_MJS = join(REPO, 'packages/mcp/dist/server.mjs')

await mkdir(CASES_DIR, { recursive: true })

function runStdioSession(messages, envExtra = {}) {
  return new Promise((resolvePromise, reject) => {
    const proc = spawn(process.execPath, [STDIO_MJS], {
      env: { ...process.env, ...envExtra },
      stdio: ['pipe', 'pipe', 'pipe']
    })
    let buf = ''
    let stderr = ''
    const responses = []
    const expectedIds = messages.filter((m) => m.id !== undefined).map((m) => m.id)

    proc.stderr.on('data', (chunk) => {
      stderr += chunk.toString('utf8')
    })

    proc.stdout.on('data', (chunk) => {
      buf += chunk.toString('utf8')
      let idx
      while ((idx = buf.indexOf('\n')) !== -1) {
        const line = buf.slice(0, idx).trim()
        buf = buf.slice(idx + 1)
        if (!line) continue
        responses.push(line)
        if (responses.length >= expectedIds.length) {
          proc.stdin.end()
          proc.kill('SIGTERM')
        }
      }
    })

    proc.on('error', reject)
    proc.on('close', () => {
      resolvePromise({ responses, stderr })
    })

    for (const msg of messages) {
      proc.stdin.write(JSON.stringify(msg) + '\n')
    }
    setTimeout(() => {
      proc.kill('SIGKILL')
      resolvePromise({ responses, stderr, timedOut: true })
    }, 15_000).unref()
  })
}

const tempRoot = await mkdtemp(join(tmpdir(), 'pairdraw-mcp-rec-'))
const missingDiscovery = join(tempRoot, 'missing-mcp.json')
const missingSocket = join(tempRoot, 'missing.sock')
const mcpRootDir = join(tempRoot, 'root')
await mkdir(mcpRootDir, { recursive: true })

try {
  // 1. Dump manifest + basic stdio transcripts (app absent)
  const initMsg = {
    jsonrpc: '2.0',
    id: 1,
    method: 'initialize',
    params: {
      protocolVersion: '2025-11-25',
      capabilities: {},
      clientInfo: { name: 'test-client', version: '1.0.0' }
    }
  }
  const initializedNotif = { jsonrpc: '2.0', method: 'notifications/initialized' }
  const listToolsMsg = { jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }
  const listResourcesMsg = { jsonrpc: '2.0', id: 3, method: 'resources/list', params: {} }
  const listPromptsMsg = { jsonrpc: '2.0', id: 4, method: 'prompts/list', params: {} }
  const callListDocsAbsent = {
    jsonrpc: '2.0',
    id: 5,
    method: 'tools/call',
    params: { name: 'list_documents', arguments: {} }
  }
  const callUnknownTool = {
    jsonrpc: '2.0',
    id: 6,
    method: 'tools/call',
    params: { name: 'nonexistent_tool', arguments: {} }
  }
  const callCodegenPrompt = {
    jsonrpc: '2.0',
    id: 7,
    method: 'tools/call',
    params: { name: 'get_codegen_prompt', arguments: {} }
  }
  const callReadSkill = {
    jsonrpc: '2.0',
    id: 8,
    method: 'tools/call',
    params: { name: 'read_skill', arguments: {} }
  }
  const callSaveOutsideRoot = {
    jsonrpc: '2.0',
    id: 9,
    method: 'tools/call',
    params: { name: 'save_file', arguments: { path: '/etc/passwd' } }
  }

  const baseEnv = {
    PAIRDRAW_MCP_DISCOVERY_PATH: missingDiscovery,
    PAIRDRAW_MCP_SOCKET: missingSocket,
    PAIRDRAW_MCP_ROOT: mcpRootDir,
    PAIRDRAW_MCP_DISABLED_TOOLS: '',
    PAIRDRAW_MCP_SCOPE: 'document'
  }

  const s1 = await runStdioSession(
    [
      initMsg,
      initializedNotif,
      listToolsMsg,
      listResourcesMsg,
      listPromptsMsg,
      callListDocsAbsent,
      callUnknownTool,
      callCodegenPrompt,
      callReadSkill,
      callSaveOutsideRoot
    ],
    baseEnv
  )

  if (s1.responses.length < 9) {
    throw new Error(`Expected 9 responses, got ${s1.responses.length}; stderr=${s1.stderr}`)
  }

  const initResp = JSON.parse(s1.responses[0])
  const toolsResp = JSON.parse(s1.responses[1])
  const resourcesResp = JSON.parse(s1.responses[2])
  const promptsResp = JSON.parse(s1.responses[3])

  const manifest = {
    initialize: initResp.result,
    tools: toolsResp.result.tools,
    resources: resourcesResp.result.resources,
    prompts: promptsResp.result.prompts
  }
  await writeFile(join(SCRATCH, 'manifest.json'), JSON.stringify(manifest, null, 2))

  await writeFile(
    join(CASES_DIR, 'stdio_basic.json'),
    JSON.stringify(
      {
        description: 'stdio initialize, tools/list, resources/list, prompts/list, app-absent call, unknown tool, local tools, path-check failure',
        mcpRootPlaceholder: mcpRootDir,
        requests: [
          initMsg,
          initializedNotif,
          listToolsMsg,
          listResourcesMsg,
          listPromptsMsg,
          callListDocsAbsent,
          callUnknownTool,
          callCodegenPrompt,
          callReadSkill,
          callSaveOutsideRoot
        ],
        responses: s1.responses.map((r) => r.replaceAll(mcpRootDir, '<MCP_ROOT>'))
      },
      null,
      2
    )
  )

  // 2. Protocol version negotiation cases
  for (const [label, ver] of [
    ['v2024_11_05', '2024-11-05'],
    ['v2025_03_26', '2025-03-26'],
    ['v2025_06_18', '2025-06-18'],
    ['v_unknown', '2099-01-01']
  ]) {
    const req = {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: ver,
        capabilities: {},
        clientInfo: { name: 'test-client', version: '1.0.0' }
      }
    }
    const r = await runStdioSession([req], baseEnv)
    await writeFile(
      join(CASES_DIR, `stdio_init_${label}.json`),
      JSON.stringify({ requests: [req], responses: r.responses }, null, 2)
    )
  }

  // 3. Stdio forwarding to a fake /rpc server
  const fakeToken = '0123456789abcdef0123456789abcdef' // gitleaks:allow: dummy test token
  const rpcLog = []
  const fakeApp = createServer((req, res) => {
    if (req.url === '/health') {
      res.writeHead(200, { 'Content-Type': 'application/json' })
      res.end(JSON.stringify({ status: 'ok', version: '0.22.5', authRequired: true }))
      return
    }
    if (req.url === '/rpc') {
      if (req.headers.authorization !== `Bearer ${fakeToken}`) {
        res.writeHead(401, { 'Content-Type': 'application/json' })
        res.end(JSON.stringify({ error: 'Unauthorized' }))
        return
      }
      let body = ''
      req.on('data', (c) => (body += c.toString('utf8')))
      req.on('end', () => {
        const parsed = JSON.parse(body)
        rpcLog.push(parsed)
        res.writeHead(200, { 'Content-Type': 'application/json' })
        if (parsed.command === 'list_documents') {
          res.end(
            JSON.stringify({
              ok: true,
              result: {
                documents: [{ id: 'doc-1', name: 'Test', active: true }]
              }
            })
          )
        } else if (parsed.command === 'tool' && parsed.args?.name === 'export_image') {
          res.end(
            JSON.stringify({
              ok: true,
              result: {
                base64: 'iVBORw0KGgo=',
                mimeType: 'image/png',
                width: 100,
                height: 50
              }
            })
          )
        } else if (parsed.command === 'tool' && parsed.args?.name === 'get_node') {
          res.end(JSON.stringify({ ok: false, error: 'Node "99:99" not found' }))
        } else {
          res.end(JSON.stringify({ ok: true, result: { echoed: parsed.command } }))
        }
      })
      return
    }
    res.writeHead(404)
    res.end()
  })

  await new Promise((r) => fakeApp.listen(0, '127.0.0.1', r))
  const fakePort = fakeApp.address().port
  const liveDiscovery = join(tempRoot, 'live-mcp.json')
  await writeFile(
    liveDiscovery,
    JSON.stringify({
      pid: process.pid,
      socketPath: null,
      httpPort: fakePort,
      authRequired: true,
      authToken: fakeToken,
      version: '0.22.5',
      startedAt: new Date().toISOString(),
      disabledTools: [],
      scope: 'document'
    })
  )

  const rpcCalls = [
    initMsg,
    initializedNotif,
    { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'list_documents', arguments: {} } },
    { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'export_image', arguments: {} } },
    { jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'get_node', arguments: { id: '99:99' } } }
  ]
  const sRpc = await runStdioSession(rpcCalls, {
    ...baseEnv,
    PAIRDRAW_MCP_DISCOVERY_PATH: liveDiscovery
  })
  await writeFile(
    join(CASES_DIR, 'stdio_rpc_forward.json'),
    JSON.stringify({ requests: rpcCalls, responses: sRpc.responses, rpcLogCount: rpcLog.length }, null, 2)
  )

  // Auth failure from stdio with wrong explicit token
  const sAuthFail = await runStdioSession(
    [
      initMsg,
      initializedNotif,
      { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'list_documents', arguments: {} } }
    ],
    {
      ...baseEnv,
      PAIRDRAW_MCP_DISCOVERY_PATH: liveDiscovery,
      PAIRDRAW_MCP_AUTH_TOKEN: 'wrong-token'
    }
  )
  await writeFile(
    join(CASES_DIR, 'stdio_auth_fail.json'),
    JSON.stringify({ responses: sAuthFail.responses }, null, 2)
  )

  fakeApp.close()

  // 4. HTTP server transcript cases using TS startServer
  const { startServer } = await import(SERVER_MJS)
  const serverDiscovery = join(tempRoot, 'server-mcp.json')
  const serverSocket = join(tempRoot, 'server.sock')
  process.env.PAIRDRAW_MCP_DISCOVERY_PATH = serverDiscovery
  const srvToken = 'abcdef0123456789abcdef0123456789' // gitleaks:allow: dummy test token
  const handle = await startServer({
    socketPath: serverSocket,
    withTcp: true,
    httpPort: 0,
    authToken: srvToken,
    mcpRoot: mcpRootDir,
    appWaitTimeoutMs: 50,
    rpcTimeoutMs: 50
  })

  const baseUrl = `http://127.0.0.1:${handle.httpPort}`
  const httpCases = []
  async function recordHttp(name, path, opts = {}) {
    const res = await fetch(`${baseUrl}${path}`, opts)
    const body = await res.text()
    const headers = {}
    for (const k of ['content-type', 'allow', 'retry-after', 'mcp-session-id']) {
      const v = res.headers.get(k)
      if (v !== null) headers[k] = v
    }
    httpCases.push({ name, method: opts.method ?? 'GET', path, status: res.status, headers, body })
  }

  await recordHttp('health_unauth', '/health')
  await recordHttp('health_auth', '/health', { headers: { Authorization: `Bearer ${srvToken}` } })
  await recordHttp('rpc_no_auth', '/rpc', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ command: 'list_documents', args: {} })
  })
  await recordHttp('rpc_bad_auth', '/rpc', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: 'Bearer bad' },
    body: JSON.stringify({ command: 'list_documents', args: {} })
  })
  await recordHttp('rpc_invalid_body', '/rpc', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${srvToken}` },
    body: 'not-json'
  })
  await recordHttp('mcp_no_auth', '/mcp', { method: 'POST', body: '{}' })
  await recordHttp('mcp_missing_session_get', '/mcp', {
    method: 'GET',
    headers: { Authorization: `Bearer ${srvToken}` }
  })
  await recordHttp('mcp_unknown_session', '/mcp', {
    method: 'GET',
    headers: { Authorization: `Bearer ${srvToken}`, 'mcp-session-id': 'does-not-exist' }
  })
  await recordHttp('mcp_method_not_allowed', '/mcp', {
    method: 'PUT',
    headers: { Authorization: `Bearer ${srvToken}` }
  })
  await recordHttp('mcp_bad_origin', '/mcp', {
    method: 'POST',
    headers: { Authorization: `Bearer ${srvToken}`, Origin: 'https://evil.example' },
    body: '{}'
  })

  await writeFile(join(CASES_DIR, 'http_server.json'), JSON.stringify(httpCases, null, 2))
  // Where the approved spec changes the answer (the 38 consolidated tools and their instructions
  // instead of today's TS tool set), record the expected Rust line from the shim itself.
  const { InMemoryJsonRpcClient } = await import('./generate-manifest.ts')
  const { createConsolidatedServer, InMemoryTransport } = await import('./shim.ts')
  async function shimLines(requests) {
    const server = createConsolidatedServer({
      filesystemEnabled: true,
      scope: 'document',
      runtime: { mcpRoot: mcpRootDir, sendRPC: () => ({ ok: false, error: 'no app' }) }
    })
    const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair()
    const client = new InMemoryJsonRpcClient(clientTransport)
    await server.connect(serverTransport)
    await client.start()
    const lines = []
    for (const request of requests) {
      if (request.id === undefined) {
        await client.notify(request.method, request.params)
        continue
      }
      lines.push(JSON.stringify(await client.request(request.method, request.params)))
    }
    await client.close()
    await server.close()
    return lines
  }
  for (const [label, ver] of [
    ['v2024_11_05', '2024-11-05'],
    ['v2025_03_26', '2025-03-26'],
    ['v2025_06_18', '2025-06-18'],
    ['v_unknown', '2099-01-01']
  ]) {
    const req = {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: ver,
        capabilities: {},
        clientInfo: { name: 'test-client', version: '1.0.0' }
      }
    }
    const lines = await shimLines([req])
    await writeFile(
      join(CASES_DIR, `stdio_init_rust_${label}.json`),
      JSON.stringify({ requests: [req], responses: lines }, null, 2)
    )
  }
  {
    const requests = [
      initMsg,
      initializedNotif,
      listToolsMsg,
      listResourcesMsg,
      listPromptsMsg,
      callListDocsAbsent,
      callUnknownTool,
      callCodegenPrompt,
      callReadSkill
    ]
    const shim = await shimLines(requests)
    // The app-absent and unknown-tool answers are the bridge's, unchanged by the spec: reuse the
    // recorded TS lines so only the consolidated surface comes from the shim.
    const stdioBasic = JSON.parse(
      await (await import('node:fs/promises')).readFile(join(CASES_DIR, 'stdio_basic.json'), 'utf8')
    )
    // shim order: initialize, tools/list, resources/list, prompts/list, list_documents (unused),
    // unknown tool (unused), get_codegen_prompt, read_skill.
    const responses = [
      shim[0],
      shim[1],
      shim[2],
      shim[3],
      stdioBasic.responses[5],
      stdioBasic.responses[6],
      shim[6],
      shim[7]
    ]
    await writeFile(
      join(CASES_DIR, 'stdio_basic_rust.json'),
      JSON.stringify(
        {
          description:
            'Expected Rust stdio lines: initialize and the consolidated local tools from the shim; app-absent and unknown-tool answers unchanged from today\'s TS bridge.',
          requests,
          responses
        },
        null,
        2
      )
    )
  }
  // The Rust app answers /health with the 40 consolidated descriptors and its own install
  // command, so its expected body is recorded from the shim's manifest rather than hand-written.
  // Descriptor shape and order mirror `createToolDescriptors` over the consolidated tools.
  const consolidated = await (await import('./generate-manifest.ts')).generateManifest(true)
  const consolidatedTools = consolidated.tools
  const filesystemOnly = new Set(['open_file', 'list_recent_files', 'new_document'])
  const descriptors = (filesystemEnabled) =>
    consolidatedTools.flatMap((tool) => {
      const availability =
        tool.name === 'eval' ? 'eval' : filesystemOnly.has(tool.name) ? 'filesystem' : 'default'
      if (!filesystemEnabled && availability === 'filesystem') return []
      const destructive = tool.annotations?.destructiveHint ?? false
      return [
        {
          name: tool.name,
          description: tool.description,
          effect: destructive ? 'write' : 'read',
          availability,
          capabilities: tool._meta?.['pairdraw/capabilities'] ?? [],
          enabled: true
        }
      ]
    })
  const version = consolidated.initialize.serverInfo.version
  const { mcpInstallCommand } = await import('../../../packages/mcp/src/server/install-command.ts')
  const installCommand = await mcpInstallCommand(version)
  const healthBase = {
    status: 'no_app',
    version,
    installCommand,
    authRequired: true,
    agentSessionEvents: true
  }
  await writeFile(
    join(CASES_DIR, 'http_server_rust.json'),
    JSON.stringify(
      {
        description:
          'Expected /health bodies for the Rust app: 40 consolidated descriptors and its install command, recorded from the shim manifest.',
        health_unauth: JSON.stringify(healthBase),
        health_auth: JSON.stringify({ ...healthBase, tools: descriptors(true) })
      },
      null,
      2
    )
  )
  await handle.close()

  // 5. Local argument validation: what the shim's registered schemas refuse before any app call.
  const badArgsProbes = [{ name: 'render', args: {} }]
  for (const tool of consolidatedTools) {
    badArgsProbes.push({ name: tool.name, args: { __unknown__: true } })
  }
  badArgsProbes.push(
    { name: 'document', args: { action: 'bogus' } },
    { name: 'history', args: { action: 'bogus' } },
    { name: 'selection', args: { action: 'bogus' } },
    { name: 'get_node', args: { id: '1:1', depth: true } },
    { name: 'get_node', args: { id: 5 } },
    { name: 'set_layout', args: {} },
    { name: 'export', args: { format: 'bogus' } },
    { name: 'analyze', args: { kind: 'bogus' } }
  )
  const badArgs = []
  {
    const server = createConsolidatedServer({
      filesystemEnabled: true,
      scope: 'document',
      runtime: {}
    })
    const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair()
    const client = new InMemoryJsonRpcClient(clientTransport)
    await server.connect(serverTransport)
    await client.start()
    await client.request('initialize', {
      protocolVersion: '2025-11-25',
      capabilities: {},
      clientInfo: { name: 'pairdraw-oracle', version: '1.0.0' }
    })
    await client.notify('notifications/initialized')
    for (const probe of badArgsProbes) {
      const response = await client.request('tools/call', {
        name: probe.name,
        arguments: probe.args
      })
      const text = response.result?.content?.[0]?.text
      if (typeof text !== 'string' || !text.startsWith('Invalid arguments for ')) {
        throw new Error(
          `Expected an argument refusal for ${probe.name} ${JSON.stringify(probe.args)}, got ${JSON.stringify(response)}`
        )
      }
      badArgs.push({ tool: probe.name, arguments: probe.args, text })
    }
    await client.close()
    await server.close()
  }
  await writeFile(
    join(CASES_DIR, 'bad_args.json'),
    JSON.stringify(
      {
        description:
          'Argument refusals recorded from the consolidated shim: one unknown-key probe per tool and named type, enum and required probes.',
        filesystemEnabled: true,
        cases: badArgs
      },
      null,
      2
    )
  )

  console.log(
    JSON.stringify({
      ok: true,
      toolCount: consolidatedTools.length,
      resourceCount: manifest.resources.length,
      promptCount: manifest.prompts.length,
      httpCaseCount: httpCases.length,
      badArgCount: badArgs.length
    })
  )
} finally {
  await rm(tempRoot, { recursive: true, force: true })
}
