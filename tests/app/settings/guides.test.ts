import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'

import { ACP_AGENTS } from '@pairdraw/core/constants'

import { codingAgentGuideURL } from '@/app/ai/agents/setup/prompt'
import { SYSTEM_REQUIREMENTS_URL } from '@/app/shell/support/guidance'
import {
  CLOUD_DOCS_URL,
  CODING_AGENTS_GUIDE_URL,
  GUIDES_RELEASE,
  MCP_CLIENT_SETUP_DOCS_URL,
  MCP_CONNECTIONS_DOCS_URL,
  MCP_SERVER_DOCS_URL,
  PI_GUIDE_URL,
  WEBMCP_DOCS_URL,
  docsURL
} from '@/constants'

import { repoPath } from '#tests/helpers/paths'

const DOCS_ON_GITHUB = `https://github.com/BadryansahBangsawan/pairdraw/blob/${GUIDES_RELEASE}/packages/docs/`
const REQUIREMENTS_ON_GITHUB =
  'https://github.com/BadryansahBangsawan/pairdraw/blob/main/packages/docs/getting-started.md#'

function git(...args: string[]) {
  return Bun.spawnSync(['git', ...args], { cwd: repoPath('.'), stderr: 'ignore' })
}

/** A shallow clone has no tags; a released guide does not change, so one full clone checks it. */
const HAS_RELEASE = git('cat-file', '-e', `${GUIDES_RELEASE}^{commit}`).success

/** The anchor GitHub gives a Markdown heading: its text, lowercased, punctuation dropped. */
function githubAnchor(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-')
}

function headingAnchors(guide: string): string[] {
  return guide.split('\n').flatMap((line) => {
    const heading = /^#{1,6}\s+(.*)$/.exec(line)?.[1]
    return heading ? [githubAnchor(heading)] : []
  })
}

describe('guide links', () => {
  test('read a guide from the repository on GitHub', () => {
    expect(docsURL('programmable/ai-chat')).toBe(`${DOCS_ON_GITHUB}programmable/ai-chat.md`)
    expect(docsURL('programmable/ai-chat', 'external-mcp-connections')).toBe(
      `${DOCS_ON_GITHUB}programmable/ai-chat.md#external-mcp-connections`
    )
  })

  test
    .skipIf(!HAS_RELEASE)
    .each([
      CLOUD_DOCS_URL,
      CODING_AGENTS_GUIDE_URL,
      MCP_CLIENT_SETUP_DOCS_URL,
      MCP_CONNECTIONS_DOCS_URL,
      MCP_SERVER_DOCS_URL,
      PI_GUIDE_URL,
      WEBMCP_DOCS_URL,
      ...ACP_AGENTS.map((agent) => codingAgentGuideURL(agent.id))
    ])('%s names a guide and a heading in it', (url) => {
    expect(url.startsWith(DOCS_ON_GITHUB)).toBe(true)
    const [path = '', anchor] = url.slice(DOCS_ON_GITHUB.length).split('#')
    const guide = git('show', `${GUIDES_RELEASE}:packages/docs/${path}`)
    expect(guide.success).toBe(true)
    if (anchor) expect(headingAnchors(guide.stdout.toString())).toContain(anchor)
  })

  test('the system requirements name a heading of the current guide', () => {
    expect(SYSTEM_REQUIREMENTS_URL.startsWith(REQUIREMENTS_ON_GITHUB)).toBe(true)
    const guide = readFileSync(repoPath('packages/docs/getting-started.md'), 'utf8')
    const anchor = SYSTEM_REQUIREMENTS_URL.slice(REQUIREMENTS_ON_GITHUB.length)
    expect(headingAnchors(guide)).toContain(anchor)
  })
})
