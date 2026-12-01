import { expect, setDefaultTimeout, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import {
  SceneGraph,
  type PrototypeAction,
  type PrototypeVariableValue,
  type SceneNode
} from '@pairdraw/scene-graph'

setDefaultTimeout(60_000)

const number = (value: number): PrototypeVariableValue => ({ kind: 'number', value })
const expression = (fn: string, ...args: PrototypeVariableValue[]): PrototypeVariableValue => ({
  kind: 'expression',
  fn,
  args
})

async function roundTrip(actions: PrototypeAction[]) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const collection = graph.createCollection('State')
  const count = graph.createVariable('count', 'FLOAT', collection.id, 0)
  const targetA = graph.createNode('FRAME', pageId, { name: 'A', x: 0 })
  const targetB = graph.createNode('FRAME', pageId, { name: 'B', x: 500 })
  graph.createNode('FRAME', pageId, {
    name: 'Button',
    prototypeReactions: [{ id: '2:30', trigger: { type: 'ON_CLICK', delay: 0 }, actions }]
  })
  const bytes = await exportFigFile(graph)
  const reopened = await parseFigFile(bytes.slice().buffer)
  const button = [...reopened.getAllNodes()].find((node) => node.name === 'Button')
  return {
    actions: button?.prototypeReactions[0]?.actions ?? [],
    reopened,
    count,
    targetA,
    targetB
  }
}

test('set variable keeps literals, aliases and expressions', async () => {
  const { actions } = await roundTrip([
    { type: 'SET_VARIABLE', variableId: '1:2', value: number(3) },
    { type: 'SET_VARIABLE', variableId: '1:2', value: { kind: 'alias', variableId: '1:2' } },
    { type: 'SET_VARIABLE', variableId: '1:2', value: expression('ADDITION', number(1), number(2)) }
  ])
  expect(actions).toHaveLength(3)
  expect(actions[0]).toMatchObject({ type: 'SET_VARIABLE', value: { kind: 'number', value: 3 } })
  expect(actions[1]).toMatchObject({ type: 'SET_VARIABLE', value: { kind: 'alias' } })
  expect(actions[2]).toMatchObject({
    type: 'SET_VARIABLE',
    value: { kind: 'expression', fn: 'ADDITION' }
  })
})

test('set variable keeps boolean, string and colour values', async () => {
  const swatch = { r: 0.2, g: 0.4, b: 0.6, a: 1 }
  const { actions } = await roundTrip([
    { type: 'SET_VARIABLE', variableId: '1:2', value: { kind: 'boolean', value: false } },
    { type: 'SET_VARIABLE', variableId: '1:2', value: { kind: 'string', value: 'hello' } },
    { type: 'SET_VARIABLE', variableId: '1:2', value: { kind: 'color', value: swatch } }
  ])
  expect(actions[0]).toMatchObject({
    type: 'SET_VARIABLE',
    value: { kind: 'boolean', value: false }
  })
  expect(actions[1]).toMatchObject({
    type: 'SET_VARIABLE',
    value: { kind: 'string', value: 'hello' }
  })
  expect(actions[2]).toMatchObject({ type: 'SET_VARIABLE', value: { kind: 'color' } })
  const color = actions[2]?.type === 'SET_VARIABLE' ? actions[2].value : undefined
  if (color?.kind !== 'color') throw new Error('not a colour')
  expect(color.value.r).toBeCloseTo(swatch.r, 5)
  expect(color.value.g).toBeCloseTo(swatch.g, 5)
  expect(color.value.b).toBeCloseTo(swatch.b, 5)
  expect(color.value.a).toBeCloseTo(swatch.a, 5)
})

test('change mode and conditional blocks keep their targets and nesting', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const collection = graph.createCollection('State')
  const count = graph.createVariable('count', 'FLOAT', collection.id, 0)
  const targetA = graph.createNode('FRAME', pageId, { name: 'A' })
  const targetB = graph.createNode('FRAME', pageId, { name: 'B' })
  const mode = collection.modes[0]
  if (!mode) throw new Error('no mode')
  const button = graph.createNode('FRAME', pageId, {
    name: 'Button',
    prototypeReactions: [
      {
        id: '2:30',
        trigger: { type: 'ON_CLICK', delay: 0 },
        actions: [
          { type: 'SET_VARIABLE_MODE', collectionId: collection.id, modeId: mode.modeId },
          {
            type: 'CONDITIONAL',
            blocks: [
              {
                condition: expression('EQUALS', { kind: 'alias', variableId: count.id }, number(1)),
                actions: [
                  {
                    type: 'NODE',
                    nodeId: targetA.id,
                    navigation: 'NAVIGATE',
                    transition: { type: 'INSTANT', duration: 0 },
                    overlayPosition: 'CENTER'
                  }
                ]
              },
              {
                actions: [
                  {
                    type: 'NODE',
                    nodeId: targetB.id,
                    navigation: 'NAVIGATE',
                    transition: { type: 'INSTANT', duration: 0 },
                    overlayPosition: 'CENTER'
                  }
                ]
              }
            ]
          }
        ]
      }
    ]
  })
  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  const found = [...reopened.getAllNodes()].find((node) => node.name === 'Button')
  const [setMode, conditional] = found?.prototypeReactions[0]?.actions ?? []
  expect(setMode).toMatchObject({
    type: 'SET_VARIABLE_MODE',
    collectionId: collection.id,
    modeId: mode.modeId
  })
  expect(conditional).toMatchObject({ type: 'CONDITIONAL' })
  if (conditional?.type !== 'CONDITIONAL') throw new Error('no conditional')
  expect(conditional.blocks).toHaveLength(2)
  expect(conditional.blocks[0]?.condition?.kind).toBe('expression')
  expect(conditional.blocks[1]?.condition).toBeUndefined()
  expect(conditional.blocks[0]?.actions[0]).toMatchObject({ type: 'NODE', nodeId: targetA.id })
  expect(button.id).toBeTruthy()
})

