import { shallowRef, type ShallowRef } from 'vue'

import { computeContentBounds } from '@pairdraw/core/io/formats/raster'
import { parseColor } from '@pairdraw/scene-graph/color'
import type { Color, Rect } from '@pairdraw/scene-graph/primitives'
import { randomHex } from '@pairdraw/scene-graph/random'

import type { ProviderLogoID } from '@/app/ai/models/provider-logo'
import { BUILD_SHEEN_MS } from '@/app/ai/preview/focus'
import type { RemotePeer } from '@/app/collab/types'
import type { EditorStore } from '@/app/editor/active-store'
import { appPreferences } from '@/app/settings/preferences/store'
import { animationsEnabled } from '@/app/shell/motion'

import { pickCallsign } from './callsigns'
import {
  animateFrames,
  glideViewTo,
  showCursors,
  stopViewGlide,
  type TrackedCursor
} from './cursor-motion'
import { agentLogo, agentLogoBytes, loadAgentLogoBytes } from './logo'
import { MAX_NAME_LENGTH } from './schema'
import type { AgentKind, AgentPresence, FollowTarget, PersonPoint } from './types'

/**
 * Every agent's color, ours and other people's: the `--color-agent` violet of
 * `src/theme/tokens.css`, which the canvas cannot read from the stylesheet. One color for all of
 * them tells agents from people at a glance; whose agent it is shows in the room's people list.
 */
export const AGENT_PRESENCE_COLOR: Color = parseColor('#7c5cff')

interface Presence {
  /** Agents running in this app for the document. */
  agents: ShallowRef<readonly AgentPresence[]>
  /** People in the room, with their agents. */
  peers: ShallowRef<readonly RemotePeer[]>
  /** Who the viewport follows, if anyone. */
  following: ShallowRef<FollowTarget | null>
  /** The page following put the view on; landing anywhere else means you left. */
  followPage: string | null
  /** The page a follow switch is on its way to, so cursor updates do not restart it. */
  switching: string | null
  /** True while following centers the view; any other viewport change is yours. */
  moving: boolean
  /** Our agents the person stopped following mid-work; following them again waits until they rest. */
  declined: Set<string>
  /** The agent Follow agents started following, which ends when it rests; null for one picked. */
  autoFollowed: string | null
  /** One sheen per own agent, kept local so awareness never carries it. */
  sheens: Map<string, { rect: Rect; at: number }>
  /** One sheen per peer agent, drawn locally after that agent's preview hands off. */
  peerSheens: Map<string, { rect: Rect; at: number }>
  /** Where the view was when a person picked someone to follow, for stopping to return to it. */
  returnTo: { pageId: string; panX: number; panY: number; zoom: number } | null
}

const presences = new WeakMap<EditorStore, Presence>()

export function presenceOf(store: EditorStore): Presence {
  const existing = presences.get(store)
  if (existing) return existing
  const presence: Presence = {
    agents: shallowRef([]),
    peers: shallowRef([]),
    following: shallowRef(null),
    followPage: null,
    switching: null,
    moving: false,
    declined: new Set(),
    autoFollowed: null,
    sheens: new Map(),
    peerSheens: new Map(),
    returnTo: null
  }
  presences.set(store, presence)
  store.onEditorEvent('page:changed', () => {
    stopIfLeftFollowedPage(store)
    refreshCursors(store)
  })
  // Zooming or fitting the view yourself, by any shortcut or menu, ends following. A page
  // switch restores that page's viewport without this event, so only centering is ours.
  store.onEditorEvent('viewport:changed', () => {
    if (presence.following.value && !presence.moving) stopFollowing(store, true, false)
  })
  return presence
}

/** Someone working on a page, as page lists show them. */
export interface PagePresenceEntry {
  /** Stable per person or agent; names can repeat, such as two people named Anonymous. */
  id: string
  kind: 'person' | 'agent'
  name: string
  color: Color
  /** The mark of what an agent runs on; null for a person or an agent nothing identifies. */
  logo?: ProviderLogoID | null
}

/** The page an agent is working on, or undefined while it is idle. */
export function agentPage(agent: AgentPresence): string | undefined {
  return agent.status === 'idle' ? undefined : (agent.pageId ?? agent.cursor?.pageId)
}

