import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { expect, userEvent, waitFor } from 'storybook/test'

import type { ToolCallPart } from '@/app/ai/chat/tool-calls/display'

import ChatToolCallGroup from './ChatToolCallGroup.vue'

const PREVIEW_PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAGAAAAA4CAYAAAACRf2iAAAAgElEQVR42u3boQ0AIAxE0e5Kwv4VCBRMQCqbkCf+Avf0Ra591FcYAQAAAQAgAAAEAIAAAKgaM/UIAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAActIDIAAABACAAAAQgH+7S7Yd8vOtmqgAAAAASUVORK5CYII='

const JSX = `<Frame name="Pricing" w={1200} flex="col" gap={32} p={64} bg="#FFFFFF">
  <Text size={40} weight="bold">Simple pricing</Text>
  <Frame flex="row" gap={24}>
    <Frame name="Starter" w="fill" p={24} rounded={16} bg="#F1F5F9" />
  </Frame>
</Frame>`

function part(fields: Record<string, unknown>): ToolCallPart {
  return { state: 'input-available', input: {}, ...fields } as ToolCallPart
}

const rendered = part({
  type: 'tool-render',
  toolCallId: 'render',
  state: 'output-available',
  input: { jsx: JSX },
  output: { id: '12:4', name: 'Pricing', children: 3 }
})

const streaming = part({
  type: 'tool-render',
  toolCallId: 'render-streaming',
  state: 'input-streaming',
  input: { jsx: JSX.slice(0, 140) }
})

const exported = part({
  type: 'tool-export_image',
  toolCallId: 'export',
  state: 'output-available',
  input: { ids: ['12:4'], maxEdge: 640 },
  output: { base64: PREVIEW_PNG, mimeType: 'image/png', width: 96, height: 56 }
})

const failed = part({
  type: 'tool-set_fill',
  toolCallId: 'failed',
  state: 'output-available',
  input: { id: '99:1', color: '#3B82F6' },
  output: { error: 'Node "99:1" not found' }
})

/** A shell command that printed a whole file before failing, as a coding agent reports it. */
const FAILED_TERMINAL_OUTPUT = [
  ...Array.from({ length: 400 }, (_, line) => `README line ${line + 1}`),
  '(eval):1: ====== not found'
].join('\n')

const failedTerminal = part({
  type: 'tool-Terminal',
  toolCallId: 'failed-terminal',
  state: 'output-error',
  input: { command: 'cat README.md && echo ====== && cat assets/brand/README.md' },
  errorText: FAILED_TERMINAL_OUTPUT
})

/** Opens the step and returns the command block the card shows, which must fit the card. */
async function openCommand(canvasElement: HTMLElement): Promise<HTMLElement> {
  const card = canvasElement.querySelector('[data-slot="chat-tool-call"]')
  if (!(card instanceof HTMLElement)) throw new Error('the card is missing')
  await userEvent.click(card.querySelector('button') as HTMLButtonElement)
  const command = await waitFor(() => {
    const element = canvasElement.querySelector('[data-slot="chat-tool-command"]')
    if (!(element instanceof HTMLElement)) throw new Error('the opened card shows no command')
    return element
  })
  await expect(command.scrollWidth).toBeLessThanOrEqual(command.clientWidth)
  return command
}

const described = part({
  type: 'tool-describe',
  toolCallId: 'describe',
  state: 'output-available',
  input: { id: '12:4', depth: 2 },
  output: { id: '12:4', role: 'section', issues: ['Text overflows its frame'] }
})

interface Args {
  parts: ToolCallPart[]
}

const meta = {
  title: 'App/Chat/Tool Calls',
  component: ChatToolCallGroup,
  args: { parts: [rendered] },
  render: (args) => ({
    components: { ChatToolCallGroup },
    setup: () => ({ args }),
    template: '<div class="w-80"><ChatToolCallGroup v-bind="args" /></div>'
  })
} satisfies Meta<Args>
export default meta
type Story = StoryObj<Omit<typeof meta, 'component'>>

export const Rendered: Story = {}
export const StreamingRender: Story = { args: { parts: [streaming] } }
export const ExportedImage: Story = { args: { parts: [exported] } }
export const Failed: Story = { args: { parts: [failed] } }

