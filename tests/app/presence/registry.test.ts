import 'fake-indexeddb/auto'
import { afterEach, expect, spyOn, test } from 'bun:test'

import { createEditorStore } from '@/app/editor/session/create'
import {
  addAgent,
  AGENT_PRESENCE_COLOR,
  agentPlacement,
  follow,
  followedLabel,
  markPeerSheen,
  releaseFollow,
  presenceByPage,
  presenceOf,
  renameAgent,
  setPeers
} from '@/app/presence/registry'

const stores: ReturnType<typeof createEditorStore>[] = []
afterEach(() => {
  for (const store of stores.splice(0)) store.dispose()
})

function setup() {
  const store = createEditorStore()
  stores.push(store)
  return { store, pageId: store.state.currentPageId, other: store.graph.addPage('Other').id }
}

const red = { r: 1, g: 0, b: 0, a: 1 }

test('draws active agents on their page in the agent violet', () => {
  const { store, pageId, other } = setup()
  const here = addAgent(store, 'chat')
  const there = addAgent(store, 'chat')
  here.update({ status: 'editing', cursor: { x: 5, y: 6, pageId } })
  there.update({ status: 'editing', cursor: { x: 1, y: 1, pageId: other } })
  expect(store.state.presenceCursors).toEqual([
    {
      id: `agent:${here.id}`,
      kind: 'agent',
      name: here.name,
      color: AGENT_PRESENCE_COLOR,
      x: 5,
      y: 6,
      selection: undefined,
      outline: undefined,
      pulse: true
    }
  ])
})

test('hides idle agents and gives each a different callsign', () => {
  const { store, pageId } = setup()
  const agents = Array.from({ length: 5 }, () => addAgent(store, 'chat'))
  expect(new Set(agents.map((agent) => agent.name)).size).toBe(5)
  agents[0]?.update({ status: 'idle', cursor: { x: 0, y: 0, pageId } })
  expect(store.state.presenceCursors).toEqual([])
})

test('a page shows the provider mark of our working agents and other people’s', () => {
  const { store, pageId } = setup()
  const own = addAgent(store, 'acp', 'claude-code', 'acp:claude-code')
  own.update({ status: 'editing', pageId })
  setPeers(store, [
    {
      clientId: 5,
      name: 'Ana',
      color: red,
      agents: [
        {
          id: 'peer-agent',
          name: 'Orbit',
          kind: 'acp',
          provider: 'acp:codex',
          status: 'editing',
          pageId
        }
      ]
    }
  ])

  const entries = presenceByPage(store).get(pageId) ?? []
  expect(entries.find((entry) => entry.id === 'agent:peer-agent')).toEqual({
    id: 'agent:peer-agent',
    kind: 'agent',
    name: 'Orbit',
    color: AGENT_PRESENCE_COLOR,
    logo: 'codex'
  })
  expect(entries.find((entry) => entry.id === `agent:${own.id}`)).toEqual({
    id: `agent:${own.id}`,
    kind: 'agent',
    name: own.name,
    color: AGENT_PRESENCE_COLOR,
    logo: 'claude-code'
  })
})

test('draws people in their color and their agents in the agent violet', () => {
  const { store, pageId } = setup()
  setPeers(store, [
    {
      clientId: 3,
      name: 'Ana',
      color: red,
      cursor: { x: 1, y: 2, pageId },
      agents: [
        { id: 'a', name: 'Orbit', kind: 'mcp', status: 'thinking', cursor: { x: 3, y: 4, pageId } }
      ]
    }
  ])
  expect(
    store.state.presenceCursors.map(({ kind, name, color }) => ({ kind, name, color }))
  ).toEqual([
    { kind: 'person', name: 'Ana', color: red },
    { kind: 'agent', name: 'Orbit', color: AGENT_PRESENCE_COLOR }
  ])
})

test('follows the page on screen', async () => {
  const { store, other } = setup()
  addAgent(store, 'chat').update({ status: 'editing', cursor: { x: 1, y: 1, pageId: other } })
  expect(store.state.presenceCursors).toHaveLength(0)
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  await store.switchPage(other)
  expect(store.state.presenceCursors).toHaveLength(1)
})

