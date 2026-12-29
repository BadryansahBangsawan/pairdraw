import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'

import { EN, EN_PROG, SITE_GROUPS } from '#docs-config/labels'
import { sdkSidebar } from '#docs-config/sdk-sidebar'
import {
  developmentSidebar,
  guideSidebar,
  programmableSidebar,
  referenceSidebar,
  siteSidebar,
  userGuideSidebar
} from '#docs-config/sidebars'
import { AGENTS, setupFor } from '#docs-config/theme/landing/agents/agents'
import { playCode, PLAYS } from '#docs-config/theme/landing/playable/play'
import { siteMessages } from '#docs-config/theme/landing/site/messages'
import { titleSize } from '#docs-config/theme/landing/ui/title'

import { repoPath } from '#tests/helpers/paths'

interface Item {
  link?: string
  items?: Item[]
}
const links = (items: Item[]): string[] =>
  items.flatMap((item) => [...(item.link ? [item.link] : []), ...links(item.items ?? [])])

describe('the one sidebar of the docs', () => {
  test('holds every page the separate sidebars held', () => {
    const before = links([
      ...guideSidebar('', EN),
      ...userGuideSidebar('', EN),
      ...programmableSidebar('', EN_PROG),
      ...sdkSidebar(''),
      ...referenceSidebar('', 'Reference', EN),
      ...developmentSidebar('', 'Development', EN)
    ])
    const now = links(siteSidebar('', EN, EN_PROG, SITE_GROUPS.en, sdkSidebar('')))
    expect(new Set(now)).toEqual(new Set(before))
    expect(now.length).toBe(new Set(now).size)
  })
})

describe('the setup an agent is given', () => {
  test('matches the MCP page of the docs', () => {
    const page = readFileSync(repoPath('packages/docs/programmable/mcp-server.md'), 'utf8')
    for (const { id } of AGENTS) {
      const setup = setupFor(id)
      // Nothing is installed: the line names the place in the app that writes the entry.
      expect(setup.install).toBe('# Pairdraw → Settings → AI assistants')
      expect(page).toContain('**Settings → AI assistants**')
      if (setup.kind === 'command') expect(page).toContain(setup.command)
      else {
        expect(page).toContain(`\`${setup.file}\``)
        expect(JSON.parse(setup.command)).toEqual({
          mcpServers: { pairdraw: { command: '/full/path/to/pairdraw-mcp' } }
        })
      }
    }
  })
})

describe('a title', () => {
  test('keeps the drawn size when it fits and shrinks when a language is longer', () => {
    expect(titleSize('Draw a box. Your agent fills it.', 128, 720, 3)).toBe(128)
    const german = titleSize('Schließ den Agenten an, den du schon hast.', 118, 860, 2)
    expect(german).toBeLessThan(118)
    expect(german).toBeGreaterThan(48)
  })
})

describe('an example you can play with', () => {
  const written = (lines: { text: string }[]) => lines.map((line) => line.text.trim())

  test('says the same in CSS, JSX and words', () => {
    const code = playCode('auto-layout', { choice: 'row', value: 36 })
    expect(written(code.css)).toEqual([
      'display: flex;',
      'flex-direction: row;',
      'gap: 36px;',
      'padding: 24px;'
    ])
    expect(written(code.jsx)).toContain('gap={36}')
    expect(code.ask({ row: 'a gap of {value}' })).toBe('a gap of 36')
  })

  test('has a sentence for every choice in every language', () => {
    for (const messages of Object.values(siteMessages)) {
      for (const [kind, play] of Object.entries(PLAYS)) {
        const sentences: Record<string, string> = messages.play.ask[kind as keyof typeof PLAYS]
        expect(Object.keys(sentences)).toEqual([...play.choices])
      }
    }
  })
})

test('every language has the words of the header, the 404 page and the examples', () => {
  const shape = (value: unknown): unknown =>
    typeof value === 'object' && value !== null
      ? Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, shape(inner)]))
      : typeof value
  const { en, ...others } = siteMessages
  expect(Object.keys(others).toSorted()).toEqual(['de', 'es', 'fr', 'it', 'pl', 'ru'])
  for (const messages of Object.values(others)) expect(shape(messages)).toEqual(shape(en))
})

test('code on its dark ground keeps the dark colours in the light theme', () => {
  const css = (path: string) => readFileSync(repoPath(`packages/docs/${path}`), 'utf8')
  // VitePress renames the class of its code blocks between versions; the site's rule has to follow.
  const styles = 'node_modules/vitepress/dist/client/theme-default/styles/components'
  const light = /^(html:not\(\.dark\) [^{]+) \{\n {2}color: var\(--shiki-light/m.exec(
    css(`${styles}/vp-code.css`)
  )?.[1]
  expect(light).toBeDefined()
  expect(css('.vitepress/theme/docs.css')).toContain(
    `${light} {\n  color: var(--shiki-dark, inherit);`
  )
})