interface RawVariableData {
  dataType?: string
  resolvedDataType?: string
  value: {
    floatValue?: number
    expressionValue: {
      expressionFunction?: string
      expressionArguments: RawVariableData[]
    }
  }
}

interface RawInteraction {
  actions: {
    targetVariableValue: RawVariableData['value']
    conditionalActions: {
      condition: RawVariableData
      actions: unknown[]
    }[]
  }[]
}

function rawInteractionsOf(node: SceneNode) {
  return (node.source.fig.rawNodeFields.prototypeInteractions ?? []) as RawInteraction[]
}

function expectConditionResolvedTypes(raw: RawInteraction[]) {
  const condition = raw[0].actions[1].conditionalActions[0].condition
  expect(condition.resolvedDataType).toBe('BOOLEAN')
  expect(
    condition.value.expressionValue.expressionArguments.map((arg) => arg.resolvedDataType)
  ).toEqual(['FLOAT', 'FLOAT'])
}

function redirectBranch(action: PrototypeAction, nodeId: string): PrototypeAction {
  if (action.type !== 'CONDITIONAL') throw new Error('expected conditional action')
  return {
    type: 'CONDITIONAL',
    blocks: action.blocks.map((block) => ({
      ...block,
      actions: block.actions.map((item) => (item.type === 'NODE' ? { ...item, nodeId } : item))
    }))
  }
}

test('condition expressions keep resolvedDataType across write, read, and rewrite', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const collection = graph.createCollection('State')
  const count = graph.createVariable('count', 'FLOAT', collection.id, 0)
  const targetA = graph.createNode('FRAME', pageId, { name: 'A' })
  const targetB = graph.createNode('FRAME', pageId, { name: 'B' })
  graph.createNode('FRAME', pageId, {
    name: 'Button',
    prototypeReactions: [
      {
        id: '2:30',
        trigger: { type: 'ON_CLICK', delay: 0 },
        actions: [
          {
            type: 'SET_VARIABLE',
            variableId: count.id,
            value: expression('ADDITION', { kind: 'alias', variableId: count.id }, number(2))
          },
          {
            type: 'CONDITIONAL',
            blocks: [
              {
                condition: expression('EQUALS', { kind: 'alias', variableId: count.id }, number(1)),
                actions: [
                  {
                    type: 'NODE',
                    nodeId: targetA.id,
                    navigation: 'NAVIGATE',
                    transition: { type: 'INSTANT', duration: 0 },
                    overlayPosition: 'CENTER'
                  }
                ]
              }
            ]
          }
        ]
      }
    ]
  })

  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  const found = [...reopened.getAllNodes()].find((node) => node.name === 'Button')
  if (!found) throw new Error('missing reopened button')
  const rawAfterWrite = rawInteractionsOf(found)
  const setArgs =
    rawAfterWrite[0].actions[0].targetVariableValue.expressionValue.expressionArguments
  expect(setArgs.map((arg) => arg.resolvedDataType)).toEqual(['FLOAT', 'FLOAT'])
  expectConditionResolvedTypes(rawAfterWrite)

  // Rewriting the block destination on the reaction must keep resolvedDataType intact.
  const reaction = found.prototypeReactions[0]
  if (!reaction) throw new Error('missing reopened reaction')
  reopened.updateNode(found.id, {
    prototypeReactions: [
      {
        ...reaction,
        actions: [reaction.actions[0], redirectBranch(reaction.actions[1], targetB.id)]
      }
    ]
  })
  const rewritten = await parseFigFile((await exportFigFile(reopened)).slice().buffer)
  const afterRewrite = [...rewritten.getAllNodes()].find((node) => node.name === 'Button')
  if (!afterRewrite) throw new Error('missing rewritten button')
  expectConditionResolvedTypes(rawInteractionsOf(afterRewrite))
  const updatedConditional = afterRewrite.prototypeReactions[0].actions[1]
  if (updatedConditional.type !== 'CONDITIONAL') throw new Error('expected conditional')
  expect(updatedConditional.blocks[0].actions[0]).toMatchObject({
    type: 'NODE',
    nodeId: targetB.id
  })
})
