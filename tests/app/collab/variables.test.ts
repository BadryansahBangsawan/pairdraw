import { describe, expect, test } from 'bun:test'

import * as Y from 'yjs'

import { SceneGraph, type Variable } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { parseVariableFormula } from '@pairdraw/scene-graph/variables'

import type { YRecords } from '@/app/collab/records'
import { openRoomSession, type RoomSession } from '@/app/collab/session'
import { bindVariableSync } from '@/app/collab/variables'
import { createEditorStore, type EditorStore } from '@/app/editor/session'

import { expectDefined, getNodeOrThrow } from '#tests/helpers/assert'
import { createMemoryRooms } from '#tests/helpers/collab/memory-transport'

const ROOM = 'cccccccccccccccccccccccccccccccc'
const RED: Color = { r: 1, g: 0, b: 0, a: 1 }
const BLUE: Color = { r: 0, g: 0, b: 1, a: 1 }
const GREEN: Color = { r: 0, g: 1, b: 0, a: 1 }

const noSavedCopy = () => ({ whenSynced: Promise.resolve(), destroy: () => undefined })

type Room = {
  host: EditorStore
  guest: EditorStore
  settle: () => Promise<void>
  ids: { collection: string; light: string; dark: string; brand: string; card: string }
}

/**
 * A host shares a document with a Theme collection, Light and Dark modes, a Brand color, and a
 * card filled with it; a guest joins.
 */
async function withRoom(run: (room: Room) => Promise<void>) {
  const rooms = createMemoryRooms()
  const sessions: RoomSession[] = []
  const host = createEditorStore(new SceneGraph())
  const guest = createEditorStore(new SceneGraph())
  try {
    const collection = host.graph.createCollection('Theme')
    const light = collection.defaultModeId
    const dark = expectDefined(host.graph.createMode(collection.id, 'Dark'), 'Dark mode')
    const brand = host.graph.createVariable('Brand', 'COLOR', collection.id, RED)
    brand.valuesByMode[dark] = BLUE
    const page = expectDefined(host.graph.getPages()[0], 'first page').id
    const card = host.graph.createNode('RECTANGLE', page, {
      name: 'Card',
      fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true }],
      boundVariables: { 'fills/0/color': brand.id }
    })

    const open = (store: EditorStore, origin: 'shared' | 'joined') => {
      const session = openRoomSession({
        roomId: ROOM,
        store,
        origin,
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(session)
      return session
    }
    open(host, 'shared').shareDocument()
    open(guest, 'joined')
    await rooms.settle()
    await run({
      host,
      guest,
      settle: rooms.settle,
      ids: { collection: collection.id, light, dark, brand: brand.id, card: card.id }
    })
  } finally {
    for (const session of sessions) session.dispose()
    host.preparationController.dispose()
    guest.preparationController.dispose()
  }
}

function brandOf(store: EditorStore, id: string): Variable {
  return expectDefined(store.graph.variables.get(id), 'Brand')
}

