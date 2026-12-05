import { describe, expect, test } from 'bun:test'

import type { LanguageModel } from 'ai'

import { SceneGraph } from '@pairdraw/scene-graph'

import {
  boundedImageScale,
  inspectRenderedDesign,
  type VisualInspectionDependencies
} from '@/app/ai/tools/vision/inspect'
import { renderForModel } from '@/app/ai/tools/vision/render'
import type { EditorStore } from '@/app/editor/session/create'

import { asDouble } from '#tests/helpers/doubles'

describe('isolated visual inspection', () => {
  test('bounds renders and forwards only textual findings to the caller', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, { width: 2560, height: 1600 })
    const rendered: Array<{ ids: string[]; scale: number }> = []
    const inspections: unknown[] = []
    const store = asDouble<EditorStore>({
      graph,
      state: { currentPageId: page.id, selectedIds: new Set([frame.id]) },
      renderExportImage: async (ids: string[], scale: number) => {
        rendered.push({ ids, scale })
        return new Uint8Array([1, 2, 3])
      }
    })
    const dependencies: VisualInspectionDependencies = {
      createRuntime: async () =>
        ({
          kind: 'direct',
          model: {} as LanguageModel,
          role: {
            requestedRole: 'vision',
            profile: {
              modelID: 'anthropic/claude-sonnet-4.6',
              customModelID: '',
              maxOutputTokens: 8000,
              thinkingLevel: 'low'
            },
            connection: { providerID: 'openrouter' }
          }
        }) as never,
      inspect: async (options) => {
        inspections.push(options)
        return { text: 'Align the button with the form edge.' } as never
      }
    }

    const result = await inspectRenderedDesign(store, {}, dependencies)

    expect(rendered).toEqual([{ ids: [frame.id], scale: 0.5 }])
    expect(result).toEqual({
      analysis: 'Align the button with the form edge.',
      inspectedNodeIds: [frame.id],
      image: { width: 1280, height: 800 }
    })
    const request = inspections[0] as {
      maxOutputTokens: number
      providerOptions?: unknown
      messages: Array<{ content: Array<{ type: string; data?: Uint8Array }> }>
    }
    expect(request.maxOutputTokens).toBe(1200)
    expect(request.providerOptions).toEqual({ openrouter: { reasoning: { effort: 'low' } } })
    expect(request.messages[0]?.content[1]?.type).toBe('file')
    expect(request.messages[0]?.content[1]?.data).toEqual(new Uint8Array([1, 2, 3]))
    expect(result).not.toHaveProperty('base64')
  })

  test('never upscales bounded images', () => {
    expect(boundedImageScale(640, 400)).toBe(1)
    expect(boundedImageScale(2560, 1600)).toBe(0.5)
  })

  test('inspectRenderedDesign and renderForModel measure a child inside a 90° rotated frame', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      x: 0,
      y: 0,
      width: 2560,
      height: 1600,
      rotation: 90
    })
    const child = graph.createNode('RECTANGLE', frame.id, {
      x: 0,
      y: 0,
      width: 2560,
      height: 1600
    })
    const rendered: Array<{ ids: string[]; scale: number }> = []
    const store = asDouble<EditorStore>({
      graph,
      state: { currentPageId: page.id, selectedIds: new Set([child.id]) },
      renderExportImage: async (ids: string[], scale: number) => {
        rendered.push({ ids, scale })
        return new Uint8Array([1, 2, 3])
      }
    })
    const dependencies: VisualInspectionDependencies = {
      createRuntime: async () =>
        ({
          kind: 'direct',
          model: {} as LanguageModel,
          role: {
            requestedRole: 'vision',
            profile: {
              modelID: 'anthropic/claude-sonnet-4.6',
              customModelID: '',
              maxOutputTokens: 8000,
              thinkingLevel: 'low'
            },
            connection: { providerID: 'openrouter' }
          }
        }) as never,
      inspect: async () => ({ text: 'Looks balanced.' }) as never
    }

    const inspected = await inspectRenderedDesign(store, { ids: [child.id] }, dependencies)
    const modelRender = await renderForModel(store, [child.id], page.id)

    expect(rendered).toEqual([
      { ids: [child.id], scale: 0.5 },
      { ids: [child.id], scale: 0.5 }
    ])
    expect(inspected).toEqual({
      analysis: 'Looks balanced.',
      inspectedNodeIds: [child.id],
      image: { width: 800, height: 1280 }
    })
    expect(modelRender).toEqual({
      png: new Uint8Array([1, 2, 3]),
      width: 800,
      height: 1280
    })
  })

  test('inspectRenderedDesign and renderForModel measure a rotated child with shadow inside a flipX frame', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      x: 0,
      y: 0,
      width: 2000,
      height: 2000,
      flipX: true
    })
    const child = graph.createNode('RECTANGLE', frame.id, {
      x: 100,
      y: 100,
      width: 1000,
      height: 500,
      rotation: 90,
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 600, y: 100 },
          radius: 0,
          spread: 0,
          visible: true,
          blendMode: 'NORMAL',
          showShadowBehindNode: true
        }
      ]
    })
    const rendered: Array<{ ids: string[]; scale: number }> = []
    const store = asDouble<EditorStore>({
      graph,
      state: { currentPageId: page.id, selectedIds: new Set([child.id]) },
      renderExportImage: async (ids: string[], scale: number) => {
        rendered.push({ ids, scale })
        return new Uint8Array([4, 5, 6])
      }
    })
    const dependencies: VisualInspectionDependencies = {
      createRuntime: async () =>
        ({
          kind: 'direct',
          model: {} as LanguageModel,
          role: {
            requestedRole: 'vision',
            profile: {
              modelID: 'anthropic/claude-sonnet-4.6',
              customModelID: '',
              maxOutputTokens: 8000,
              thinkingLevel: 'low'
            },
            connection: { providerID: 'openrouter' }
          }
        }) as never,
      inspect: async () => ({ text: 'Shadow fits.' }) as never
    }

    const inspected = await inspectRenderedDesign(store, { ids: [child.id] }, dependencies)
    const modelRender = await renderForModel(store, [child.id], page.id)

    expect(rendered).toEqual([
      { ids: [child.id], scale: 0.8 },
      { ids: [child.id], scale: 0.8 }
    ])
    expect(inspected).toEqual({
      analysis: 'Shadow fits.',
      inspectedNodeIds: [child.id],
      image: { width: 480, height: 1280 }
    })
    expect(modelRender).toEqual({
      png: new Uint8Array([4, 5, 6]),
      width: 480,
      height: 1280
    })
  })
})
