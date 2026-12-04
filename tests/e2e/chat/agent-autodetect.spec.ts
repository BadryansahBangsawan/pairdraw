import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { expect, test, type Page } from '@playwright/test'

import {
  startCompanion,
  systemAgentPrograms,
  type Companion,
  type CompanionOptions
} from '#tests/helpers/agents/companion'
import { waitForHome } from '#tests/helpers/boot'
import { ChatHarness } from '#tests/helpers/chat/harness'
import { addProfile, setDesignProfile } from '#tests/helpers/chat/profiles'
import { EDITOR_SETUP_TIMEOUT_MS } from '#tests/helpers/timeouts'

/**
 * A fresh web app paired with a companion of its own, which looks for coding agents on that
 * computer: with no AI model set up, a prompt on Home uses the one it finds instead of asking
 * for setup. The companion's PATH and home hold only Node, Bun, and, where a test wants one, a
 * stand-in `claude-agent-acp`, so the agents the machine running the test installed stay out.
 */
test.skip(process.platform === 'win32', 'The stand-in agent is a shell script')

const companions: { companion: Companion; dir: string }[] = []
test.afterEach(() => {
  for (const { companion, dir } of companions.splice(0)) {
    companion.child.kill('SIGINT')
    rmSync(dir, { recursive: true, force: true })
  }
})

/** Opens Home from the companion's link and confirms the pairing, as a person does. */
async function openPaired(page: Page, baseURL: string | undefined, options: CompanionOptions) {
  const dir = mkdtempSync(join(tmpdir(), 'pairdraw-autodetect-e2e-'))
  const companion = await startCompanion(new URL('/', baseURL).href, dir, {
    isolated: true,
    ...options
  })
  companions.push({ companion, dir })
  await page.goto(companion.link)
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toContainText(companion.fingerprint, { timeout: EDITOR_SETUP_TIMEOUT_MS })
  await dialog.getByRole('button', { name: 'Connect' }).click()
  await expect(dialog).toBeHidden()
  const home = page.getByTestId('recent-files-home')
  await waitForHome(page)
  return { home, prompt: home.getByRole('textbox', { name: 'Describe a design' }) }
}

test('a prompt on Home runs the coding agent on this computer without setup', async ({
  page,
  baseURL
}) => {
  test.setTimeout(120_000)
  const { prompt } = await openPaired(page, baseURL, { agent: true })
  // "Something else" sends the words alone, which is what the echoing agent answers with.
  await page.getByRole('button', { name: 'Something else…' }).click()
  await prompt.fill('A pricing page with three plans')
  await prompt.press('Enter')

  const chat = new ChatHarness(page)
  await expect(chat.chatColumn).toBeVisible({ timeout: 60_000 })
  await expect(chat.assistantMessage()).toContainText('echo: A pricing page with three plans', {
    timeout: 60_000
  })
  await expect(page.getByTestId('ai-setup-dialog')).toHaveCount(0)
  await expect(chat.profileTrigger).toContainText('Claude Code')

  // The chat names the agent it switched to, and changing it opens the model picker.
  const notice = chat.chatColumn.getByRole('status').filter({ hasText: 'Claude Code' })
  await expect(notice).toBeVisible()
  await notice.getByRole('button', { name: 'Change' }).click()
  await expect(page.getByRole('listbox')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('listbox')).toBeHidden()
})

test('looking for an agent keeps the sign-in probe’s diagnostics out of the error log', async ({
  page,
  baseURL
}) => {
  test.setTimeout(90_000)
  const errors: string[] = []
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  const { prompt } = await openPaired(page, baseURL, { agent: true })
  await page.getByRole('button', { name: 'Something else…' }).click()
  await prompt.fill('A pricing page with three plans')
  await prompt.press('Enter')

  const chat = new ChatHarness(page)
  await expect(chat.profileTrigger).toContainText('Claude Code', { timeout: 60_000 })
  // The adapter's start-up lines are diagnostics of a probe that is expected to run, not errors.
  expect(errors.filter((text) => text.includes('sign-in'))).toEqual([])
})

test('without an agent on this computer, a prompt on Home opens guided setup and keeps the prompt', async ({
  page,
  baseURL
}) => {
  test.skip(
    systemAgentPrograms().length > 0,
    'The companion finds the agents installed in system folders, which a test cannot hide'
  )
  test.setTimeout(60_000)
  const { home, prompt } = await openPaired(page, baseURL, { agent: false })
  await prompt.fill('A sign-in screen')
  await prompt.press('Enter')

  const setup = page.getByTestId('ai-setup-dialog')
  await expect(setup).toBeVisible({ timeout: 30_000 })
  await page.keyboard.press('Escape')
  await expect(setup).toBeHidden()
  await expect(home).toBeVisible()
  await expect(prompt).toHaveValue('A sign-in screen')
})
test('an ACP design model shows both chips on Home and switches there', async ({
  page,
  baseURL
}) => {
  test.setTimeout(120_000)
  await openPaired(page, baseURL, { agent: true })
  await addProfile(page, 'Claude Code', 'acp:claude-code')
  await addProfile(page, 'Codex', 'acp:codex')
  await setDesignProfile(page, 'Claude Code')
  const home = page.getByTestId('recent-files-home')
  const identity = home.getByTestId('home-model-selector')
  const agentChip = home.locator('[data-slot="home-prompt-agent"]')
  await expect(agentChip).toContainText('Claude Code')
  await expect(identity).toHaveAccessibleName('Model: Claude Code')
  const choose = async (name: RegExp) => {
    await identity.click()
    await page.getByRole('option', { name }).click()
  }
  await choose(/Codex/)
  await expect(agentChip).toContainText('Codex')
  await expect(identity).toHaveAccessibleName('Model: Codex')
  await choose(/Claude Code/)
  await expect(agentChip).toContainText('Claude Code')
})
test('Antigravity CLI joins the design agents Home offers', async ({ page, baseURL }) => {
  test.setTimeout(120_000)
  await openPaired(page, baseURL, { agent: true })
  await addProfile(page, 'agy', 'acp:agy')
  await setDesignProfile(page, 'agy')
  const home = page.getByTestId('recent-files-home')
  const identity = home.getByTestId('home-model-selector')
  // A coding agent that cannot name a session model yet shows its agent chip alone.
  await expect(home.locator('[data-slot="home-prompt-agent"]')).toContainText('agy')
  await expect(identity).toHaveAccessibleName('Model: agy')
})