/**
 * A failed agent command keeps its long output out of the reply: the card stays closed, the line
 * that failed shows without opening it, and its output stays clipped to a few lines.
 */
export const FailedLongOutput: Story = {
  args: { parts: [failedTerminal] },
  play: async ({ canvasElement }) => {
    const card = canvasElement.querySelector('[data-slot="chat-tool-call"]')
    await expect(card).toHaveAttribute('data-state', 'closed')
    await expect(card).toHaveTextContent('====== not found')
    await expect(card).not.toHaveTextContent('README line 400')
  }
}
export const LongRun: Story = {
  args: { parts: [described, rendered, failed, exported, { ...streaming, toolCallId: 'last' }] }
}

/** The command a step runs, as a coding agent reports it in the call's input. */
const LONG_COMMAND_BODY = `mcp pairdraw get_current_page && echo "---SEL---" && mcp pairdraw get_selection && echo "---END---" && mcp pairdraw get_node --id 12:4 --depth 2 | head -40`

/** The same command as the step's title, which carries the `$ ` prompt the input omits. */
const LONG_COMMAND = `$ ${LONG_COMMAND_BODY}`

const longCommand = part({
  type: `tool-${LONG_COMMAND}`,
  toolCallId: 'long-command',
  title: LONG_COMMAND,
  state: 'output-available',
  input: { command: LONG_COMMAND_BODY },
  output: { text: 'ok' }
})

/**
 * The whole command stays in the row, ellipsized, and the card keeps the chat column's width:
 * hovering the row names the full command, and opening it shows the exact text.
 */
export const LongCommand: Story = {
  args: { parts: [longCommand] },
  play: async ({ canvasElement }) => {
    const card = canvasElement.querySelector('[data-slot="chat-tool-call"]')
    const name = canvasElement.querySelector('[data-slot="chat-tool-name"]')
    const summary = canvasElement.querySelector('[data-slot="chat-tool-summary"]')
    await expect(card).not.toBeNull()
    await expect(name).not.toBeNull()
    // Title case would change what the command says, and the input repeats it without the prompt.
    await expect(name).toHaveTextContent(LONG_COMMAND)
    await expect(name).toHaveClass(/font-mono/)
    await expect(summary).toHaveTextContent('')
    await userEvent.hover(name as HTMLElement)
    await waitFor(
      () => {
        const tooltip = canvasElement.ownerDocument.querySelector('[role="tooltip"]')
        if (!(tooltip instanceof HTMLElement) || tooltip.textContent !== LONG_COMMAND_BODY) {
          throw new Error('hovering the clipped command shows no full text')
        }
      },
      { timeout: 2_000 }
    )
    const element = card as HTMLElement
    await expect(element.scrollWidth).toBeLessThanOrEqual(element.clientWidth)
    await expect(await openCommand(canvasElement)).toHaveTextContent(LONG_COMMAND_BODY)
  }
}

/** A `$ ` title cut to its first line and an ellipsis, while the input keeps the whole command. */
const SHORTENED_COMMAND = `$ mcp pairdraw get_current_page && echo "---SEL---"…`

const shortenedCommand = part({
  type: `tool-${SHORTENED_COMMAND}`,
  toolCallId: 'shortened-command',
  title: SHORTENED_COMMAND,
  state: 'output-available',
  input: { command: LONG_COMMAND_BODY },
  output: { text: 'ok' }
})

/**
 * A shortened title that fits its row still reveals the whole command on hover, because the tip
 * knows the title is not the command; opening the step shows the command wrapped.
 */
export const ShortenedCommand: Story = {
  args: { parts: [shortenedCommand] },
  play: async ({ canvasElement }) => {
    const name = canvasElement.querySelector('[data-slot="chat-tool-name"]')
    await expect(name).toHaveTextContent(SHORTENED_COMMAND)
    await expect(name).toHaveClass(/font-mono/)
    await userEvent.hover(name as HTMLElement)
    await waitFor(
      () => {
        const tooltip = canvasElement.ownerDocument.querySelector('[role="tooltip"]')
        if (!(tooltip instanceof HTMLElement) || tooltip.textContent !== LONG_COMMAND_BODY) {
          throw new Error('hovering the shortened title shows no full command')
        }
      },
      { timeout: 2_000 }
    )
    await expect(await openCommand(canvasElement)).toHaveTextContent(LONG_COMMAND_BODY)
  }
}

