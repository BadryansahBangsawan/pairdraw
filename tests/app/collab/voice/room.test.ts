import { describe, expect, test } from 'bun:test'

import { nextTick, ref } from 'vue'
import type { Awareness } from 'y-protocols/awareness'

import { SceneGraph } from '@pairdraw/scene-graph'

import { openRoomSession, type RoomSession } from '@/app/collab/session'
import type { CollabRoomTransport } from '@/app/collab/transport'
import type { RemotePeer } from '@/app/collab/types'
import { attachRoomVoice, type Microphone } from '@/app/collab/voice/room'
import { createEditorStore, type EditorStore } from '@/app/editor/session'

import { createMemoryRooms, type MemorySend } from '#tests/helpers/collab/memory-transport'
import { asDouble } from '#tests/helpers/doubles'
import { armedAt, withIntervalArms } from '#tests/helpers/interval-arms'

const ROOM = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
/** Matches the level sampler in the room, which is what these tests count. */
const LEVEL_INTERVAL_MS = 100

const noSavedCopy = () => ({ whenSynced: Promise.resolve(), destroy: () => undefined })

function microphone(id: string): Microphone {
  return {
    track: asDouble<MediaStreamTrack>({
      id,
      kind: 'audio',
      enabled: true,
      addEventListener: () => undefined
    }),
    stream: asDouble<MediaStream>({ id: `${id}-stream` })
  }
}

async function withCall(
  run: (
    host: RoomSession,
    guest: RoomSession,
    rooms: { settle: () => Promise<void>; sends: () => MemorySend[] }
  ) => Promise<void>
) {
  const rooms = createMemoryRooms()
  const stores: EditorStore[] = []
  const open = (origin: 'shared' | 'joined') => {
    const store = createEditorStore(new SceneGraph())
    stores.push(store)
    return openRoomSession({
      roomId: ROOM,
      store,
      origin,
      joinRoom: rooms.join,
      openSavedCopy: noSavedCopy
    })
  }
  const host = open('shared')
  const guest = open('joined')
  try {
    await rooms.settle()
    await run(host, guest, rooms)
  } finally {
    host.dispose()
    guest.dispose()
    for (const store of stores) store.preparationController.dispose()
  }
}

const sentTracks = (sends: MemorySend[]) => sends.map((send) => send.track.id).toSorted()

