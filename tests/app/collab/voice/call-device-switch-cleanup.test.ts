import { describe, expect, test } from 'bun:test'

import { effectScope, nextTick } from 'vue'

import { SceneGraph } from '@pairdraw/scene-graph'

import { openRoomSession } from '@/app/collab/session'
import { createVoiceCall, SYSTEM_DEVICE } from '@/app/collab/voice/call'
import { createEditorStore } from '@/app/editor/session'
import { createDeferred } from '@/app/runtime/deferred'

import { createMemoryRooms } from '#tests/helpers/collab/memory-transport'
import { asDouble } from '#tests/helpers/doubles'

const ROOM = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'

const settle = () =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, 0)
  })

function switchableMicrophone() {
  const stopped: string[] = []
  let opened = 0
  let holdNext: ReturnType<typeof createDeferred<true>> | null = null

  const navigator = asDouble<Navigator>({
    mediaDevices: {
      enumerateDevices: async () => [
        { kind: 'audioinput', deviceId: 'built-in', label: 'Built-in' },
        { kind: 'audioinput', deviceId: 'headset', label: 'Headset' }
      ],
      getUserMedia: async () => {
        const pending = holdNext
        holdNext = null
        if (pending) await pending.promise
        const id = `track-${++opened}`
        const track = { id, kind: 'audio', enabled: true, stop: () => stopped.push(id) }
        return asDouble<MediaStream>({
          id: `stream-${opened}`,
          getTracks: () => [track],
          getAudioTracks: () => [track]
        })
      },
      addEventListener: () => undefined,
      removeEventListener: () => undefined
    }
  })

  return {
    navigator,
    stopped,
    opened: () => opened,
    holdNextOpen() {
      holdNext = createDeferred<true>()
      return holdNext
    }
  }
}

describe('voice call microphone cleanup on device switch', () => {
  test('leaving a call while switching microphones stops the microphone that finishes opening', async () => {
    const rooms = createMemoryRooms()
    const store = createEditorStore(new SceneGraph())
    const session = openRoomSession({
      roomId: ROOM,
      store,
      origin: 'shared',
      joinRoom: rooms.join,
      openSavedCopy: () => ({ whenSynced: Promise.resolve(), destroy: () => undefined })
    })
    const mic = switchableMicrophone()
    const scope = effectScope(true)
    const call = scope.run(() => createVoiceCall({ navigator: mic.navigator }))
    try {
      if (!call) throw new Error('Voice call did not start')
      await settle()
      call.inputId.value = 'built-in'
      await nextTick()

      await call.join(session)
      expect(call.room.value).toBe(session)

      const pendingSwitch = mic.holdNextOpen()
      call.inputId.value = 'headset'
      await nextTick()
      await settle()

      call.leave()
      expect(call.room.value).toBeNull()

      pendingSwitch.resolve(true)
      await settle()

      expect(call.room.value).toBeNull()
      expect(mic.stopped).toHaveLength(mic.opened())
    } finally {
      if (call) call.inputId.value = SYSTEM_DEVICE
      scope.stop()
      session.dispose()
      store.preparationController.dispose()
    }
  })

  test('disposing the room while switching microphones stops the microphone that finishes opening', async () => {
    const rooms = createMemoryRooms()
    const store = createEditorStore(new SceneGraph())
    const session = openRoomSession({
      roomId: ROOM,
      store,
      origin: 'shared',
      joinRoom: rooms.join,
      openSavedCopy: () => ({ whenSynced: Promise.resolve(), destroy: () => undefined })
    })
    const mic = switchableMicrophone()
    const scope = effectScope(true)
    const call = scope.run(() => createVoiceCall({ navigator: mic.navigator }))
    try {
      if (!call) throw new Error('Voice call did not start')
      await settle()
      call.inputId.value = 'built-in'
      await nextTick()

      await call.join(session)
      expect(call.room.value).toBe(session)

      const pendingSwitch = mic.holdNextOpen()
      call.inputId.value = 'headset'
      await nextTick()
      await settle()

      session.dispose()
      await nextTick()
      expect(call.room.value).toBeNull()

      pendingSwitch.resolve(true)
      await settle()

      expect(call.room.value).toBeNull()
      expect(mic.stopped).toHaveLength(mic.opened())
    } finally {
      if (call) call.inputId.value = SYSTEM_DEVICE
      scope.stop()
      session.dispose()
      store.preparationController.dispose()
    }
  })
})