/** In app tests the viewport falls back to 1920 × 1080. */
function centered(store: ReturnType<typeof createEditorStore>) {
  const { panX, panY, zoom } = store.state
  return { x: (960 - panX) / zoom, y: (540 - panY) / zoom }
}

test('following an agent takes the view to its page and keeps its cursor centered', async () => {
  const { store, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 300, y: 200, pageId: other } })
  const switched = new Promise<string>((resolve) => {
    store.onEditorEvent('page:changed', resolve)
  })
  follow(store, { kind: 'agent', agentId: agent.id })
  expect(await switched).toBe(other)
  expect(centered(store)).toEqual({ x: 300, y: 200 })

  agent.update({ cursor: { x: 500, y: 100, pageId: other } })
  expect(centered(store)).toEqual({ x: 500, y: 100 })
})

test('an idle agent keeps its followers; a departed one releases them', () => {
  const { store, pageId } = setup()
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 10, y: 10, pageId } })
  follow(store, { kind: 'agent', agentId: agent.id })
  agent.update({ status: 'idle', cursor: undefined })
  expect(presenceOf(store).following.value).toEqual({ kind: 'agent', agentId: agent.id })
  agent.remove()
  expect(presenceOf(store).following.value).toBeNull()
})

test('following a person matches their zoom, and stops when they leave', () => {
  const { store, pageId } = setup()
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 40, y: 50, pageId, zoom: 2 } }])
  follow(store, { kind: 'person', clientId: 4 })
  expect(store.state.zoom).toBe(2)
  expect(centered(store)).toEqual({ x: 40, y: 50 })
  setPeers(store, [])
  expect(presenceOf(store).following.value).toBeNull()
})

test('switching to another page yourself stops following', async () => {
  const { store, pageId, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 40, y: 50, pageId, zoom: 1 } }])
  follow(store, { kind: 'person', clientId: 4 })
  expect(followedLabel(store)).toEqual({ kind: 'person', name: 'Ana', color: red })
  await store.switchPage(other)
  expect(presenceOf(store).following.value).toBeNull()
})

test('following survives the target moving on while its page switch is in flight', async () => {
  const { store, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const third = store.graph.addPage('Third').id
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 10, y: 10, pageId: other } })
  const reachedThird = new Promise<void>((resolve) => {
    store.onEditorEvent('page:changed', (id) => {
      if (id === third) resolve()
    })
  })
  follow(store, { kind: 'agent', agentId: agent.id })
  // Before the switch to `other` lands, the agent moves to a third page.
  agent.update({ cursor: { x: 20, y: 20, pageId: third } })
  await reachedThird
  expect(presenceOf(store).following.value).toEqual({ kind: 'agent', agentId: agent.id })
  expect(store.state.currentPageId).toBe(third)
})

test('switching pages yourself stops following a resting agent too', async () => {
  const { store, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const agent = addAgent(store, 'chat')
  follow(store, { kind: 'agent', agentId: agent.id })
  await store.switchPage(other)
  expect(presenceOf(store).following.value).toBeNull()
})

test('waits for a person who has not pointed anywhere yet', () => {
  const { store, pageId } = setup()
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [ana])
  follow(store, { kind: 'person', clientId: 4 })
  expect(presenceOf(store).following.value).toEqual({ kind: 'person', clientId: 4 })
  setPeers(store, [{ ...ana, cursor: { x: 40, y: 50, pageId, zoom: 1 } }])
  expect(centered(store)).toEqual({ x: 40, y: 50 })
})

test('zooming yourself stops following', () => {
  const { store, pageId } = setup()
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 40, y: 50, pageId, zoom: 1 } }])
  follow(store, { kind: 'person', clientId: 4 })
  setPeers(store, [{ ...ana, cursor: { x: 60, y: 70, pageId, zoom: 1 } }])
  expect(presenceOf(store).following.value).toEqual({ kind: 'person', clientId: 4 })
  store.applyZoom(-100, 960, 540)
  expect(presenceOf(store).following.value).toBeNull()
})

/** Pan and zoom as one value, to compare a viewport before and after. */
function viewport(store: ReturnType<typeof createEditorStore>) {
  return { panX: store.state.panX, panY: store.state.panY, zoom: store.state.zoom }
}

