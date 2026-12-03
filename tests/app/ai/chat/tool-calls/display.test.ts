import { describe, expect, test } from 'bun:test'

import { fromUint8Array } from 'js-base64'

import {
  displayedToolOutput,
  groupMessageParts,
  toolCommand,
  toolDesignRefusals,
  toolDisplayName,
  toolErrorText,
  toolHasInput,
  toolImage,
  toolInputIsCommand,
  toolNameIsCommand,
  toolNameIsShortened,
  toolNodeIds,
  toolSource,
  toolSummary,
  type ChatMessagePart,
  type ToolCallPart
} from '@/app/ai/chat/tool-calls/display'

function call(part: Partial<ToolCallPart> & { type: `tool-${string}` }): ToolCallPart {
  return {
    toolCallId: part.type,
    state: 'input-available',
    input: {},
    ...part
  } as ToolCallPart
}

describe('tool call display', () => {
  test('summarizes render calls by their root element and name, even while streaming', () => {
    const partial = call({
      type: 'tool-render',
      state: 'input-streaming',
      input: { jsx: '<Frame name="Pricing" w={1200}>\n  <Text>Pl' }
    })
    expect(toolSummary(partial)).toBe('Frame “Pricing”')
    expect(toolSource(partial)).toEqual({
      code: '<Frame name="Pricing" w={1200}>\n  <Text>Pl',
      language: 'design-jsx'
    })
  })

  test('summarizes made variations by the versions it made', () => {
    const made = call({
      type: 'tool-create_variations',
      state: 'output-available',
      input: { id: '1:1', count: 2 },
      output: {
        set_id: '3:1',
        versions: [
          { id: '3:2', name: 'V1 · Calmer' },
          { id: '3:3', name: 'V2' }
        ]
      }
    })
    expect(toolSummary(made)).toBe('V1 · Calmer, V2')
  })

  test('names a render call only by its root element, not by a named child', () => {
    const unnamedRoot = call({
      type: 'tool-render',
      input: { jsx: '<Frame w={320}>\n  <Text name="Price">$9</Text>\n</Frame>' }
    })
    expect(toolSummary(unnamedRoot)).toBe('Frame')
  })

  test('summarizes scripts by their first line and other calls by a naming field', () => {
    expect(toolSummary(call({ type: 'tool-eval', input: { code: 'const a = 1\nreturn a' } }))).toBe(
      'const a = 1'
    )
    expect(toolSummary(call({ type: 'tool-find_nodes', input: { query: 'Button' } }))).toBe(
      'Button'
    )
    expect(toolSummary(call({ type: 'tool-batch_update', input: { ids: ['1:2', '1:3'] } }))).toBe(
      '2 nodes'
    )
  })

  test('collects targeted and produced node ids, but not deleted ones', () => {
    expect(
      toolNodeIds(
        call({
          type: 'tool-render',
          state: 'output-available',
          input: { replace_id: '1:1' },
          output: { id: '2:1', results: [{ id: '2:2' }] }
        })
      )
    ).toEqual(['1:1', '2:1', '2:2'])
    // A set of variations and its versions, so the card shows them.
    expect(
      toolNodeIds(
        call({
          type: 'tool-create_variations',
          state: 'output-available',
          input: { id: '1:1', count: 2 },
          output: { set_id: '3:1', original_id: '1:1', versions: [{ id: '3:2' }, { id: '3:3' }] }
        })
      )
    ).toEqual(['1:1', '3:1', '3:2', '3:3'])
    expect(
      toolNodeIds(
        call({
          type: 'tool-delete_node',
          state: 'output-available',
          input: {},
          output: { deleted: '1:5', id: '1:5' }
        })
      )
    ).toEqual([])
  })

  test('reads errors from failed calls and from error outputs', () => {
    expect(toolErrorText(call({ type: 'tool-x', state: 'output-error', errorText: 'Boom' }))).toBe(
      'Boom'
    )
    expect(
      toolErrorText(
        call({ type: 'tool-x', state: 'output-available', output: { error: 'Not found' } })
      )
    ).toBe('Not found')
  })

  test('shows exported images inline and elides their base64 from the JSON output', () => {
    const base64 = fromUint8Array(new Uint8Array([137, 80, 78, 71]))
    const part = call({
      type: 'tool-export_image',
      state: 'output-available',
      output: { base64, mimeType: 'image/png', width: 10 }
    })
    expect(toolImage(part)).toBe(`data:image/png;base64,${base64}`)
    expect(displayedToolOutput(part)).toEqual({
      base64: `<${base64.length} base64 characters>`,
      mimeType: 'image/png',
      width: 10
    })
    expect(
      toolImage(
        call({
          type: 'tool-export_image',
          state: 'output-available',
          output: { base64, mimeType: 'image/svg+xml' }
        })
      )
    ).toBeNull()
  })

  test('groups consecutive tool calls between other parts', () => {
    const parts: ChatMessagePart[] = [
      { type: 'text', text: 'Plan' },
      call({ type: 'tool-get_selection' }),
      call({ type: 'tool-render' }),
      { type: 'text', text: 'Done' },
      call({ type: 'tool-describe' })
    ]
    expect(
      groupMessageParts(parts).map((group) =>
        group.kind === 'tools' ? group.parts.map(({ index }) => index) : group.index
      )
    ).toEqual([0, [1, 2], 3, [4]])
  })

  test('keeps a run of calls together across the unrendered step boundaries between them', () => {
    const parts: ChatMessagePart[] = [
      call({ type: 'tool-get_selection' }),
      { type: 'step-start' },
      call({ type: 'tool-render' }),
      { type: 'step-start' },
      { type: 'text', text: 'Done' }
    ]
    expect(
      groupMessageParts(parts).map((group) =>
        group.kind === 'tools' ? group.parts.map(({ index }) => index) : group.index
      )
    ).toEqual([[0, 2], 4])
  })
})

