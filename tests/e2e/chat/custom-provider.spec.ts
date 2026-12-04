import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'

import { expect, test, type Page } from '@playwright/test'
import * as v from 'valibot'

import { CanvasHelper } from '#tests/helpers/canvas'
import { routeModelCatalog } from '#tests/helpers/chat/catalog'
import { ChatHarness } from '#tests/helpers/chat/harness'

/**
 * A custom (OpenAI- or Anthropic-compatible) provider must be able to start a chat, from the
 * editor and Home. A local server stands in for the person's gateway and records every request.
 */
const CORS_HEADERS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': '*',
  'access-control-allow-methods': 'POST, OPTIONS'
}

interface ReceivedRequest {
  path: string
  body: Record<string, unknown> | null
}

const receivedBodySchema = v.record(v.string(), v.unknown())

function openAIStream(response: ServerResponse): void {
  response.writeHead(200, { ...CORS_HEADERS, 'content-type': 'text/event-stream' })
  const chunk = (delta: Record<string, unknown>, finish: string | null) =>
    `data: ${JSON.stringify({
      id: 'custom-provider-test',
      object: 'chat.completion.chunk',
      created: 0,
      model: 'custom-model',
      choices: [{ index: 0, delta, finish_reason: finish }]
    })}\n\n`
  response.write(chunk({ role: 'assistant', content: 'Done' }, null))
  response.write(chunk({}, 'stop'))
  response.write('data: [DONE]\n\n')
  response.end()
}

function anthropicStream(response: ServerResponse): void {
  response.writeHead(200, { ...CORS_HEADERS, 'content-type': 'text/event-stream' })
  const event = (name: string, data: object) => `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`
  response.write(
    event('message_start', {
      type: 'message_start',
      message: {
        id: 'msg_custom',
        type: 'message',
        role: 'assistant',
        content: [],
        model: 'custom-model',
        stop_reason: null,
        stop_sequence: null,
        usage: { input_tokens: 1, output_tokens: 1 }
      }
    })
  )
  response.write(
    event('content_block_start', {
      type: 'content_block_start',
      index: 0,
      content_block: { type: 'text', text: '' }
    })
  )
  response.write(
    event('content_block_delta', {
      type: 'content_block_delta',
      index: 0,
      delta: { type: 'text_delta', text: 'Done' }
    })
  )
  response.write(event('content_block_stop', { type: 'content_block_stop', index: 0 }))
  response.write(
    event('message_delta', {
      type: 'message_delta',
      delta: { stop_reason: 'end_turn', stop_sequence: null },
      usage: { output_tokens: 1 }
    })
  )
  response.write(event('message_stop', { type: 'message_stop' }))
  response.end()
}

function responsesStream(response: ServerResponse): void {
  response.writeHead(200, { ...CORS_HEADERS, 'content-type': 'text/event-stream' })
  const event = (name: string, data: object) => `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`
  response.write(
    event('response.created', {
      type: 'response.created',
      response: { id: 'resp_custom', created_at: 0, model: 'custom-model' }
    })
  )
  response.write(
    event('response.output_item.added', {
      type: 'response.output_item.added',
      output_index: 0,
      item: {
        type: 'message',
        id: 'msg_custom',
        status: 'in_progress',
        role: 'assistant',
        content: []
      }
    })
  )
  response.write(
    event('response.output_text.delta', {
      type: 'response.output_text.delta',
      item_id: 'msg_custom',
      output_index: 0,
      delta: 'Done'
    })
  )
  response.write(
    event('response.output_item.done', {
      type: 'response.output_item.done',
      output_index: 0,
      item: {
        type: 'message',
        id: 'msg_custom',
        status: 'completed',
        role: 'assistant',
        content: [{ type: 'output_text', text: 'Done', annotations: [] }]
      }
    })
  )
  response.write(
    event('response.completed', {
      type: 'response.completed',
      response: {
        incomplete_details: null,
        usage: { input_tokens: 1, output_tokens: 1, total_tokens: 2 }
      }
    })
  )
  response.end()
}

