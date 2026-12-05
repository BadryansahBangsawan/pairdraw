import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { FigmaAPI } from '#core/figma-api'
import { syncTokens, tokenDrift } from '#core/tools/codegen/token-sync'

const CSS = `:root {
  --color-brand: #3b82f6;
  --color-accent: #10b981;
}`

describe('token_drift and sync_tokens with soft-deleted variable tombstones', () => {
  test('reports a tombstone-deleted variable as deleted instead of added and does not recreate it on skip', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    const files = [{ path: 'tokens.css', text: CSS }]

    await syncTokens.execute(figma, { files, conflicts: 'skip', limit: 50 })
    const brand = graph.getLiveVariables().find((v) => v.name.includes('brand'))
    expect(brand).toBeDefined()
    if (!brand) return

    // Soft-delete the variable (as a Figma-deleted variable kept as a tombstone for bindings).
    graph.addVariable({ ...brand, deleted: true })
    expect(graph.getLiveVariables().some((v) => v.id === brand.id)).toBe(false)

    const drift = await tokenDrift.execute(figma, { files, include_layers: false, limit: 50 })
    expect(drift).toMatchObject({
      drift: [expect.objectContaining({ kind: 'deleted', variableId: brand.id })]
    })

    // Syncing with conflicts: 'skip' must leave the deleted variable undecided, not recreate it.
    await syncTokens.execute(figma, { files, conflicts: 'skip', limit: 50 })
    expect(graph.getLiveVariables().filter((v) => v.name.includes('brand'))).toHaveLength(0)
  })

  test('does not report a tombstone-deleted variable as missing when it is also removed from code', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    const files = [{ path: 'tokens.css', text: CSS }]

    await syncTokens.execute(figma, { files, conflicts: 'skip', limit: 50 })
    const brand = graph.getLiveVariables().find((v) => v.name.includes('brand'))
    expect(brand).toBeDefined()
    if (!brand) return

    graph.addVariable({ ...brand, deleted: true })

    const withoutBrand = [{ path: 'tokens.css', text: `:root { --color-accent: #10b981; }` }]
    const drift = await tokenDrift.execute(figma, {
      files: withoutBrand,
      include_layers: false,
      limit: 50
    })
    expect(drift).toMatchObject({ drift: [] })
  })

  test('does not make an empty collection when every variable of a deleted collection is kept deleted', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    const files = [{ path: 'tokens.css', text: CSS }]

    await syncTokens.execute(figma, { files, conflicts: 'skip', limit: 50 })
    const [collection] = graph.getLiveCollections()
    expect(collection).toBeDefined()
    if (!collection) return
    for (const variable of graph.getLiveVariables()) graph.addVariable({ ...variable, deleted: true })
    graph.addCollection({ ...collection, deleted: true })

    for (const conflicts of ['skip', 'canvas'] as const) {
      await syncTokens.execute(figma, { files, conflicts, limit: 50 })
      expect(graph.getLiveVariables()).toEqual([])
      expect(graph.getLiveCollections()).toEqual([])
    }
  })
})
