import { describe, expect, test } from 'bun:test'

import dedent from 'dedent'

import { MCP_CLIENTS } from '@/app/automation/mcp/clients/catalog'
import type { MCPClient } from '@/app/automation/mcp/clients/catalog'
import { editEntry, inspectEntry } from '@/app/automation/mcp/clients/entry'

function codexClient(): MCPClient {
  const found = MCP_CLIENTS.find((item) => item.id === 'codex')
  if (!found) throw new Error('Missing codex MCP client')
  return found
}

describe('Codex config.toml preserves unrelated tables around triple quotes', () => {
  test('turning off Pairdraw keeps later tables when a comment contains triple quotes', () => {
    const toml = `${dedent`
      model = "gpt-5"

      [mcp_servers.pairdraw]
      command = "pairdraw-mcp"
      # Note: use """ for multiline strings in TOML

      [mcp_servers.github]
      command = "github-mcp"

      [projects."/work/app"]
      trust_level = "trusted"
    `}\n`

    const result = editEntry(codexClient(), toml, false)
    expect(result.ok).toBe(true)
    if (!result.ok) return
    expect(result.text).not.toContain('[mcp_servers.pairdraw]')
    expect(result.text).toContain('[mcp_servers.github]')
    expect(result.text).toContain('command = "github-mcp"')
    expect(result.text).toContain('[projects."/work/app"]')
    expect(result.text).toContain('trust_level = "trusted"')
  })

  test('turning off Pairdraw keeps later tables when a literal string contains triple double quotes', () => {
    const toml = `${dedent`
      [mcp_servers.pairdraw]
      command = "pairdraw-mcp"
      delimiter = '"""'

      [mcp_servers.github]
      command = "github-mcp"
    `}\n`

    const result = editEntry(codexClient(), toml, false)
    expect(result.ok).toBe(true)
    if (!result.ok) return
    expect(result.text).not.toContain('[mcp_servers.pairdraw]')
    expect(result.text).toContain('[mcp_servers.github]')
    expect(result.text).toContain('command = "github-mcp"')
  })

  test('detects an existing Pairdraw table after a comment with triple quotes without duplicating it', () => {
    const toml = `${dedent`
      # Multiline strings start with """
      model = "gpt-5"

      [mcp_servers.pairdraw]
      command = "pairdraw-mcp"
    `}\n`

    expect(inspectEntry(codexClient(), toml)).toBe('added')
    const result = editEntry(codexClient(), toml, true)
    expect(result).toEqual({ ok: true, text: toml })
  })

  test('handles escaped triple quotes inside a multiline basic string before later tables', () => {
    const toml = `${dedent`
      [mcp_servers.pairdraw]
      command = "pairdraw-mcp"
      note = """contains \""" inside"""

      [mcp_servers.github]
      command = "github-mcp"
    `}\n`

    const result = editEntry(codexClient(), toml, false)
    expect(result.ok).toBe(true)
    if (!result.ok) return
    expect(result.text).not.toContain('[mcp_servers.pairdraw]')
    expect(result.text).toContain('[mcp_servers.github]')
  })

  test('turning off Pairdraw when its env table ends the file after a blank line, with no final newline', () => {
    const toml = [
      'model = "gpt-5"',
      '',
      '[mcp_servers.pairdraw]',
      'command = "pairdraw-mcp"',
      '',
      '[mcp_servers.pairdraw.env]'
    ].join('\n')

    const result = editEntry(codexClient(), toml, false)
    expect(result.ok).toBe(true)
    if (!result.ok) return
    expect(result.text).toBe('model = "gpt-5"')
  })
})