describe('tool step text', () => {
  const command = `Mcp pairdraw get_current_page && echo "---SEL---" && echo '$PATH'; Mcp pairdraw export_image --help | head -5`

  test('keeps a step title an agent wrote exactly as it is', () => {
    expect(toolDisplayName(call({ type: `tool-$ ${command}` }))).toBe(`$ ${command}`)
  })

  test('title-cases a prose title with spaces as before, shell punctuation or not', () => {
    expect(toolDisplayName(call({ type: 'tool-Run ls' }))).toBe('Run Ls')
    expect(toolDisplayName(call({ type: 'tool-Search & Replace' }))).toBe('Search & Replace')
    expect(toolDisplayName(call({ type: 'tool-Read a | b docs' }))).toBe('Read A | B Docs')
  })

  test('does not mistake a prose title with shell punctuation for a command', () => {
    expect(toolCommand(call({ type: 'tool-Search & Replace' }))).toBeNull()
    expect(toolCommand(call({ type: 'tool-Read a | b docs' }))).toBeNull()
    expect(toolCommand(call({ type: 'tool-Run ls' }))).toBeNull()
  })

  test('treats a `$ ` title and its unprefixed command input as one command', () => {
    const step = call({ type: `tool-$ ${command}`, input: { command } })
    expect(toolCommand(step)).toBe(command)
    expect(toolDisplayName(step)).toBe(`$ ${command}`)
    expect(toolNameIsCommand(step)).toBe(true)
  })

  test('keeps a shortened `$ ` title exact while the input holds the whole command', () => {
    const full = `${command}\necho done`
    const step = call({ type: `tool-$ ${command.slice(0, 40)}…`, input: { command: full } })
    expect(toolCommand(step)).toBe(full)
    expect(toolDisplayName(step)).toBe(`$ ${command.slice(0, 40)}…`)
    expect(toolNameIsCommand(step)).toBe(true)
    expect(toolNameIsShortened(step)).toBe(true)
  })

  test('an exact `$ ` command is not shortened, a prose title is not a command', () => {
    expect(toolNameIsShortened(call({ type: `tool-$ ${command}`, input: { command } }))).toBe(false)
    expect(toolNameIsShortened(call({ type: 'tool-$ ls', input: { command: 'ls' } }))).toBe(false)
    expect(toolNameIsShortened(call({ type: `tool-$ ${command}` }))).toBe(false)
    expect(toolNameIsShortened(call({ type: 'tool-find_nodes' }))).toBe(false)
  })

  test('a named shell tool runs a command without becoming one', () => {
    const bash = call({ type: 'tool-Bash', input: { command } })
    expect(toolCommand(bash)).toBe(command)
    expect(toolDisplayName(bash)).toBe('Bash')
    expect(toolNameIsCommand(bash)).toBe(false)
  })

  test('keeps a one-word command exact when the call carries it as its input', () => {
    expect(toolDisplayName(call({ type: 'tool-ls', input: { command: 'ls' } }))).toBe('ls')
  })

  test('names Pairdraw’s and another server’s tools in title case', () => {
    expect(toolDisplayName(call({ type: 'tool-find_nodes' }))).toBe('Find Nodes')
    expect(toolDisplayName(call({ type: 'tool-mcp__playwriter__execute' }))).toBe('Execute')
  })

  test('a command argument does not turn a tool name into a command', () => {
    expect(
      toolDisplayName(call({ type: 'tool-mcp__playwriter__execute', input: { command: 'go' } }))
    ).toBe('Execute')
  })

  test('reads a shell command from the call exactly, with its flags, quotes, and operators', () => {
    expect(toolCommand(call({ type: 'tool-Bash', input: { command } }))).toBe(command)
  })

  test('reads a command the agent puts in the title as the command itself', () => {
    expect(toolCommand(call({ type: `tool-$ ${command}` }))).toBe(`$ ${command}`)
  })

  test('a step that runs no command has none', () => {
    expect(toolCommand(call({ type: 'tool-find_nodes', input: { query: 'Button' } }))).toBeNull()
    expect(toolCommand(call({ type: 'tool-Run ls' }))).toBeNull()
  })

  test('summarizes a command by its first line', () => {
    expect(
      toolSummary(call({ type: 'tool-Bash', input: { command: `${command}\necho done` } }))
    ).toBe(`Mcp pairdraw get_current_page && echo "---SEL---" && echo '…`)
  })
})

