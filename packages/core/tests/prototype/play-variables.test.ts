import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import type { PrototypeNodeAction } from '@pairdraw/scene-graph'

import { createPlayScenes } from '#core/prototype/scenes'
import type { PlaySession } from '#core/prototype/session'

function document() {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const collection = graph.createCollection('State')
  const count = graph.createVariable('count', 'FLOAT', collection.id, 0)
  const a = graph.createNode('FRAME', pageId, { name: 'A', x: 0, width: 200, height: 200 })
  const b = graph.createNode('FRAME', pageId, { name: 'B', x: 300, width: 200, height: 200 })
  const button = graph.createNode('FRAME', a.id, {
    name: 'Button',
    width: 60,
    height: 30,
    prototypeReactions: [
      {
        id: '2:30',
        trigger: { type: 'ON_CLICK', delay: 0 },
        actions: [
          {
            type: 'SET_VARIABLE',
            variableId: count.id,
            value: {
              kind: 'expression',
              fn: 'ADDITION',
              args: [
                { kind: 'alias', variableId: count.id },
                { kind: 'number', value: 1 }
              ]
            }
          }
        ]
      }
    ]
  })
  return { graph, collection, count, a, b, button }
}

const session = (frameId: string): PlaySession => ({
  frameId,
  startFrameId: frameId,
  history: [],
  overlays: []
})

test('a click writes a number variable into the frame copy only', () => {
  const { graph, count, a, button } = document()
  const play = createPlayScenes(() => graph)
  const first = (button.prototypeReactions[0]?.actions ?? [])[0]
  if (!first) throw new Error('missing action')
  const click = {
    sourceId: button.id,
    action: first,
    transition: null
  }
  const step = play.run(session(a.id), click)
  expect(step.repaint).toBe(true)
  expect(step.changed).toBeNull()
  const copied = play.graphFor(a.id).variables.get(count.id)
  expect(Object.values(copied?.valuesByMode ?? {})[0]).toBe(1)
  const original = graph.variables.get(count.id)
  expect(Object.values(original?.valuesByMode ?? {})[0]).toBe(0)
})

test('a conditional runs the branch its variable picks', () => {
  const { graph, count, a, b, button } = document()
  const navigate = (nodeId: string): PrototypeNodeAction => ({
    type: 'NODE',
    nodeId,
    navigation: 'NAVIGATE',
    transition: { type: 'INSTANT', duration: 0 },
    overlayPosition: 'CENTER'
  })
  graph.updateNode(button.id, {
    prototypeReactions: [
      {
        id: '2:30',
        trigger: { type: 'ON_CLICK', delay: 0 },
        actions: [
          { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 1 } },
          {
            type: 'CONDITIONAL',
            blocks: [
              {
                condition: {
                  kind: 'expression',
                  fn: 'EQUALS',
                  args: [
                    { kind: 'alias', variableId: count.id },
                    { kind: 'number', value: 1 }
                  ]
                },
                actions: [navigate(b.id)]
              },
              { actions: [navigate(a.id)] }
            ]
          }
        ]
      }
    ]
  })
  const play = createPlayScenes(() => graph)
  const actions = button.prototypeReactions[0]?.actions ?? []
  const [set, conditional] = actions
  if (!set || !conditional) throw new Error('missing actions')
  play.run(session(a.id), { sourceId: button.id, action: set, transition: null })
  const step = play.run(session(a.id), {
    sourceId: button.id,
    action: conditional,
    transition: null
  })
  expect(step.session.frameId).toBe(b.id)
  expect(step.action).toMatchObject({ type: 'NODE', nodeId: b.id })
})

test('resolves a conditional to the action it would run, or refuses its condition', () => {
  const { graph, count, a, b } = document()
  const navigate = (nodeId: string): PrototypeNodeAction => ({
    type: 'NODE',
    nodeId,
    navigation: 'NAVIGATE',
    transition: { type: 'INSTANT', duration: 0 },
    overlayPosition: 'CENTER'
  })
  const conditional = {
    type: 'CONDITIONAL' as const,
    blocks: [
      {
        condition: {
          kind: 'expression' as const,
          fn: 'EQUALS',
          args: [
            { kind: 'alias' as const, variableId: count.id },
            { kind: 'number' as const, value: 0 }
          ]
        },
        actions: [navigate(a.id)]
      },
      { actions: [navigate(b.id)] }
    ]
  }
  const play = createPlayScenes(() => graph)
  expect(play.resolve(conditional)).toMatchObject({ action: { type: 'NODE', nodeId: a.id } })

  const refused = play.resolve({
    type: 'CONDITIONAL',
    blocks: [{ condition: { kind: 'alias', variableId: '9:9' }, actions: [navigate(b.id)] }]
  })
  expect(refused).toMatchObject({ refused: expect.stringContaining('9:9') })
})

test('a conditional runs every action in the taken branch in order', () => {
  const { graph, count, a, b, button } = document()
  const navigate = (nodeId: string): PrototypeNodeAction => ({
    type: 'NODE',
    nodeId,
    navigation: 'NAVIGATE',
    transition: { type: 'DISSOLVE', duration: 0.4 },
    overlayPosition: 'CENTER'
  })
  const conditional = {
    type: 'CONDITIONAL' as const,
    blocks: [
      {
        condition: {
          kind: 'expression' as const,
          fn: 'EQUALS',
          args: [
            { kind: 'alias' as const, variableId: count.id },
            { kind: 'number' as const, value: 0 }
          ]
        },
        actions: [
          {
            type: 'SET_VARIABLE' as const,
            variableId: count.id,
            value: {
              kind: 'expression' as const,
              fn: 'ADDITION',
              args: [
                { kind: 'alias' as const, variableId: count.id },
                { kind: 'number' as const, value: 1 }
              ]
            }
          },
          {
            type: 'SET_VARIABLE' as const,
            variableId: count.id,
            value: {
              kind: 'expression' as const,
              fn: 'ADDITION',
              args: [
                { kind: 'alias' as const, variableId: count.id },
                { kind: 'number' as const, value: 10 }
              ]
            }
          },
          navigate(b.id)
        ]
      },
      { actions: [navigate(a.id)] }
    ]
  }
  const play = createPlayScenes(() => graph)
  const step = play.run(session(a.id), {
    sourceId: button.id,
    action: conditional,
    transition: null
  })
  expect(step.repaint).toBe(true)
  expect(step.session.frameId).toBe(b.id)
  expect(step.action).toMatchObject({
    type: 'NODE',
    nodeId: b.id,
    transition: { type: 'DISSOLVE', duration: 0.4 }
  })
  const updated = play.graphFor(b.id).variables.get(count.id)
  expect(Object.values(updated?.valuesByMode ?? {})[0]).toBe(11)
})