/**
 * People and working agents by page. Reads reactive state, so computed values that call it
 * update as people move and agents start and stop.
 */
export function presenceByPage(store: EditorStore): Map<string, PagePresenceEntry[]> {
  const { agents, peers } = presenceOf(store)
  const byPage = new Map<string, PagePresenceEntry[]>()
  const add = (pageId: string | undefined, entry: PagePresenceEntry) => {
    if (pageId) byPage.set(pageId, [...(byPage.get(pageId) ?? []), entry])
  }
  for (const peer of peers.value) {
    add(peer.cursor?.pageId, {
      id: `person:${peer.clientId}`,
      kind: 'person',
      name: peer.name,
      color: peer.color
    })
    for (const agent of peer.agents)
      add(agentPage(agent), {
        id: `agent:${agent.id}`,
        kind: 'agent',
        name: agent.name,
        color: AGENT_PRESENCE_COLOR,
        logo: agentLogo(agent)
      })
  }
  for (const agent of agents.value) {
    add(agentPage(agent), {
      id: `agent:${agent.id}`,
      kind: 'agent',
      name: agent.name,
      color: AGENT_PRESENCE_COLOR,
      logo: agentLogo(agent)
    })
  }
  return byPage
}

function agentCursor(
  store: EditorStore,
  agent: AgentPresence,
  pageId: string,
  sheen?: { rect: Rect; at: number }
): TrackedCursor[] {
  if (agent.status === 'idle' || agent.cursor?.pageId !== pageId) return []
  const logo = agentLogo(agent)
  const logoBytes = logo ? agentLogoBytes(logo) : undefined
  if (logo && !logoBytes)
    void loadAgentLogoBytes(logo).then((bytes) => {
      if (bytes) refreshCursors(store)
      return bytes
    })
  const { x, y } = agent.cursor
  return [
    {
      id: `agent:${agent.id}`,
      kind: 'agent',
      name: agent.name,
      color: AGENT_PRESENCE_COLOR,
      activity: agent.activity,
      x,
      y,
      selection: agent.selection,
      outline: agent.outline,
      focus: agent.focus,
      pulse: animationsEnabled.value,
      sheen,
      logo: logoBytes
    }
  ]
}

/** Draw everyone working on the page on screen: people, their agents, and ours. */
function refreshCursors(store: EditorStore): void {
  const presence = presenceOf(store)
  const { agents, peers } = presence
  const pageId = store.state.currentPageId
  const ownIds = new Set(agents.value.map((agent) => agent.id))
  for (const id of presence.sheens.keys()) if (!ownIds.has(id)) presence.sheens.delete(id)
  showCursors(store, [
    ...peers.value.flatMap((peer): TrackedCursor[] => [
      ...(peer.cursor?.pageId === pageId
        ? [
            {
              id: `person:${peer.clientId}`,
              kind: 'person' as const,
              name: peer.name,
              color: peer.color,
              ...peer.cursor,
              selection: peer.selection
            }
          ]
        : []),
      ...peer.agents.flatMap((agent) =>
        agentCursor(
          store,
          agent,
          pageId,
          presence.peerSheens.get(peerSheenKey(String(peer.clientId), agent.id))
        )
      )
    ]),
    ...agents.value.flatMap((agent) =>
      agentCursor(store, agent, pageId, presence.sheens.get(agent.id))
    )
  ])
  autoFollow(store)
  keepFollowing(store)
}

/** An agent in a run: following it starts here and waits for its first cursor. */
function isWorking(agent: AgentPresence): boolean {
  return agent.status !== 'idle'
}

/**
 * With Follow agents on, the view follows our agents while they work: whichever starts first
 * when nobody is followed, and the next one at work once the followed agent rests. Following
 * starts with the run, so leaving the page or moving the view while the agent thinks counts as
 * stopping, and an agent the person stopped following is left alone until it rests. When the
 * last one rests, as its reply finishes, stops, or fails, following ends; an agent the person
 * picked to follow keeps its followers while it rests.
 */