describe('toolInputIsCommand', () => {
  test('hides the Input tab only when the input is the command alone', () => {
    expect(toolInputIsCommand(call({ type: 'tool-Bash', input: { command: 'ls' } }))).toBe(true)
    expect(
      toolInputIsCommand(call({ type: 'tool-Bash', input: { command: 'ls', cwd: '/tmp' } }))
    ).toBe(false)
    expect(toolInputIsCommand(call({ type: 'tool-find_nodes', input: { query: 'Button' } }))).toBe(
      false
    )
  })
})

describe('toolHasInput', () => {
  test('counts source or any argument as input', () => {
    expect(toolHasInput(call({ type: 'tool-render', input: { jsx: '<Frame />' } }))).toBe(true)
    expect(toolHasInput(call({ type: 'tool-get_node', input: { id: '1:2' } }))).toBe(true)
    expect(toolHasInput(call({ type: 'tool-get_selection', input: {} }))).toBe(false)
    expect(toolHasInput(call({ type: 'tool-get_selection', input: undefined }))).toBe(false)
  })

  test('lists the values a design memory refused, each once, to offer to allow', () => {
    const refused = call({
      type: 'tool-set_fill',
      state: 'output-available',
      output: {
        error: 'Refused by the document’s design memory',
        design_memory: {
          refused: [
            { group: 'colors', value: '#FF00AA', nodeId: '1:2' },
            { group: 'colors', value: '#FF00AA', nodeId: '1:3' },
            { group: 'fonts', value: 'Papyrus', nodeId: '1:4' }
          ]
        }
      }
    })
    expect(toolDesignRefusals(refused)).toEqual([
      { group: 'colors', value: '#FF00AA' },
      { group: 'fonts', value: 'Papyrus' }
    ])
    expect(
      toolDesignRefusals(call({ type: 'tool-x', state: 'output-available', output: { ok: true } }))
    ).toEqual([])
  })
})
