import { describe, expect, it } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { FIXTURES } from '#core-tests/helpers/paths'

import { SceneGraph } from '@pairdraw/scene-graph'
import type { SceneNode } from '@pairdraw/scene-graph'

import { readCodeDocument } from '#core/io/formats/code/read'
import { bindCodeTokens } from '#core/io/formats/code/tokens'

function fixture(name: string): string {
  return readFileSync(join(FIXTURES, 'paste-code', name), 'utf8')
}

function roots(graph: SceneGraph): SceneNode[] {
  const page = graph.getPages()[0]
  return page ? graph.getChildren(page.id) : []
}

function byName(graph: SceneGraph, name: string): SceneNode {
  const node = [...graph.getAllNodes()].find((candidate) => candidate.name === name)
  if (!node) throw new Error(`Missing ${name}`)
  return node
}

describe('reading pasted code into layers', () => {
  it('builds the Paper Tailwind frame with its layout, padding, and text', async () => {
    const { graph, report } = await readCodeDocument(fixture('paper-tailwind.tsx'))

    const [frame] = roots(graph)
    expect(frame?.type).toBe('FRAME')
    expect([frame?.width, frame?.height]).toEqual([1024, 640])
    expect(frame?.layoutMode).toBe('VERTICAL')
    expect(frame?.paddingTop).toBe(96)
    expect(frame?.paddingLeft).toBe(64)
    expect(frame?.itemSpacing).toBe(32)
    expect(report.layers).toBeGreaterThan(10)

    const heading = [...graph.getAllNodes()].find(
      (node) => node.type === 'TEXT' && node.text === 'Design that ships as code'
    )
    expect(heading?.type).toBe('TEXT')
    expect(heading.text).toBe('Design that ships as code')
    expect(heading?.fontSize).toBe(56)
    expect(heading?.lineHeight).toMatchObject({ value: 64 })
  })

  it('builds the same layout from inline React CSS without a stylesheet', async () => {
    const { graph } = await readCodeDocument(fixture('paper-react-css.tsx'))

    const [frame] = roots(graph)
    expect(frame?.layoutMode).toBe('VERTICAL')
    expect([frame?.width, frame?.height]).toEqual([1024, 640])
    expect(frame?.paddingTop).toBe(96)
    expect(frame?.itemSpacing).toBe(32)
  })

  it('needs the theme a shadcn paste names before its colour classes apply', async () => {
    const html = fixture('plain-changelog.html')
    const { graph } = await readCodeDocument(html)
    expect(byName(graph, 'wrap').layoutMode).toBe('VERTICAL')

    const login = fixture('shadcn-login-page.tsx')
    const bare = await readCodeDocument(login)
    expect(byName(bare.graph, 'Div').fills).toHaveLength(0)

    const themed = await readCodeDocument(login, { css: fixture('theme-shadcn-globals.css') })
    expect(byName(themed.graph, 'Div').fills.length).toBeGreaterThan(0)
  })

  it('binds a pasted colour to the document variable with that exact value', async () => {
    const { graph, report } = await readCodeDocument(
      '<div class="bg-[#4F46E5] p-4"><span class="text-[#4F46E5]">Hi</span></div>'
    )
    const target = new SceneGraph()
    const primary = target.createVariable(
      'primary',
      'COLOR',
      target.createCollection('Colors').id,
      {
        r: 79 / 255,
        g: 70 / 255,
        b: 229 / 255,
        a: 1
      }
    )

    bindCodeTokens(graph, target, report)

    const box = roots(graph)[0]
    expect(box?.boundVariables['fills/0/color']).toBe(primary.id)
    expect(report.tokensBound).toBeGreaterThan(0)
  })

  it('binds nothing when two variables hold the same value, and says why', async () => {
    const { graph, report } = await readCodeDocument('<div class="bg-[#4F46E5] p-4">Hi</div>')
    const target = new SceneGraph()
    const collectionId = target.createCollection('Colors').id
    const value = { r: 79 / 255, g: 70 / 255, b: 229 / 255, a: 1 }
    for (const name of ['primary', 'accent']) {
      target.createVariable(name, 'COLOR', collectionId, value)
    }

    bindCodeTokens(graph, target, report)

    const box = roots(graph)[0]
    expect(box?.boundVariables['fills/0/color']).toBeUndefined()
    expect(report.tokensAmbiguous).toBeGreaterThan(0)
  })

  it('keeps a paste readable when its own stylesheet imports files it does not carry', async () => {
    const { graph } = await readCodeDocument(fixture('shadcn-card-usage.tsx'), {
      css: '@import "some-project/theme.css";\n.card { color: #111111; }'
    })
    expect(roots(graph).length).toBeGreaterThan(0)
  })

  it('reads a plain HTML paste as layers', async () => {
    const { graph, kind } = await readCodeDocument(fixture('plain-changelog.html'))
    expect(kind).toBe('html')
    const section = byName(graph, 'wrap')
    expect(section.layoutMode).toBe('VERTICAL')
    // A pasted image keeps its box and its source, without downloading it.
    const image = byName(graph, 'avatar')
    expect(
      image.pluginData?.some((entry) => entry.value === 'https://example.com/avatar.png')
    ).toBe(true)
  })

  it('refuses text that is not code', async () => {
    await expect(readCodeDocument(fixture('negative-prose.txt'))).rejects.toThrow()
    await expect(readCodeDocument(fixture('negative-css-only.css'))).rejects.toThrow()
  })
})
