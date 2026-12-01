import { describe, expect, test } from 'bun:test'

import { framesOnPage, primaryAction } from '@pairdraw/core/prototype'
import { SceneGraph } from '@pairdraw/scene-graph'

import {
  DEFAULT_TIMEOUT_DELAY,
  DEFAULT_TRANSITION_DURATION,
  actionChoice,
  addConditionalBlock,
  createReaction,
  removeConditionalBlock,
  setActionChoice,
  setActionType,
  setConditionalCondition,
  setConditionalTarget,
  setDelay,
  setNavigation,
  setTarget,
  setVariableModeTarget,
  setVariableTarget,
  setVariableValue,
  setTransition,
  setTransitionDuration,
  setTransitionCurve,
  setTransitionEasing,
  setTransitionSpring,
  setTriggerType,
  withReaction,
  withReactionChange,
  withoutReaction
} from '@/app/editor/prototype/reactions'

function reaction() {
  return createReaction()
}

describe('a new interaction', () => {
  test('starts as a click that navigates to no frame yet', () => {
    const created = reaction()
    expect(created.trigger).toEqual({ type: 'ON_CLICK', delay: 0 })
    expect(primaryAction(created)).toEqual({
      type: 'NODE',
      nodeId: null,
      navigation: 'NAVIGATE',
      transition: { type: 'INSTANT', duration: DEFAULT_TRANSITION_DURATION },
      overlayPosition: 'CENTER'
    })
  })

  test('gets a fresh id every time', () => {
    expect(reaction().id).not.toBe(reaction().id)
  })
})

describe('the reaction list', () => {
  test('adds a reaction at the end', () => {
    const first = reaction()
    const second = reaction()
    expect(withReaction([first], second)).toEqual([first, second])
  })

  test('removes only the reaction asked for', () => {
    const first = reaction()
    const second = reaction()
    expect(withoutReaction([first, second], first.id)).toEqual([second])
  })

  test('changes one reaction and leaves the others as they were', () => {
    const first = reaction()
    const second = reaction()
    const next = withReactionChange([first, second], second.id, (current) => setDelay(current, 2))
    expect(next[0]).toBe(first)
    expect(next[1]?.trigger.delay).toBe(2)
  })
})

describe('the trigger', () => {
  test('gives a new delay Figma uses when it becomes a delay trigger', () => {
    const next = setTriggerType(reaction(), 'AFTER_TIMEOUT')
    expect(next.trigger).toEqual({ type: 'AFTER_TIMEOUT', delay: DEFAULT_TIMEOUT_DELAY })
  })

  test('keeps an edited delay when the trigger stays a delay', () => {
    const delayed = setDelay(setTriggerType(reaction(), 'AFTER_TIMEOUT'), 2.5)
    expect(setTriggerType(delayed, 'AFTER_TIMEOUT')).toBe(delayed)
  })

  test('clears the delay on a click trigger', () => {
    const delayed = setDelay(setTriggerType(reaction(), 'AFTER_TIMEOUT'), 2)
    expect(setTriggerType(delayed, 'ON_CLICK').trigger).toEqual({ type: 'ON_CLICK', delay: 0 })
  })
})

describe('the action', () => {
  test('keeps the frame, animation, and placement while it stays a navigation', () => {
    const target = setTarget(reaction(), '1:2')
    const overlay = setNavigation(target, 'OVERLAY')
    expect(primaryAction(overlay)).toMatchObject({ nodeId: '1:2', navigation: 'OVERLAY' })
  })

  test('drops the node fields when it becomes Back', () => {
    const next = setActionType(setTarget(reaction(), '1:2'), 'BACK')
    expect(primaryAction(next)).toEqual({ type: 'BACK' })
  })

  test('becomes a navigation again with a frame to pick', () => {
    const next = setActionType(setActionType(reaction(), 'CLOSE'), 'NODE')
    expect(primaryAction(next)).toMatchObject({
      type: 'NODE',
      nodeId: null,
      navigation: 'NAVIGATE'
    })
  })

  test('ignores node-only edits on a Back action', () => {
    const back = setActionType(reaction(), 'BACK')
    expect(setTarget(back, '1:2')).toBe(back)
    expect(setTransition(back, 'DISSOLVE')).toBe(back)
  })
})