test('stopping following returns the view to where you were', () => {
  const { store, pageId } = setup()
  store.centerOn(120, 80, 0.75)
  const before = viewport(store)
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 900, y: 700, pageId, zoom: 3.78 } }])
  follow(store, { kind: 'person', clientId: 4 })
  expect(viewport(store).zoom).toBe(3.78)
  follow(store, null)
  expect(viewport(store)).toEqual(before)
})

test('following ends where you were when the person leaves', () => {
  const { store, pageId } = setup()
  store.centerOn(120, 80, 0.75)
  const before = viewport(store)
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 900, y: 700, pageId, zoom: 3.78 } }])
  follow(store, { kind: 'person', clientId: 4 })
  expect(viewport(store).zoom).toBe(3.78)
  setPeers(store, [])
  expect(presenceOf(store).following.value).toBeNull()
  expect(viewport(store)).toEqual(before)
})

test('a click on the canvas takes it back without moving the view', () => {
  const { store, pageId } = setup()
  store.centerOn(120, 80, 0.75)
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 900, y: 700, pageId, zoom: 3.78 } }])
  follow(store, { kind: 'person', clientId: 4 })
  releaseFollow(store)
  expect(presenceOf(store).following.value).toBeNull()
  expect(viewport(store).zoom).toBe(3.78)
  expect(centered(store)).toEqual({ x: 900, y: 700 })
})

test('a view you moved yourself while following is not snapped back', () => {
  const { store, pageId } = setup()
  store.centerOn(120, 80, 0.75)
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 900, y: 700, pageId, zoom: 3.78 } }])
  follow(store, { kind: 'person', clientId: 4 })
  store.applyZoom(-100, 960, 540)
  expect(presenceOf(store).following.value).toBeNull()
  expect(viewport(store).zoom).not.toBe(0.75)
  expect(centered(store).x).toBeCloseTo(900)
})

test('cursor updates while heading to a page do not restart the switch', async () => {
  const { store, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const switchPage = spyOn(store, 'switchPage')
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 10, y: 10, pageId: other } })
  const arrived = new Promise<void>((resolve) => {
    store.onEditorEvent('page:changed', () => resolve())
  })
  follow(store, { kind: 'agent', agentId: agent.id })
  for (const x of [20, 30, 40]) agent.update({ cursor: { x, y: 10, pageId: other } })
  await arrived
  expect(switchPage).toHaveBeenCalledTimes(1)
  expect(store.state.currentPageId).toBe(other)
})

test('zooming while following heads to another page stops following', () => {
  const { store, other } = setup()
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 10, y: 10, pageId: other } })
  follow(store, { kind: 'agent', agentId: agent.id })
  store.applyZoom(-100, 960, 540)
  expect(presenceOf(store).following.value).toBeNull()
})

test('a cursor on a page this document lacks is waited out, not switched to', () => {
  const { store } = setup()
  const switchPage = spyOn(store, 'switchPage')
  const ana = { clientId: 4, name: 'Ana', color: red, agents: [] }
  setPeers(store, [{ ...ana, cursor: { x: 1, y: 1, pageId: 'missing', zoom: 1 } }])
  follow(store, { kind: 'person', clientId: 4 })
  expect(switchPage).not.toHaveBeenCalled()
  expect(presenceOf(store).following.value).toEqual({ kind: 'person', clientId: 4 })
})

test('stopping while following heads to another page stays where you are', async () => {
  const { store, pageId, other } = setup()
  store.preparationController.acknowledgePresentation(Number.MAX_SAFE_INTEGER)
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 10, y: 10, pageId: other } })
  follow(store, { kind: 'agent', agentId: agent.id })
  follow(store, null)
  await new Promise((resolve) => {
    setTimeout(resolve, 20)
  })
  expect(store.state.currentPageId).toBe(pageId)
})

test('labels a followed agent with the person who runs it, and the logo of what it runs on', () => {
  const { store, pageId } = setup()
  const fern = {
    id: 'fern',
    name: 'Fern',
    kind: 'acp' as const,
    provider: 'acp:claude-code',
    status: 'editing' as const
  }
  setPeers(store, [
    { clientId: 4, name: 'Ana', color: red, agents: [{ ...fern, cursor: { x: 1, y: 1, pageId } }] }
  ])
  follow(store, { kind: 'agent', agentId: 'fern' })
  expect(followedLabel(store)).toEqual({
    kind: 'agent',
    name: 'Fern',
    owner: 'Ana',
    color: AGENT_PRESENCE_COLOR,
    logo: 'claude-code'
  })
})