describe('variables in a room', () => {
  test('formula definitions and edits to their dependencies reach both peers', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      const base = host.graph.createVariable('space/base', 'FLOAT', ids.collection, 4)
      const gap = host.graph.createVariable('space/gap', 'FLOAT', ids.collection, 8)
      const enabled = host.graph.createVariable('enabled', 'BOOLEAN', ids.collection, true)
      const visible = host.graph.createVariable('visible', 'BOOLEAN', ids.collection, false)
      host.updateVariableValue(
        gap.id,
        ids.light,
        parseVariableFormula(host.graph, gap.id, ids.light, '{space/base} * 2').value
      )
      host.updateVariableValue(
        visible.id,
        ids.light,
        parseVariableFormula(host.graph, visible.id, ids.light, 'NOT {enabled}').value
      )
      await settle()
      expect(guest.graph.resolveVariable(gap.id)).toBe(8)
      expect(guest.graph.resolveVariable(visible.id)).toBe(false)
      guest.updateVariableValue(base.id, ids.light, 6)
      guest.updateVariableValue(enabled.id, ids.light, false)
      await settle()
      for (const store of [host, guest]) {
        expect(store.graph.resolveVariable(gap.id)).toBe(12)
        expect(store.graph.resolveVariable(visible.id)).toBe(true)
      }
    })
  })

  test('a joined tab receives the collections, modes, and values of the shared document', async () => {
    await withRoom(async ({ guest, ids }) => {
      const collection = expectDefined(guest.graph.variableCollections.get(ids.collection), 'Theme')
      expect(collection.name).toBe('Theme')
      expect(collection.modes.map((mode) => mode.name)).toEqual(['Mode 1', 'Dark'])
      expect(collection.variableIds).toEqual([ids.brand])
      expect(brandOf(guest, ids.brand).valuesByMode).toEqual({
        [ids.light]: RED,
        [ids.dark]: BLUE
      })
    })
  })

  test('an edited value reaches the other tab, where the layers bound to it draw it', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      host.updateVariableValue(ids.brand, ids.light, GREEN)
      await settle()
      expect(brandOf(guest, ids.brand).valuesByMode[ids.light]).toEqual(GREEN)
      // The renderer resolves a bound color as it draws the layer.
      const card = getNodeOrThrow(guest.graph, ids.card)
      expect(guest.graph.resolveColorVariableForNode(card.id, ids.brand)).toEqual(GREEN)
    })
  })

  test('two people editing different modes of one variable both keep their change', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      host.updateVariableValue(ids.brand, ids.light, GREEN)
      guest.updateVariableValue(ids.brand, ids.dark, RED)
      await settle()
      for (const store of [host, guest]) {
        expect(brandOf(store, ids.brand).valuesByMode).toEqual({
          [ids.light]: GREEN,
          [ids.dark]: RED
        })
      }
    })
  })

  test('two people adding variables at once both find theirs in the collection', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      const make = (store: EditorStore, name: string) => {
        const variable = store.graph.createVariable(name, 'COLOR', ids.collection, RED)
        // Created through the graph, it is registered already; the editor action records it.
        store.graph.variables.delete(variable.id)
        const collection = expectDefined(store.graph.variableCollections.get(ids.collection), 'c')
        collection.variableIds = collection.variableIds.filter((id) => id !== variable.id)
        store.addVariable(variable)
        return variable.id
      }
      const accent = make(host, 'Accent')
      const muted = make(guest, 'Muted')
      await settle()
      const lists = [host, guest].map(
        (store) =>
          expectDefined(store.graph.variableCollections.get(ids.collection), 'c').variableIds
      )
      expect(lists[0]).toEqual(lists[1])
      expect(new Set(lists[0])).toEqual(new Set([ids.brand, accent, muted]))
    })
  })

  test('an undo reaches the other tab', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      host.renameVariable(ids.brand, 'Primary')
      await settle()
      expect(brandOf(guest, ids.brand).name).toBe('Primary')
      host.undoAction()
      await settle()
      expect(brandOf(guest, ids.brand).name).toBe('Brand')
    })
  })

  test('a removed collection is removed for everyone, with its variables', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      host.removeCollection(ids.collection)
      await settle()
      expect(guest.graph.variableCollections.has(ids.collection)).toBe(false)
      expect(guest.graph.variables.has(ids.brand)).toBe(false)
    })
  })

  test('an edit not yet in the history still reaches the room when a peer’s edit lands first', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      // A plugin script changes the graph at once and records its undo step when it ends.
      const theme = expectDefined(host.graph.variableCollections.get(ids.collection), 'Theme')
      theme.name = 'Palette'
      guest.updateVariableValue(ids.brand, ids.light, GREEN)
      await settle()
      host.updateVariableValue(ids.brand, ids.dark, GREEN)
      await settle()
      expect(guest.graph.variableCollections.get(ids.collection)?.name).toBe('Palette')
    })
  })

  test('which mode a collection shows stays each viewer’s own', async () => {
    await withRoom(async ({ host, guest, settle, ids }) => {
      host.setActiveMode(ids.collection, ids.dark)
      await settle()
      expect(host.graph.activeMode.get(ids.collection)).toBe(ids.dark)
      expect(guest.graph.activeMode.get(ids.collection)).toBeUndefined()
    })
  })

  test('a stored document tab joining a room drops variables already deleted in the room', async () => {
    const rooms = createMemoryRooms()
    const sessions: RoomSession[] = []
    const host = createEditorStore(new SceneGraph())
    const lateTab = createEditorStore(new SceneGraph())
    try {
      // Both tabs open the same saved document (with Brand and Accent in Theme).
      for (const store of [host, lateTab]) {
        const col = store.graph.createCollection('Theme')
        col.id = 'col:theme'
        store.graph.variableCollections.clear()
        store.graph.variableCollections.set(col.id, col)
        const brand = store.graph.createVariable('Brand', 'COLOR', col.id, RED)
        brand.id = 'var:brand'
        const accent = store.graph.createVariable('Accent', 'COLOR', col.id, BLUE)
        accent.id = 'var:accent'
        store.graph.variables.clear()
        store.graph.variables.set(brand.id, brand)
        store.graph.variables.set(accent.id, accent)
        col.variableIds = [brand.id, accent.id]
      }

      const hostSession = openRoomSession({
        roomId: ROOM,
        store: host,
        origin: 'shared',
        holdsDocument: true,
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(hostSession)
      hostSession.shareDocument()
      await rooms.settle()

      // Host deletes Brand in the live room before lateTab opens its saved copy.
      host.removeVariable('var:brand')
      await rooms.settle()
      expect(host.graph.variables.has('var:brand')).toBe(false)

      const lateSession = openRoomSession({
        roomId: ROOM,
        store: lateTab,
        origin: 'shared',
        holdsDocument: true,
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(lateSession)
      await rooms.settle()

      // lateTab must drop the deleted variable and agree with host on Theme.variableIds.
      expect(lateTab.graph.variables.has('var:brand')).toBe(false)
      expect(lateTab.graph.variableCollections.get('col:theme')?.variableIds).toEqual([
        'var:accent'
      ])
    } finally {
      for (const session of sessions) session.dispose()
      host.preparationController.dispose()
      lateTab.preparationController.dispose()
    }
  })

  test('deleting a variable while another peer adds one leaves no dangling variable id in the collection', () => {
    const host = createEditorStore(new SceneGraph())
    const guest = createEditorStore(new SceneGraph())
    const hostDoc = new Y.Doc()
    const guestDoc = new Y.Doc()
    // Higher clientID wins Yjs LWW on collection.variableIds, making the race deterministic.
    hostDoc.clientID = 1
    guestDoc.clientID = 2
    const sync = (from: Y.Doc, to: Y.Doc) => {
      Y.applyUpdate(to, Y.encodeStateAsUpdate(from, Y.encodeStateVector(to)))
    }
    try {
      const collection = host.graph.createCollection('Theme')
      const brand = host.graph.createVariable('Brand', 'COLOR', collection.id, RED)

      const hostVars = bindVariableSync({
        store: host,
        ydoc: hostDoc,
        yvariables: hostDoc.getMap('variables') as YRecords,
        ycollections: hostDoc.getMap('collections') as YRecords
      })
      const guestVars = bindVariableSync({
        store: guest,
        ydoc: guestDoc,
        yvariables: guestDoc.getMap('variables') as YRecords,
        ycollections: guestDoc.getMap('collections') as YRecords
      })
      try {
        hostVars.share()
        sync(hostDoc, guestDoc)
        expect(guest.graph.variables.has(brand.id)).toBe(true)

        // Concurrently: host deletes Brand while guest adds Accent to the same collection.
        host.removeVariable(brand.id)
        const accent = guest.graph.createVariable('Accent', 'COLOR', collection.id, BLUE)
        guest.graph.variables.delete(accent.id)
        const guestCol = expectDefined(guest.graph.variableCollections.get(collection.id), 'col')
        guestCol.variableIds = guestCol.variableIds.filter((id) => id !== accent.id)
        guest.addVariable(accent)

        sync(hostDoc, guestDoc)
        sync(guestDoc, hostDoc)

        expect(host.graph.variables.has(brand.id)).toBe(false)
        expect(guest.graph.variables.has(brand.id)).toBe(false)
        expect(host.graph.variableCollections.get(collection.id)?.variableIds).not.toContain(
          brand.id
        )
        expect(guest.graph.variableCollections.get(collection.id)?.variableIds).not.toContain(
          brand.id
        )
      } finally {
        hostVars.dispose()
        guestVars.dispose()
      }
    } finally {
      hostDoc.destroy()
      guestDoc.destroy()
      host.preparationController.dispose()
      guest.preparationController.dispose()
    }
  })

  test('a joining tab’s own variable edits before receiving the room stay out of the room', async () => {
    const rooms = createMemoryRooms()
    const sessions: RoomSession[] = []
    const host = createEditorStore(new SceneGraph())
    const guest = createEditorStore(new SceneGraph())
    try {
      const hostCol = host.graph.createCollection('Host Theme')
      host.graph.createVariable('Host Color', 'COLOR', hostCol.id, RED)

      // Guest opens the room before the host shares anything, and edits a local variable.
      const guestSession = openRoomSession({
        roomId: ROOM,
        store: guest,
        origin: 'joined',
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(guestSession)
      const localCol = guest.graph.createCollection('Local Draft')
      const localVar = guest.graph.createVariable('Local Secret', 'COLOR', localCol.id, GREEN)
      guest.renameVariable(localVar.id, 'Local Secret Renamed')
      await rooms.settle()

      const hostSession = openRoomSession({
        roomId: ROOM,
        store: host,
        origin: 'shared',
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(hostSession)
      hostSession.shareDocument()
      await rooms.settle()

      // Guest's pre-join local variable must never leak into the host's shared room.
      expect(host.graph.variables.has(localVar.id)).toBe(false)
      expect(host.graph.variableCollections.has(localCol.id)).toBe(false)
    } finally {
      for (const session of sessions) session.dispose()
      host.preparationController.dispose()
      guest.preparationController.dispose()
    }
  })

  test('sharing a read-only tab keeps its variables and shares them with the room', async () => {
    const rooms = createMemoryRooms()
    const sessions: RoomSession[] = []
    const host = createEditorStore(new SceneGraph())
    const guest = createEditorStore(new SceneGraph())
    try {
      const col = host.graph.createCollection('Theme')
      const brand = host.graph.createVariable('Brand', 'COLOR', col.id, RED)
      host.setReadOnly(true)

      const hostSession = openRoomSession({
        roomId: ROOM,
        store: host,
        origin: 'shared',
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(hostSession)
      hostSession.shareDocument()

      const guestSession = openRoomSession({
        roomId: ROOM,
        store: guest,
        origin: 'joined',
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(guestSession)
      await rooms.settle()

      expect(host.graph.variables.has(brand.id)).toBe(true)
      expect(host.graph.variableCollections.has(col.id)).toBe(true)
      expect(guest.graph.variables.has(brand.id)).toBe(true)
      expect(guest.graph.variableCollections.has(col.id)).toBe(true)
    } finally {
      for (const session of sessions) session.dispose()
      host.preparationController.dispose()
      guest.preparationController.dispose()
    }
  })

  test('a stored document tab keeps variable edits made before the room arrives', async () => {
    const rooms = createMemoryRooms()
    const sessions: RoomSession[] = []
    const host = createEditorStore(new SceneGraph())
    const lateTab = createEditorStore(new SceneGraph())
    try {
      for (const store of [host, lateTab]) {
        const col = store.graph.createCollection('Theme')
        col.id = 'col:theme'
        store.graph.variableCollections.clear()
        store.graph.variableCollections.set(col.id, col)
        const brand = store.graph.createVariable('Brand', 'COLOR', col.id, RED)
        brand.id = 'var:brand'
        store.graph.variables.clear()
        store.graph.variables.set(brand.id, brand)
        col.variableIds = [brand.id]
      }

      const hostSession = openRoomSession({
        roomId: ROOM,
        store: host,
        origin: 'shared',
        holdsDocument: true,
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(hostSession)
      hostSession.shareDocument()
      await rooms.settle()

      const lateSession = openRoomSession({
        roomId: ROOM,
        store: lateTab,
        origin: 'shared',
        holdsDocument: true,
        joinRoom: rooms.join,
        openSavedCopy: noSavedCopy
      })
      sessions.push(lateSession)

      // Edit before the room's state settles on lateTab.
      lateTab.renameVariable('var:brand', 'Brand2')
      const mine = lateTab.graph.createVariable('Mine', 'COLOR', 'col:theme', BLUE)
      lateTab.graph.variables.delete(mine.id)
      const theme = expectDefined(lateTab.graph.variableCollections.get('col:theme'), 'Theme')
      theme.variableIds = theme.variableIds.filter((id) => id !== mine.id)
      lateTab.addVariable(mine)

      await rooms.settle()

      expect(lateTab.graph.variables.get('var:brand')?.name).toBe('Brand2')
      expect(host.graph.variables.get('var:brand')?.name).toBe('Brand2')
      expect(lateTab.graph.variables.has(mine.id)).toBe(true)
      expect(host.graph.variables.has(mine.id)).toBe(true)
    } finally {
      for (const session of sessions) session.dispose()
      host.preparationController.dispose()
      lateTab.preparationController.dispose()
    }
  })
})
