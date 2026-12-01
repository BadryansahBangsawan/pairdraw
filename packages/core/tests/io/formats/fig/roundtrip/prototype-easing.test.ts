import { describe, expect, setDefaultTimeout, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph, type PrototypeEasingType } from '@pairdraw/scene-graph'

setDefaultTimeout(60_000)

const EASINGS: PrototypeEasingType[] = [
  'LINEAR',
  'EASE_IN',
  'EASE_OUT',
  'EASE_IN_AND_OUT',
  'EASE_IN_BACK',
  'EASE_OUT_BACK',
  'EASE_IN_AND_OUT_BACK',
  'GENTLE',
  'QUICK',
  'BOUNCY',
  'SLOW'
]

async function roundTrip(easing: PrototypeEasingType, custom?: object) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const target = graph.createNode('FRAME', pageId, { name: 'Target', x: 500 })
  const button = graph.createNode('FRAME', pageId, {
    name: 'Button',
    prototypeReactions: [
      {
        id: '2:30',
        trigger: { type: 'ON_CLICK', delay: 0.2 },
        actions: [
          {
            type: 'NODE',
            nodeId: target.id,
            navigation: 'NAVIGATE',
            transition: { type: 'SMART_ANIMATE', duration: 0.4, easing, ...custom },
            overlayPosition: 'CENTER'
          }
        ]
      }
    ]
  })
  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  const node = [...reopened.getAllNodes()].find((candidate) => candidate.name === button.name)
  const reaction = node?.prototypeReactions[0]
  const action = reaction?.actions[0]
  return action?.type === 'NODE' ? action.transition : null
}

describe('prototype easing round trips through a fresh reader', () => {
  test('keeps every preset type', async () => {
    for (const easing of EASINGS) {
      expect({ easing, transition: await roundTrip(easing) }).toEqual({
        easing,
        transition: expect.objectContaining({ easing })
      })
    }
  })

  test('keeps custom handles and spring parameters', async () => {
    const curve = await roundTrip('CUSTOM_CUBIC_BEZIER', {
      easingCurve: { x1: 0.1, y1: -0.2, x2: 0.7, y2: 1.3 }
    })
    expect(curve?.easing).toBe('CUSTOM_CUBIC_BEZIER')
    expect(curve?.easingCurve?.x1).toBeCloseTo(0.1, 6)
    expect(curve?.easingCurve?.y1).toBeCloseTo(-0.2, 6)
    expect(curve?.easingCurve?.x2).toBeCloseTo(0.7, 6)
    expect(curve?.easingCurve?.y2).toBeCloseTo(1.3, 6)

    const spring = await roundTrip('CUSTOM_SPRING', {
      easingSpring: { mass: 2, stiffness: 120, damping: 18, initialVelocity: 0 }
    })
    expect(spring?.easing).toBe('CUSTOM_SPRING')
    expect(spring?.easingSpring).toEqual({
      mass: 2,
      stiffness: 120,
      damping: 18,
      initialVelocity: 0
    })
  })
})
