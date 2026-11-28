import { describe, expect, test } from 'bun:test'

import { CanvasStartError } from '@pairdraw/vue/canvas'

import { classifyCanvasFailure, createCanvasFailureState } from '@/app/editor/canvas/failure'

describe('a canvas that cannot start', () => {
  test('keeps the reason until the canvas draws or the person tries again', () => {
    const state = createCanvasFailureState()
    expect(state.failure.value).toBeNull()

    state.fail('webgl')
    expect(state.failure.value).toBe('webgl')

    state.ready()
    expect(state.failure.value).toBeNull()

    state.fail('unknown')
    state.retry()
    expect(state.failure.value).toBeNull()
  })

  test('every retry starts the canvases again', () => {
    const state = createCanvasFailureState()
    expect(state.attempt.value).toBe(0)
    state.retry()
    state.retry()
    expect(state.attempt.value).toBe(2)
    state.fail('webgl')
    state.retry()
    expect(state.attempt.value).toBe(3)
  })
})

describe('the reason a canvas cannot start', () => {
  test('classifies the loader failures the banner localizes', () => {
    expect(
      classifyCanvasFailure(new Error('WebGL is unavailable, so the canvas cannot draw'))
    ).toBe('webgl')
    expect(classifyCanvasFailure(new Error('Failed to fetch'))).toBe('unknown')
    expect(classifyCanvasFailure('WebGL is unavailable')).toBe('webgl')
    expect(classifyCanvasFailure(new CanvasStartError('webgl'))).toBe('webgl')
    expect(classifyCanvasFailure(new CanvasStartError('unknown'))).toBe('unknown')
  })
})