function startMockGateway(kind: 'openai' | 'anthropic' | 'responses' = 'openai'): Promise<{
  baseURL: string
  received: ReceivedRequest[]
  close: () => Promise<void>
}> {
  const received: ReceivedRequest[] = []
  const server = createServer((request: IncomingMessage, response: ServerResponse) => {
    let body = ''
    request.on('data', (part: Buffer) => {
      body += part.toString('utf8')
    })
    request.on('end', () => {
      if (request.method === 'OPTIONS') {
        response.writeHead(204, CORS_HEADERS)
        response.end()
        return
      }
      const path = new URL(request.url ?? '/', 'http://localhost').pathname
      const parsed = v.safeParse(v.pipe(v.string(), v.parseJson(), receivedBodySchema), body)
      const json = parsed.success ? parsed.output : null
      received.push({ path, body: json })
      if (kind === 'anthropic') {
        anthropicStream(response)
        return
      }
      if (kind === 'responses') {
        if (json?.stream) responsesStream(response)
        else {
          response.writeHead(200, { ...CORS_HEADERS, 'content-type': 'application/json' })
          response.end(
            JSON.stringify({
              id: 'resp_custom',
              object: 'response',
              created_at: 0,
              status: 'completed',
              model: 'custom-model',
              output: [
                {
                  type: 'message',
                  id: 'msg_custom',
                  status: 'completed',
                  role: 'assistant',
                  content: [{ type: 'output_text', text: 'ok', annotations: [] }]
                }
              ],
              usage: { input_tokens: 1, output_tokens: 1, total_tokens: 2 }
            })
          )
        }
        return
      }
      if (json?.stream) {
        openAIStream(response)
        return
      }
      response.writeHead(200, { ...CORS_HEADERS, 'content-type': 'application/json' })
      response.end(
        JSON.stringify({
          id: 'custom-provider-test',
          object: 'chat.completion',
          created: 0,
          model: 'custom-model',
          choices: [
            { index: 0, message: { role: 'assistant', content: 'ok' }, finish_reason: 'stop' }
          ],
          usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 }
        })
      )
    })
  })
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      const address = server.address()
      if (!address || typeof address === 'string') throw new Error('No mock server address')
      resolve({
        baseURL: `http://127.0.0.1:${address.port}/v1`,
        received,
        close: () =>
          new Promise((done) => {
            server.close(() => done())
          })
      })
    })
  })
}

interface CustomModelOptions {
  baseURL: string
  provider?: 'openai-compatible' | 'anthropic-compatible'
  name?: string
  apiType?: 'completions' | 'responses'
}

/** Adds a model in Settings and saves it; the first saved model becomes the Design model. */
async function addCustomModel(page: Page, options: CustomModelOptions): Promise<void> {
  const provider = options.provider ?? 'openai-compatible'
  await page.getByTestId('app-settings-trigger').click()
  await page.getByTestId('settings-section-ai').click()
  await page.getByTestId('settings-add-model').click()
  const editor = page.getByTestId('settings-model-editor')
  await editor.locator(`[data-provider="${provider}"]`).click()
  await editor.getByLabel('Base URL').fill(options.baseURL)
  if (options.apiType === 'responses') {
    await editor.getByLabel('API type').click()
    await page.getByRole('option', { name: 'Responses' }).click()
  }
  await page.getByLabel('Model ID').click()
  await page.getByRole('option', { name: 'Custom model…' }).click()
  await page.getByTestId('provider-settings-custom-model').fill('custom-model')
  await page.getByLabel('Name').fill(options.name ?? 'Custom Gateway')
  await page.getByTestId('provider-settings-api-key').fill('sk-custom-test')
  await page.getByRole('button', { name: 'Save model' }).click()
}

test('a custom OpenAI-compatible provider becomes the Design model and starts a chat', async ({
  page
}) => {
  const gateway = await startMockGateway()
  try {
    await routeModelCatalog(page)
    await page.goto('/?test')
    await new CanvasHelper(page).waitForInit({ designPanel: false })
    await addCustomModel(page, { baseURL: gateway.baseURL })
    // Saving the first model in Settings is enough to make it the Design model.
    await expect(page.getByTestId('settings-model-assignment-design')).toContainText(
      'Custom Gateway'
    )
    await page.getByTestId('app-settings-done').click()

    const chat = new ChatHarness(page)
    await chat.openChat()
    await chat.submit('Draw a card')
    await expect(chat.assistantMessage()).toContainText('Done', { timeout: 30_000 })
    expect(gateway.received[0]?.path).toBe('/v1/chat/completions')
    expect(gateway.received[0]?.body).toMatchObject({ model: 'custom-model' })
  } finally {
    await gateway.close()
  }
})