function autoFollow(store: EditorStore): void {
  const presence = presenceOf(store)
  const working = presence.agents.value.filter(isWorking)
  for (const id of presence.declined) {
    if (!working.some((agent) => agent.id === id)) presence.declined.delete(id)
  }
  const target = presence.following.value
  if (target?.kind !== 'agent' || target.agentId !== presence.autoFollowed) {
    presence.autoFollowed = null
  }
  if (!appPreferences.value.chat.followAgents) return
  if (target?.kind === 'person') return
  if (target && working.some((agent) => agent.id === target.agentId)) return
  // A followed agent of someone else's is theirs to stop; only a resting one of ours hands over.
  if (target && !presence.agents.value.some((agent) => agent.id === target.agentId)) return
  const next = working.find((agent) => !presence.declined.has(agent.id))
  if (next) {
    presence.following.value = { kind: 'agent', agentId: next.id }
    presence.autoFollowed = next.id
    presence.followPage = store.state.currentPageId
  } else if (presence.autoFollowed !== null && target?.agentId === presence.autoFollowed) {
    presence.autoFollowed = null
    stopFollowing(store, false, false)
  }
}

/** Starts following our agents at work right away, for when Follow agents is turned on. */
export function followWorkingAgents(store: EditorStore): void {
  autoFollow(store)
  keepFollowing(store)
}

/**
 * Where the followed person or agent is: null when they left, idle while an agent rests or a
 * person has not pointed anywhere yet.
 */
function followedPoint(store: EditorStore, target: FollowTarget): PersonPoint | 'idle' | null {
  const { agents, peers } = presenceOf(store)
  if (target.kind === 'person') {
    const peer = peers.value.find((entry) => entry.clientId === target.clientId)
    return peer ? (peer.cursor ?? 'idle') : null
  }
  const agent = [...agents.value, ...peers.value.flatMap((peer) => peer.agents)].find(
    (entry) => entry.id === target.agentId
  )
  if (!agent) return null
  return agent.status === 'idle' ? 'idle' : (agent.cursor ?? 'idle')
}

/** Move the view to the followed person or agent; give the view back when they are gone. */
function keepFollowing(store: EditorStore): void {
  const presence = presenceOf(store)
  const target = presence.following.value
  if (!target) return
  const point = followedPoint(store, target)
  if (point === 'idle') return
  if (!point) {
    // Leaving ends follow like its Stop following button does, not like taking the canvas back.
    stopFollowing(store, false, true)
    return
  }
  // A peer's cursor can name a page this document does not have; wait as for a resting agent.
  if (store.graph.getNode(point.pageId)?.type !== 'CANVAS') return
  presence.followPage = point.pageId
  if (point.pageId !== store.state.currentPageId) {
    // Each switch cancels the one before it, so frequent cursor updates must not restart one
    // already heading to this page; when it lands, follow wherever they went meanwhile.
    if (presence.switching === point.pageId) return
    const pageId = point.pageId
    presence.switching = pageId
    void store.switchPage(pageId).finally(() => {
      if (presence.switching === pageId) presence.switching = null
      if (store.state.currentPageId === pageId) keepFollowing(store)
    })
    return
  }
  glideViewTo(store, point, point.zoom ?? store.state.zoom, (x, y, zoom) => {
    // Following ended while the view was on its way: leave it where the person left it.
    if (!presence.following.value) return
    presence.moving = true
    try {
      store.centerOn(x, y, zoom)
    } finally {
      presence.moving = false
    }
  })
}

/** A page change following did not make is yours, so it ends following, even of a resting agent. */
function stopIfLeftFollowedPage(store: EditorStore): void {
  const presence = presenceOf(store)
  if (presence.following.value && store.state.currentPageId !== presence.followPage) {
    declineFollowed(presence)
    presence.following.value = null
    presence.returnTo = null
  }
}

/** The person stopped following an agent of ours at work: auto-follow leaves it until it rests. */
function declineFollowed(presence: Presence): void {
  const target = presence.following.value
  if (target?.kind !== 'agent') return
  const agent = presence.agents.value.find((entry) => entry.id === target.agentId)
  if (agent && isWorking(agent)) presence.declined.add(agent.id)
}