describe('room voice calls', () => {
  test('joining, muting, and leaving reach everyone in the room', async () => {
    await withCall(async (host, guest, { settle }) => {
      host.voice.join(false)
      await settle()
      expect(guest.voice.members.value.map((peer) => peer.clientId)).toEqual([
        host.voice.localClientId
      ])
      expect(guest.voice.members.value[0]?.voice?.muted).toBe(false)

      host.voice.setMuted(true)
      await settle()
      expect(guest.voice.members.value[0]?.voice?.muted).toBe(true)

      host.voice.leave()
      await settle()
      expect(guest.voice.members.value).toEqual([])
    })
  })

  test('a microphone reaches only people in the call, and stops when they leave it', async () => {
    await withCall(async (host, guest, { settle, sends }) => {
      host.voice.join(false)
      host.voice.setMicrophone(microphone('host-mic'))
      await settle()
      expect(sends()).toEqual([])

      guest.voice.join(false)
      guest.voice.setMicrophone(microphone('guest-mic'))
      await settle()
      expect(sentTracks(sends())).toEqual(['guest-mic', 'host-mic'])
      expect(host.voice.audio.value.get(guest.voice.localClientId)?.id).toBe('guest-mic')
      expect(guest.voice.audio.value.get(host.voice.localClientId)?.id).toBe('host-mic')

      guest.voice.leave()
      await settle()
      expect(sends()).toEqual([])
      expect(host.voice.audio.value.size).toBe(0)
      expect(guest.voice.audio.value.size).toBe(0)
    })
  })

  test('switching microphones replaces what each listener hears', async () => {
    await withCall(async (host, guest, { settle, sends }) => {
      host.voice.join(false)
      guest.voice.join(false)
      host.voice.setMicrophone(microphone('built-in'))
      await settle()
      expect(sentTracks(sends())).toEqual(['built-in'])

      host.voice.setMicrophone(microphone('headset'))
      await settle()
      expect(sentTracks(sends())).toEqual(['headset'])
      expect(guest.voice.audio.value.get(host.voice.localClientId)?.id).toBe('headset')
    })
  })

  test('someone leaving the room leaves its call', async () => {
    await withCall(async (host, guest, { settle, sends }) => {
      host.voice.join(false)
      host.voice.setMicrophone(microphone('host-mic'))
      guest.voice.join(false)
      await settle()
      expect(sentTracks(sends())).toEqual(['host-mic'])

      guest.dispose()
      await settle()
      expect(host.voice.members.value).toEqual([])
      expect(sends()).toEqual([])
    })
  })

  test('a room gone while the microphone prompt was open refuses the call', async () => {
    await withCall(async (host, guest, { settle }) => {
      host.dispose()
      expect(host.voice.join(false)).toBe(false)
      expect(host.voice.joined.value).toBe(false)
      await settle()
      expect(guest.voice.members.value).toEqual([])
    })
  })

  test('reads no levels while muted and alone, and reads them once they can change', async () => {
    await withIntervalArms(async (armed) => {
      await withCall(async (host, guest, { settle }) => {
        host.voice.join(true)
        await settle()
        expect(armedAt(armed, LEVEL_INTERVAL_MS)).toBe(0)

        host.voice.setMuted(false)
        await settle()
        expect(armedAt(armed, LEVEL_INTERVAL_MS)).toBe(1)

        host.voice.setMuted(true)
        await settle()
        expect(armedAt(armed, LEVEL_INTERVAL_MS)).toBe(0)

        // Someone else in the call can speak while we are muted, so their level is still read:
        // ours resumes, and theirs was already reading its own.
        guest.voice.join(false)
        guest.voice.setMicrophone(microphone('guest-mic'))
        await settle()
        expect(host.voice.audio.value.size).toBe(1)
        expect(armedAt(armed, LEVEL_INTERVAL_MS)).toBe(2)
      })
    })
  })

  test('clears local speaking state when muting pauses level sampling', async () => {
    const localClientId = 1
    const remoteClientId = 2
    const peerId = 'peer-2'
    let localAudioLevel = 0.5
    const mic = microphone('local-mic')
    const peers = ref<readonly RemotePeer[]>([
      {
        clientId: remoteClientId,
        name: 'Guest',
        color: { r: 0.2, g: 0.4, b: 0.8, a: 1 },
        agents: [],
        voice: { muted: true }
      }
    ])
    const rtc = asDouble<RTCPeerConnection>({
      getSenders: () => [
        asDouble<RTCRtpSender>({
          track: mic.track,
          getStats: () =>
            Promise.resolve(
              asDouble<RTCStatsReport>(
                new Map([['src', { type: 'media-source', audioLevel: localAudioLevel }]])
              )
            )
        })
      ],
      getReceivers: () => []
    })
    const voice = attachRoomVoice({
      awareness: asDouble<Awareness>({
        clientID: localClientId,
        setLocalStateField: () => undefined
      }),
      peers,
      connection: {
        room: asDouble<CollabRoomTransport>({
          media: {
            addTrack: () => undefined,
            removeTrack: () => undefined,
            replaceTrack: () => undefined,
            onPeerTrack: () => undefined,
            connection: (id: string) => (id === peerId ? rtc : undefined)
          }
        }),
        onPeerLeave: () => () => undefined,
        peerForClient: (clientId) => (clientId === remoteClientId ? peerId : undefined)
      }
    })
    try {
      voice.join(false)
      voice.setMicrophone(mic)
      await new Promise<void>((resolve) => {
        setTimeout(resolve, LEVEL_INTERVAL_MS + 40)
      })
      expect(voice.speaking.value.has(localClientId)).toBe(true)

      localAudioLevel = 0
      voice.setMuted(true)
      await nextTick()
      expect(voice.speaking.value.size).toBe(0)

      // Resuming immediately while silent must not revive the stale speaking entry.
      voice.setMuted(false)
      await new Promise<void>((resolve) => {
        setTimeout(resolve, LEVEL_INTERVAL_MS + 40)
      })
      expect(voice.speaking.value.size).toBe(0)
    } finally {
      voice.dispose()
    }
  })

  test('clears remote speaking state when the last remote track ends while muted', async () => {
    const localClientId = 1
    const remoteClientId = 2
    const peerId = 'peer-2'
    let onTrack: ((track: MediaStreamTrack, id: string) => void) | undefined
    let onEnded: (() => void) | undefined
    const remoteTrack = asDouble<MediaStreamTrack>({
      id: 'remote-mic',
      kind: 'audio',
      enabled: true,
      addEventListener: (event: string, listener: () => void) => {
        if (event === 'ended') onEnded = listener
      }
    })
    const peers = ref<readonly RemotePeer[]>([
      {
        clientId: remoteClientId,
        name: 'Guest',
        color: { r: 0.2, g: 0.4, b: 0.8, a: 1 },
        agents: [],
        voice: { muted: false }
      }
    ])
    const rtc = asDouble<RTCPeerConnection>({
      getSenders: () => [],
      getReceivers: () => [
        asDouble<RTCRtpReceiver>({
          track: remoteTrack,
          getSynchronizationSources: () => [{ audioLevel: 0.5 }]
        })
      ]
    })
    const voice = attachRoomVoice({
      awareness: asDouble<Awareness>({
        clientID: localClientId,
        setLocalStateField: () => undefined
      }),
      peers,
      connection: {
        room: asDouble<CollabRoomTransport>({
          media: {
            addTrack: () => undefined,
            removeTrack: () => undefined,
            replaceTrack: () => undefined,
            onPeerTrack: (handler: (track: MediaStreamTrack, peerId: string) => void) => {
              onTrack = handler
            },
            connection: (id: string) => (id === peerId ? rtc : undefined)
          }
        }),
        onPeerLeave: () => () => undefined,
        peerForClient: (clientId) => (clientId === remoteClientId ? peerId : undefined)
      }
    })
    try {
      voice.join(true)
      onTrack?.(remoteTrack, peerId)
      await nextTick()
      await new Promise<void>((resolve) => {
        setTimeout(resolve, LEVEL_INTERVAL_MS + 40)
      })
      expect(voice.speaking.value.has(remoteClientId)).toBe(true)

      onEnded?.()
      await nextTick()
      expect(voice.audio.value.size).toBe(0)
      expect(voice.speaking.value.size).toBe(0)
    } finally {
      voice.dispose()
    }
  })
})