test('renames our agents, and their handles report the new name', () => {
  const { store } = setup()
  const agent = addAgent(store, 'chat')
  renameAgent(store, agent.id, '  Juniper  ')
  expect(agent.name).toBe('Juniper')
  renameAgent(store, agent.id, '   ')
  expect(agent.name).toBe('Juniper')
})

test("lists people and working agents by page, knowing an agent's page before its first edit", () => {
  const { store, pageId, other } = setup()
  setPeers(store, [
    {
      clientId: 5,
      name: 'Ana',
      color: red,
      cursor: { x: 0, y: 0, pageId },
      agents: [{ id: 'o', name: 'Orbit', kind: 'mcp', status: 'idle', pageId: other }]
    }
  ])
  const thinking = addAgent(store, 'chat')
  thinking.update({ status: 'thinking', pageId: other })
  expect(
    presenceByPage(store)
      .get(pageId)
      ?.map((entry) => entry.name)
  ).toEqual(['Ana'])
  expect(presenceByPage(store).get(other)).toEqual([
    {
      id: `agent:${thinking.id}`,
      kind: 'agent',
      name: thinking.name,
      color: AGENT_PRESENCE_COLOR,
      logo: null
    }
  ])
})

test('keeps people with the same name apart on a page', () => {
  const { store, pageId } = setup()
  const anonymous = { name: 'Anonymous', color: red, agents: [], cursor: { x: 0, y: 0, pageId } }
  setPeers(store, [
    { ...anonymous, clientId: 4 },
    { ...anonymous, clientId: 5 }
  ])
  expect(
    presenceByPage(store)
      .get(pageId)
      ?.map((entry) => entry.id)
  ).toEqual(['person:4', 'person:5'])
})

test('without animation frames, cursors and following move at once', () => {
  const { store, pageId } = setup()
  const agent = addAgent(store, 'chat')
  agent.update({ status: 'editing', cursor: { x: 5, y: 6, pageId } })
  agent.update({ status: 'editing', cursor: { x: 50, y: 60, pageId } })
  expect(store.state.presenceCursors.map(({ x, y }) => ({ x, y }))).toEqual([{ x: 50, y: 60 }])

  follow(store, { kind: 'agent', agentId: agent.id })
  expect(centered(store)).toEqual({ x: 50, y: 60 })
})

test("a peer agent's finished build sheens through this client's own frames", () => {
  const { store, pageId } = setup()
  setPeers(store, [
    {
      clientId: 4,
      name: 'Ana',
      color: red,
      agents: [
        { id: 'a', name: 'Orbit', kind: 'mcp', status: 'editing', cursor: { x: 3, y: 4, pageId } }
      ]
    }
  ])
  const rect = { x: 20, y: 30, width: 120, height: 80 }
  markPeerSheen(store, '4', 'a', rect)
  expect(
    store.state.presenceCursors.find((cursor) => cursor.id === 'agent:a')?.sheen
  ).toMatchObject({ rect })

  // A peer that leaves takes its local sheen with it.
  setPeers(store, [])
  expect(store.state.presenceCursors).toEqual([])
})

test('agentPlacement places the cursor at the rotated world top-left for a node inside a 90° rotated frame', () => {
  const { store, pageId } = setup()
  const frame = store.graph.createNode('FRAME', pageId, {
    x: 100,
    y: 100,
    width: 200,
    height: 100,
    rotation: 90
  })
  const child = store.graph.createNode('RECTANGLE', frame.id, {
    x: 10,
    y: 20,
    width: 60,
    height: 30
  })

  const placement = agentPlacement(store, [child.id], pageId)
  expect(placement?.pageId).toBe(pageId)
  expect(placement?.selection).toEqual([child.id])
  expect(placement?.cursor?.x).toBeCloseTo(200, 6)
  expect(placement?.cursor?.y).toBeCloseTo(60, 6)
})