/** Who the view follows, for showing it: their name, an agent's owner, and their color. */
export interface FollowedLabel {
  kind: FollowTarget['kind']
  name: string
  /** For an agent, the person who runs it; undefined for our own agents. */
  owner?: string
  color: Color
  /** For an agent, the logo of what it runs on; null when nothing identifies it. */
  logo?: ProviderLogoID | null
}

export function followedLabel(store: EditorStore): FollowedLabel | null {
  const { agents, peers, following } = presenceOf(store)
  const target = following.value
  if (!target) return null
  if (target.kind === 'person') {
    const peer = peers.value.find((entry) => entry.clientId === target.clientId)
    return peer ? { kind: 'person', name: peer.name, color: peer.color } : null
  }
  const own = agents.value.find((agent) => agent.id === target.agentId)
  if (own)
    return { kind: 'agent', name: own.name, color: AGENT_PRESENCE_COLOR, logo: agentLogo(own) }
  for (const peer of peers.value) {
    const agent = peer.agents.find((entry) => entry.id === target.agentId)
    if (agent)
      return {
        kind: 'agent',
        name: agent.name,
        owner: peer.name,
        color: AGENT_PRESENCE_COLOR,
        logo: agentLogo(agent)
      }
  }
  return null
}

/**
 * Puts the view back where the person left it: the page following started on, at its pan and
 * zoom. Following that carried the view to another page leaves that page's view alone, since the
 * saved pan and zoom belong to the page the person was on.
 */
function returnToStart(store: EditorStore, presence: Presence): void {
  const returnTo = presence.returnTo
  presence.returnTo = null
  if (!returnTo || returnTo.pageId !== store.state.currentPageId) return
  const { panX, panY, zoom } = returnTo
  presence.moving = true
  try {
    store.zoomToLevel(zoom)
    store.pan(panX - store.state.panX, panY - store.state.panY)
  } finally {
    presence.moving = false
  }
}

/** Stop following; a follow switch still loading is overtaken, so it does not land later. */
function stopFollowing(store: EditorStore, byPerson: boolean, restoreView: boolean): void {
  const presence = presenceOf(store)
  if (byPerson) declineFollowed(presence)
  presence.following.value = null
  stopViewGlide(store)
  if (presence.switching) {
    // The switch still loading brings its own page's viewport, which a restore would undo.
    presence.switching = null
    presence.returnTo = null
    void store.switchPage(store.state.currentPageId)
  } else if (restoreView) {
    // A view you moved yourself is the one you asked for; only stopping on purpose returns.
    returnToStart(store, presence)
  } else {
    presence.returnTo = null
  }
}

/**
 * The person took the canvas back — a click or a scroll — so following ends where the view is;
 * a view they moved or asked for is the one they keep.
 */
export function releaseFollow(store: EditorStore): void {
  stopFollowing(store, true, false)
}

/** Follow a person or an agent, or stop following with null, which gives the view back. */
export function follow(store: EditorStore, target: FollowTarget | null): void {
  if (!target) {
    stopFollowing(store, true, true)
    return
  }
  const presence = presenceOf(store)
  if (!presence.following.value) {
    // Where the person was, so stopping gives the canvas back as they left it.
    const { panX, panY, zoom } = store.state
    presence.returnTo = { pageId: store.state.currentPageId, panX, panY, zoom }
  }
  presence.following.value = target
  // Picked by the person, so it keeps following an agent that rests.
  presence.autoFollowed = null
  presence.followPage = store.state.currentPageId
  keepFollowing(store)
}

/** Rename one of our agents; the new name reaches the room with our next awareness update. */
export function renameAgent(store: EditorStore, agentId: string, name: string): void {
  const trimmed = name.trim().slice(0, MAX_NAME_LENGTH)
  const presence = presenceOf(store)
  if (!trimmed) return
  presence.agents.value = presence.agents.value.map((agent) =>
    agent.id === agentId ? { ...agent, name: trimmed } : agent
  )
  refreshCursors(store)
}