/** A named shell tool whose command the collapsed row truncates but the card keeps whole. */
const bashCommand = `bun run test:e2e -- --project=pairdraw tests/e2e/canvas/fill-placement-visual.spec.ts --repeat-each=2`

const bashCall = part({
  type: 'tool-Bash',
  toolCallId: 'bash-command',
  state: 'output-available',
  input: { command: bashCommand, cwd: '/Users/ada/Projects/pairdraw', timeout: 300_000 },
  output: { text: '2 passed' }
})

/**
 * A tool name still reads as a name, while its whole command stays reachable on hover and when
 * the step opens, even though the step has output and other input fields.
 */
export const NamedShellCommand: Story = {
  args: { parts: [bashCall] },
  play: async ({ canvasElement }) => {
    const name = canvasElement.querySelector('[data-slot="chat-tool-name"]')
    const summary = canvasElement.querySelector('[data-slot="chat-tool-summary"]')
    await expect(name).toHaveTextContent('Bash')
    // The summary is JS-truncated, so the tip must show even though its box fits.
    await expect(summary).not.toHaveTextContent(bashCommand)
    await userEvent.hover(summary as HTMLElement)
    await waitFor(
      () => {
        const tooltip = canvasElement.ownerDocument.querySelector('[role="tooltip"]')
        if (!(tooltip instanceof HTMLElement) || tooltip.textContent !== bashCommand) {
          throw new Error('hovering the shortened command shows no full text')
        }
      },
      { timeout: 2_000 }
    )
    await expect(await openCommand(canvasElement)).toHaveTextContent(bashCommand)
    // cwd and timeout mean the raw input is more than the command, so Input stays.
    await expect(canvasElement.querySelector('[aria-label="Input"]')).not.toBeNull()
  }
}

/** A path and a URL with no spaces, long enough to widen any card that does not wrap them. */
const LONG_TOKEN_PATH = `/Users/ada/Projects/${'deeply-nested-folder/'.repeat(10)}design-system.pen`
const LONG_TOKEN_URL = `https://example.com/${'unbroken-segment'.repeat(11)}?query=${'value'.repeat(30)}`

const narrowCall = part({
  type: 'tool-Bash',
  toolCallId: 'narrow-command',
  state: 'output-available',
  input: { command: `cat ${LONG_TOKEN_PATH} && curl -sS "${LONG_TOKEN_URL}"`, cwd: '/' },
  output: { text: `${LONG_TOKEN_PATH}\n${LONG_TOKEN_URL}` }
})

/**
 * At 240px, an unbroken path and URL stay inside the card in the collapsed row and in the
 * expanded command, input, and output views.
 */
export const NarrowLongTokens: Story = {
  args: { parts: [narrowCall] },
  render: (args) => ({
    components: { ChatToolCallGroup },
    setup: () => ({ args }),
    template: '<div class="w-60"><ChatToolCallGroup v-bind="args" /></div>'
  }),
  play: async ({ canvasElement }) => {
    const card = canvasElement.querySelector('[data-slot="chat-tool-call"]')
    await expect(card).not.toBeNull()
    await expect((card as HTMLElement).scrollWidth).toBeLessThanOrEqual(
      (card as HTMLElement).clientWidth
    )
    await openCommand(canvasElement)

    const output = await waitFor(() => {
      const viewer = canvasElement.querySelector('[data-slot="code-viewer"]')
      if (!(viewer instanceof HTMLElement)) throw new Error('the opened card shows no output')
      return viewer
    })
    await expect(output.scrollWidth).toBeLessThanOrEqual(output.clientWidth)
    await userEvent.click(canvasElement.querySelector('[aria-label="Input"]') as HTMLElement)
    const input = await waitFor(() => {
      const viewer = canvasElement.querySelector('[data-slot="code-viewer"]')
      if (!(viewer instanceof HTMLElement) || !viewer.textContent.includes('cwd')) {
        throw new Error('the input view did not open')
      }
      return viewer
    })
    await expect(input.scrollWidth).toBeLessThanOrEqual(input.clientWidth)
    await expect((card as HTMLElement).scrollWidth).toBeLessThanOrEqual(
      (card as HTMLElement).clientWidth
    )
  }
}
