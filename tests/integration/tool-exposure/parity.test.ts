import { describe, expect, test } from 'bun:test'

import { ALL_TOOLS, isToolExposed } from '@pairdraw/core/tools'

import { CLI_TOOLS } from '#cli/session/tools'
import { getMCPToolDefinitions } from '#mcp/tool/manifest'

/**
 * The roadmap asks for coverage that notices a core editor capability reaching one interface but
 * not the others. A tool is the shared capability here: MCP and `pairdraw tool` both serve it, and
 * the AI and WebMCP adapters read the same definitions. This file pins the exposure contract so a
 * new tool, or a new exclusion, is a deliberate choice with a reason instead of an omission.
 *
 * The UI side cannot be derived from a registry: an editor action and a tool need not be 1:1. A
 * capability that exists in the UI but has no tool is still found by review, not by this test.
 */

/** Names the tool's author may keep from MCP, with the reason; empty because every tool is exposed. */
const NOT_IN_MCP: Readonly<Record<string, string>> = {}

/** AI chat reads the same editor, so it takes every tool as well. */
const NOT_IN_AI: Readonly<Record<string, string>> = {}

const READ_BY_THE_PAGE =
  'WebMCP runs in the app page, which already has this state; returning it through the page tool adds nothing.'
const HEAVY_OPERATION =
  'The in-page assistant does not run exports, analysis, or icon downloads; the editor UI and MCP do.'
const WHOLE_DOCUMENT_WRITE = 'Touches many layers at once, which the page assistant does not offer.'
const ARITHMETIC_IN_THE_PAGE =
  'The page assistant computes nothing itself; arithmetic stays with the model and the UI.'

/** WebMCP serves the in-canvas assistant only; these stay with the editor UI, MCP, CLI, and AI. */
const NOT_IN_WEBMCP: Readonly<Record<string, string>> = {
  get_selection: READ_BY_THE_PAGE,
  describe: READ_BY_THE_PAGE,
  node_bounds: READ_BY_THE_PAGE,
  node_ancestors: READ_BY_THE_PAGE,
  node_children: READ_BY_THE_PAGE,
  node_tree: READ_BY_THE_PAGE,
  node_bindings: READ_BY_THE_PAGE,
  page_bounds: READ_BY_THE_PAGE,
  query_nodes: READ_BY_THE_PAGE,
  viewport_get: READ_BY_THE_PAGE,
  path_get: READ_BY_THE_PAGE,
  get_collection: READ_BY_THE_PAGE,
  list_libraries: READ_BY_THE_PAGE,
  list_fonts: READ_BY_THE_PAGE,
  list_available_fonts: READ_BY_THE_PAGE,
  get_font_status: READ_BY_THE_PAGE,
  calc: ARITHMETIC_IN_THE_PAGE,
  check_responsive: HEAVY_OPERATION,
  diff_changes: HEAVY_OPERATION,
  analyze_clusters: HEAVY_OPERATION,
  analyze_overlaps: HEAVY_OPERATION,
  export_svg: HEAVY_OPERATION,
  export_pdf: HEAVY_OPERATION,
  export_image: HEAVY_OPERATION,
  export_html: HEAVY_OPERATION,
  export_video: HEAVY_OPERATION,
  search_icons: HEAVY_OPERATION,
  fetch_icons: HEAVY_OPERATION,
  replace_fonts: WHOLE_DOCUMENT_WRITE
}

const names = (tools: readonly { name: string }[]) => tools.map((tool) => tool.name).sort()

function hiddenFrom(interfaces: 'mcp' | 'ai' | 'webmcp'): string[] {
  return names(ALL_TOOLS.filter((tool) => !isToolExposed(tool, interfaces)))
}

function allowlisted(allowlist: Readonly<Record<string, string>>): string[] {
  return Object.keys(allowlist).sort()
}

/** A name without a reason explains nothing, so every entry has to say why it is kept out. */
function expectReasons(allowlist: Readonly<Record<string, string>>): void {
  expect(Object.entries(allowlist).filter(([, reason]) => reason.trim().length === 0)).toEqual([])
}

describe('every core tool reaches the interfaces that serve it', () => {
  test('a tool hidden from MCP or AI is named in the allowlist with a reason', () => {
    expect({ mcp: hiddenFrom('mcp'), ai: hiddenFrom('ai') }).toEqual({
      mcp: allowlisted(NOT_IN_MCP),
      ai: allowlisted(NOT_IN_AI)
    })
    expectReasons(NOT_IN_MCP)
    expectReasons(NOT_IN_AI)
  })

  test('MCP registers every tool it exposes, and the CLI tool command serves the same set', () => {
    const exposed = names(ALL_TOOLS.filter((tool) => isToolExposed(tool, 'mcp')))
    expect(names(getMCPToolDefinitions())).toEqual(exposed)
    expect(names(CLI_TOOLS)).toEqual(exposed)
  })

  test('each tool name is defined once', () => {
    const seen = new Map<string, number>()
    for (const tool of ALL_TOOLS) seen.set(tool.name, (seen.get(tool.name) ?? 0) + 1)
    expect([...seen].filter(([, count]) => count > 1)).toEqual([])
  })

  test('a tool hidden from WebMCP is named in the allowlist with a reason', () => {
    expect(hiddenFrom('webmcp')).toEqual(allowlisted(NOT_IN_WEBMCP))
    expectReasons(NOT_IN_WEBMCP)
  })
})