export function setPeers(store: EditorStore, peers: readonly RemotePeer[]): void {
  const presence = presenceOf(store)
  presence.peers.value = peers
  const alive = new Set(
    peers.flatMap((peer) =>
      peer.agents.map((agent) => peerSheenKey(String(peer.clientId), agent.id))
    )
  )
  for (const key of presence.peerSheens.keys()) if (!alive.has(key)) presence.peerSheens.delete(key)
  refreshCursors(store)
}

function peerSheenKey(peerId: string, agentId: string): string {
  return `${peerId}\u0000${agentId}`
}

/** Our agent finished building: draw its sheen through this client's own frame loop. */
export function markAgentSheen(store: EditorStore, agentId: string, rect: Rect): void {
  const presence = presenceOf(store)
  if (!presence.agents.value.some((agent) => agent.id === agentId)) return
  presence.sheens.set(agentId, { rect, at: performance.now() })
  refreshCursors(store)
  const start = performance.now()
  animateFrames(store, (now) => {
    store.requestRepaint()
    if (now - start < BUILD_SHEEN_MS) return true
    presence.sheens.delete(agentId)
    return false
  })
}

/** A peer's agent finished building: draw its sheen through this client's own frame loop. */
export function markPeerSheen(
  store: EditorStore,
  peerId: string,
  agentId: string,
  rect: Rect
): void {
  const presence = presenceOf(store)
  const peer = presence.peers.value.find((entry) => String(entry.clientId) === peerId)
  if (!peer?.agents.some((agent) => agent.id === agentId)) return
  const key = peerSheenKey(peerId, agentId)
  presence.peerSheens.set(key, { rect, at: performance.now() })
  refreshCursors(store)
  const start = performance.now()
  animateFrames(store, (now) => {
    store.requestRepaint()
    if (now - start < BUILD_SHEEN_MS) return true
    // The drawn sheen already knows its age; dropping the map entry needs no restage.
    presence.peerSheens.delete(key)
    return false
  })
}

export interface AgentHandle {
  readonly id: string
  readonly name: string
  update: (patch: Partial<Omit<AgentPresence, 'id' | 'name' | 'kind'>>) => void
  remove: () => void
}

/**
 * Announce an agent working in this document under a callsign unique among visible agents, with
 * the model and provider it runs on when they are known.
 */
export function addAgent(
  store: EditorStore,
  kind: AgentKind,
  model?: string,
  provider?: string
): AgentHandle {
  const presence = presenceOf(store)
  const taken = new Set([
    ...presence.agents.value.map((agent) => agent.name),
    ...presence.peers.value.flatMap((peer) => peer.agents.map((agent) => agent.name))
  ])
  const agent: AgentPresence = {
    id: randomHex(8),
    name: pickCallsign(taken),
    kind,
    model,
    provider,
    status: 'idle'
  }
  presence.agents.value = [...presence.agents.value, agent]
  const current = () => presence.agents.value.find((entry) => entry.id === agent.id)
  const replace = (next: AgentPresence | null) => {
    const agents = presence.agents.value
    presence.agents.value = next
      ? agents.map((entry) => (entry.id === agent.id ? next : entry))
      : agents.filter((entry) => entry.id !== agent.id)
    refreshCursors(store)
  }
  return {
    id: agent.id,
    // The owner may rename the agent.
    get name() {
      return current()?.name ?? agent.name
    },
    update: (patch) => {
      const entry = current()
      if (entry) replace({ ...entry, ...patch })
    },
    remove: () => replace(null)
  }
}

/**
 * Where an agent shows it is working on `nodeIds`: on the page they are on, whichever page the
 * agent started from, with its cursor at their top-left corner and their outlines. Null when
 * none of them is in the document.
 */
export function agentPlacement(
  store: EditorStore,
  nodeIds: readonly string[],
  fallbackPageId: string
): Pick<AgentPresence, 'pageId' | 'cursor' | 'selection' | 'outline'> | null {
  const present = nodeIds.filter((id) => store.graph.getNode(id))
  const bounds = computeContentBounds(store.graph, present)
  if (!bounds) return null
  const [first] = present
  const pageId = (first && store.graph.pageOf(first)) ?? fallbackPageId
  return {
    pageId,
    cursor: { x: bounds.minX, y: bounds.minY, pageId },
    selection: present,
    outline: undefined
  }
}