test('the Home picker starts a chat with the custom provider', async ({ page }) => {
  const gateway = await startMockGateway()
  try {
    await routeModelCatalog(page)
    await page.goto('/?test')
    await new CanvasHelper(page).waitForInit({ designPanel: false })
    await addCustomModel(page, { baseURL: gateway.baseURL })
    await page.getByTestId('app-settings-done').click()

    await page.getByTestId('tabbar-new').click()
    const home = page.getByTestId('recent-files-home')
    await home.getByTestId('home-model-selector').click()
    await page.getByRole('option', { name: /Custom Gateway/ }).click()
    const prompt = home.getByRole('textbox', { name: 'Describe a design' })
    await prompt.fill('A pricing page with three plans')
    await prompt.press('Enter')
    await expect(home).toBeHidden()
    const chat = new ChatHarness(page)
    await expect(chat.assistantMessage()).toContainText('Done', { timeout: 30_000 })
    expect(gateway.received.length).toBeGreaterThan(0)
  } finally {
    await gateway.close()
  }
})

test('a custom Anthropic-compatible provider starts a chat', async ({ page }) => {
  const gateway = await startMockGateway('anthropic')
  try {
    await routeModelCatalog(page)
    await page.goto('/?test')
    await new CanvasHelper(page).waitForInit({ designPanel: false })
    await addCustomModel(page, {
      baseURL: gateway.baseURL.replace(/\/v1$/, ''),
      provider: 'anthropic-compatible'
    })
    await page.getByTestId('app-settings-done').click()

    const chat = new ChatHarness(page)
    await chat.openChat()
    await chat.submit('Draw a card')
    await expect(chat.assistantMessage()).toContainText('Done', { timeout: 30_000 })
    expect(gateway.received[0]?.path).toBe('/messages')
    expect(gateway.received[0]?.body).toMatchObject({ model: 'custom-model' })
  } finally {
    await gateway.close()
  }
})

test('a custom provider on the Responses API starts a chat', async ({ page }) => {
  const gateway = await startMockGateway('responses')
  try {
    await routeModelCatalog(page)
    await page.goto('/?test')
    await new CanvasHelper(page).waitForInit({ designPanel: false })
    await addCustomModel(page, { baseURL: gateway.baseURL, apiType: 'responses' })
    await page.getByTestId('app-settings-done').click()

    const chat = new ChatHarness(page)
    await chat.openChat()
    await chat.submit('Draw a card')
    await expect(chat.assistantMessage()).toContainText('Done', { timeout: 30_000 })
    expect(gateway.received.some((request) => request.path === '/v1/responses')).toBe(true)
  } finally {
    await gateway.close()
  }
})

test('guided setup connects a custom server and the chat starts', async ({ page }) => {
  const gateway = await startMockGateway()
  try {
    await routeModelCatalog(page)
    await page.goto('/?test')
    await new CanvasHelper(page).waitForInit()
    await page.getByTestId('app-settings-trigger').click()
    await page.getByTestId('settings-section-ai').click()
    await page.getByTestId('settings-run-ai-setup').click()
    const setup = page.getByTestId('ai-setup-dialog')
    await setup.getByRole('button', { name: 'Continue' }).click()
    await setup.getByRole('checkbox', { name: 'Local model or company server' }).click()
    await setup.getByRole('button', { name: 'Continue' }).click()
    await setup.getByRole('textbox', { name: 'Base URL' }).fill(gateway.baseURL)
    await setup.getByRole('textbox', { name: 'Model ID' }).fill('custom-model')
    await setup.getByLabel('API Key').fill('sk-custom-test')
    await setup.getByRole('button', { name: 'Test connection' }).click()
    const next = setup.getByRole('button', { name: 'Continue' })
    await expect(next).toBeEnabled({ timeout: 15_000 })
    await next.click()
    await setup.getByRole('button', { name: 'Finish setup' }).click()
    await expect(setup.getByRole('heading', { name: 'AI is ready' })).toBeVisible()
    await setup.getByRole('button', { name: 'Done' }).click()
    await page.getByTestId('app-settings-done').click()
    await expect(page.getByTestId('app-settings-dialog')).toBeHidden()

    const chat = new ChatHarness(page)
    await chat.openChat()
    await chat.submit('Draw a card')
    await expect(chat.assistantMessage()).toContainText('Done', { timeout: 30_000 })
    expect(gateway.received.some((request) => request.body?.stream === true)).toBe(true)
  } finally {
    await gateway.close()
  }
})
