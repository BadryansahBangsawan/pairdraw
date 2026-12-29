import { describe, expect, test } from 'bun:test'

import { codingAgentSetupPrompt } from '@/app/ai/agents/setup/prompt'

describe('codingAgentSetupPrompt', () => {
  test('gives npm advice for an agent installed with npm', () => {
    const prompt = codingAgentSetupPrompt('gemini-cli')
    expect(prompt).toContain('npm i -g @google/gemini-cli')
    expect(prompt).toContain('EACCES')
  })

  test('gives the install command for Antigravity CLI without npm advice', () => {
    const prompt = codingAgentSetupPrompt('agy')
    expect(prompt).toContain('curl -fsSL https://antigravity.google/cli/install.sh | bash')
    expect(prompt).toContain('`agy`')
    expect(prompt).not.toContain('EACCES')
    expect(prompt).not.toContain('with npm')
  })
  test('gives no npm advice for an agent installed with Bun', () => {
    const prompt = codingAgentSetupPrompt('omp')
    expect(prompt).not.toContain('EACCES')
    expect(prompt).not.toContain('npm config set prefix')
    expect(prompt).toContain('bun i -g @oh-my-pi/pi-coding-agent')
  })

  test('asks for the server program only where the desktop shell starts one', () => {
    expect(codingAgentSetupPrompt('codex', true)).toContain('pairdraw-mcp-http')
    const browser = codingAgentSetupPrompt('codex', false)
    expect(browser).not.toContain('pairdraw-mcp-http')
    expect(browser).not.toContain('npm i -g @pairdraw/mcp')
    expect(browser).toMatch(/npx -p @pairdraw\/mcp@\S+ pairdraw-connect/)
  })
})
