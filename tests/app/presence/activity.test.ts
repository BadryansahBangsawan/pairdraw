import { describe, expect, test } from 'bun:test'

import { agentActivity, agentActivityLabel } from '@/app/presence/activity'

describe('what an agent is doing', () => {
  test('reads the running tool into a short activity', () => {
    expect(agentActivity(undefined)).toBe('thinking')
    expect(agentActivity('unknown_tool')).toBe('thinking')
    expect(agentActivity('get_node')).toBe('reading')
    expect(agentActivity('find_nodes')).toBe('reading')
    expect(agentActivity('create_shape')).toBe('writing')
    expect(agentActivity('node_move')).toBe('writing')
    expect(agentActivity('generate_image')).toBe('placingImage')
    expect(agentActivity('insert_icon')).toBe('placingImage')
  })

  test('names each activity in the reader’s language, thinking by default', () => {
    expect(agentActivityLabel('thinking')).toBe('Thinking')
    expect(agentActivityLabel('writing')).toBe('Writing')
    expect(agentActivityLabel('placingImage')).toBe('Placing image')
    expect(agentActivityLabel('reading')).toBe('Reading')
    expect(agentActivityLabel(undefined)).toBe('Thinking')
  })
})