describe('a variable action', () => {
  test('chooses Set variable with a value ready to edit', () => {
    const next = setActionChoice(reaction(), 'SET_VARIABLE')
    expect(primaryAction(next)).toEqual({
      type: 'SET_VARIABLE',
      variableId: null,
      value: { kind: 'number', value: 0 }
    })
    expect(actionChoice(next)).toBe('SET_VARIABLE')
  })

  test('sets the target variable and its value', () => {
    const set = setVariableTarget(setActionChoice(reaction(), 'SET_VARIABLE'), '1:2')
    expect(primaryAction(set)).toMatchObject({ variableId: '1:2' })
    const reference = setVariableValue(set, { kind: 'alias', variableId: '1:2' })
    expect(primaryAction(reference)).toMatchObject({
      value: { kind: 'alias', variableId: '1:2' }
    })
  })

  test('chooses Change mode and points at a collection and mode', () => {
    const change = setVariableModeTarget(
      setActionChoice(reaction(), 'SET_VARIABLE_MODE'),
      '3:4',
      '3:5'
    )
    expect(primaryAction(change)).toEqual({
      type: 'SET_VARIABLE_MODE',
      collectionId: '3:4',
      modeId: '3:5'
    })
    expect(actionChoice(change)).toBe('SET_VARIABLE_MODE')
  })

  test('edits the conditional branches and where each one goes', () => {
    const conditional = setActionChoice(reaction(), 'CONDITIONAL')
    const added = addConditionalBlock(conditional)
    const action = primaryAction(added)
    if (action?.type !== 'CONDITIONAL') throw new Error('not a conditional')
    expect(action.blocks).toHaveLength(3)

    const conditioned = setConditionalCondition(added, 0, { kind: 'boolean', value: true })
    const targeted = setConditionalTarget(conditioned, 1, '1:2')
    const targetedAction = primaryAction(targeted)
    if (targetedAction?.type !== 'CONDITIONAL') throw new Error('not a conditional')
    expect(targetedAction.blocks[0]?.condition).toEqual({ kind: 'boolean', value: true })
    expect(targetedAction.blocks[1]?.actions[0]).toMatchObject({
      type: 'NODE',
      nodeId: '1:2',
      navigation: 'NAVIGATE'
    })

    const removed = removeConditionalBlock(targeted, 1)
    const removedAction = primaryAction(removed)
    if (removedAction?.type !== 'CONDITIONAL') throw new Error('not a conditional')
    expect(removedAction.blocks).toHaveLength(2)
  })

  test('ignores variable edits on another kind of action', () => {
    const navigate = reaction()
    expect(setVariableTarget(navigate, '1:2')).toBe(navigate)
  })
})

describe('the animation', () => {
  test('changes the kind and keeps the duration', () => {
    const next = setTransition(reaction(), 'DISSOLVE')
    expect(primaryAction(next)).toMatchObject({
      transition: { type: 'DISSOLVE', duration: DEFAULT_TRANSITION_DURATION }
    })
  })

  test('becomes Smart animate and keeps an easing it has, or has none, which plays as ease out', () => {
    const smart = setTransition(reaction(), 'SMART_ANIMATE')
    expect(primaryAction(smart)).toMatchObject({
      transition: { type: 'SMART_ANIMATE', duration: DEFAULT_TRANSITION_DURATION }
    })
    // An easing the model does not read, such as a file's spring, stays in the file untouched.
    const action = primaryAction(smart)
    expect(action?.type === 'NODE' && 'easing' in action.transition).toBe(false)
    const eased = setTransition(setTransitionEasing(smart, 'LINEAR'), 'DISSOLVE')
    expect(primaryAction(eased)).toMatchObject({
      transition: { type: 'DISSOLVE', easing: 'LINEAR' }
    })
  })

  test('seeds a custom easing and edits its numbers', () => {
    const curve = setTransitionEasing(reaction(), 'CUSTOM_CUBIC_BEZIER')
    expect(primaryAction(curve)).toMatchObject({
      transition: { easingCurve: { x1: 0.42, y1: 0, x2: 0.58, y2: 1 } }
    })
    const edited = setTransitionCurve(curve, 'y2', 1.4)
    expect(primaryAction(edited)).toMatchObject({
      transition: { easingCurve: { x1: 0.42, y1: 0, x2: 0.58, y2: 1.4 } }
    })

    const spring = setTransitionEasing(reaction(), 'CUSTOM_SPRING')
    expect(primaryAction(spring)).toMatchObject({
      transition: { easingSpring: { mass: 1, stiffness: 100, damping: 15, initialVelocity: 0 } }
    })
    expect(primaryAction(setTransitionSpring(spring, 'stiffness', 140))).toMatchObject({
      transition: { easingSpring: { stiffness: 140 } }
    })
  })

  test('changes the easing and keeps the kind and duration', () => {
    const next = setTransitionEasing(setTransition(reaction(), 'DISSOLVE'), 'EASE_IN')
    expect(primaryAction(next)).toMatchObject({
      transition: { type: 'DISSOLVE', duration: DEFAULT_TRANSITION_DURATION, easing: 'EASE_IN' }
    })
  })

  test('changes the duration and keeps the kind', () => {
    const dissolve = setTransitionDuration(setTransition(reaction(), 'DISSOLVE'), 0.8)
    expect(primaryAction(dissolve)).toMatchObject({
      transition: { type: 'DISSOLVE', duration: 0.8 }
    })
  })
})

describe('frames a link can point at', () => {
  test('lists the page frames in page order and leaves other layers out', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0]?.id
    if (!pageId) throw new Error('no page')
    const second = graph.createNode('FRAME', pageId, { name: 'Second' })
    graph.createNode('RECTANGLE', pageId, { name: 'Card' })
    const first = graph.createNode('FRAME', pageId, { name: 'First' })
    graph.createNode('FRAME', second.id, { name: 'Nested' })
    expect(framesOnPage(graph, pageId).map((frame) => frame.name)).toEqual(['Second', 'First'])
    expect(framesOnPage(graph, pageId)[1]?.id).toBe(first.id)
  })
})
