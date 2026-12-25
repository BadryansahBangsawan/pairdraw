/** The agents of the demos, each with its brand's own name and colour. */
export const AGENTS = [
  { id: 'claude', name: 'Claude Code', color: '#D97757' },
  { id: 'codex', name: 'Codex', color: '#5B6BFF' },
  { id: 'gemini', name: 'Gemini', color: '#3186FF' },
  { id: 'cursor', name: 'Cursor', color: '#141512' },
  { id: 'omp', name: 'omp', color: '#141512' }
] as const
export type Agent = (typeof AGENTS)[number]
export type AgentId = Agent['id']

export function agentOf(id: AgentId): Agent {
  return AGENTS.find((agent) => agent.id === id) ?? AGENTS[0]
}

/** The server every client starts, as Settings → MCP names it (`rust/mcp/install`). */
const INSTALL = 'npm install -g @pairdraw/mcp'
const ENTRY = '{"mcpServers":{"pairdraw":{"command":"pairdraw-mcp"}}}'

export type Setup =
  | { kind: 'command'; install: string; command: string }
  /** A client without a command of its own keeps its servers in this file. */
  | { kind: 'file'; install: string; command: string; file: string }

const SETUPS: Record<AgentId, Setup> = {
  claude: {
    kind: 'command',
    install: INSTALL,
    command: 'claude mcp add --scope user pairdraw -- pairdraw-mcp'
  },
  codex: { kind: 'command', install: INSTALL, command: 'codex mcp add pairdraw -- pairdraw-mcp' },
  gemini: { kind: 'file', install: INSTALL, command: ENTRY, file: '~/.gemini/settings.json' },
  cursor: { kind: 'file', install: INSTALL, command: ENTRY, file: '~/.cursor/mcp.json' },
  omp: { kind: 'file', install: INSTALL, command: ENTRY, file: '~/.omp/agent/mcp.json' }
}

/** What connects an agent to Pairdraw. */
export function setupFor(id: AgentId): Setup {
  return SETUPS[id]
}
