import { describe, expect, setDefaultTimeout, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { FIXTURES } from '#core-tests/helpers/fig/fixtures'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { guidToString } from '@pairdraw/kiwi/fig/guid'
import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import {
  claimSlotContent,
  resetSlotContent,
  slotPropertyId,
  slotScope
} from '@pairdraw/scene-graph/slots'

import { withFigExportRuntime } from '#core/canvas/text/shape'
import { writePatchedFigFile } from '#core/io/formats/fig/export/patch'
import { parseFigFileViaWorker } from '#core/io/formats/fig/read'
import { releaseFigArchive } from '#core/kiwi/fig/session/archive/access'

setDefaultTimeout(60_000)

const PAGE = 'Slots fixture'

type SlotRecord = NodeChange & { isSlotContent?: boolean }

const fixture = () => Bun.file(`${FIXTURES}/slots.fig`).arrayBuffer()

async function open(): Promise<SceneGraph> {
  return parseFigFile(await fixture())
}

function layerNamed(graph: SceneGraph, name: string): SceneNode {
  const layer = [...graph.nodes.values()].find((node) => node.name === name)
  return expectDefined(layer, name)
}

function slotOf(graph: SceneGraph, instanceName: string): SceneNode {
  const instance = layerNamed(graph, instanceName)
  return expectDefined(
    graph.getChildren(instance.id).find((child) => slotPropertyId(child)),
    `${instanceName} slot`
  )
}

interface LayerShape {
  name: string
  type: string
  bounds: number[]
  children: LayerShape[]
}

interface LayerStructure {
  name: string
  type: string
  children: LayerStructure[]
}

function pageChildren(graph: SceneGraph): SceneNode[] {
  const page = expectDefined(graph.getPages().find((candidate) => candidate.name === PAGE))
  return graph.getChildren(page.id)
}

/** What the slots page shows, independent of the IDs one session gave its layers. */
function shapeOf(graph: SceneGraph): LayerShape[] {
  const shape = (node: SceneNode): LayerShape => ({
    name: node.name,
    type: node.type,
    bounds: [node.x, node.y, node.width, node.height].map((value) => Math.round(value * 100)),
    children: graph.getChildren(node.id).map(shape)
  })
  return pageChildren(graph).map(shape)
}

/**
 * The same page without geometry. TEXT bounds depend on the fonts a session resolved, so the
 * whole-document export of an edit already does not match the live document's bounds; structure is
 * what the two save paths must agree on.
 */
function structureOf(graph: SceneGraph): LayerStructure[] {
  const shape = (node: SceneNode): LayerStructure => ({
    name: node.name,
    type: node.type,
    children: graph.getChildren(node.id).map(shape)
  })
  return pageChildren(graph).map(shape)
}

const reopen = (bytes: Uint8Array) =>
  parseFigFileViaWorker(bytes.slice().buffer as ArrayBuffer, { populate: 'all' })

const recordsOf = (bytes: Uint8Array) =>
  parseFigBuffer(bytes.slice().buffer as ArrayBuffer).nodeChanges as SlotRecord[]

/** The patched save, or null when the patch path refused the document. */
function patchedSave(graph: SceneGraph): Promise<Uint8Array | null> {
  return withFigExportRuntime(graph, undefined, (runtime) => writePatchedFigFile(graph, runtime))
}

/** Every `slotContentIdValue` in a record's override data, as `session:local`. */
function assignedGuids(value: unknown, found: string[] = []): string[] {
  if (!value || typeof value !== 'object') return found
  const slot = (value as { slotContentIdValue?: { guid?: unknown } }).slotContentIdValue
  const guid = slot?.guid
  if (guid) found.push(guidToString(guid as Parameters<typeof guidToString>[0]))
  for (const [key, child] of Object.entries(value)) {
    if (key !== 'slotContentIdValue') assignedGuids(child, found)
  }
  return found
}

/**
 * Every content frame: on the internal canvas, at a position of its own, and assigned as often as
 * the archive assigned it (the fixture holds one orphan frame no instance names, in both saves).
 */
function expectContentFramesPlaced(
  records: readonly SlotRecord[],
  archiveRecords: readonly SlotRecord[]
): void {
  const internal = expectDefined(
    records.find((record) => record.type === 'CANVAS' && record.internalOnly)
  )
  const internalId = guidToString(expectDefined(internal.guid))
  const frames = records.filter((record) => record.isSlotContent)
  const assigned = records.flatMap((record) => assignedGuids(record))
  const archiveAssigned = archiveRecords.flatMap((record) => assignedGuids(record))
  const count = (ids: string[], id: string) => ids.filter((candidate) => candidate === id).length
  for (const frame of frames) {
    expect(guidToString(expectDefined(frame.parentIndex?.guid))).toBe(internalId)
    const id = guidToString(expectDefined(frame.guid))
    const expected =
      count(archiveAssigned, id) === 0 && !archiveRecords.some((record) => guidKey(record) === id)
        ? 1
        : count(archiveAssigned, id)
    expect(count(assigned, id)).toBe(expected)
  }
  const positions = records
    .filter((record) => record.parentIndex && guidToString(record.parentIndex.guid) === internalId)
    .map((record) => record.parentIndex?.position)
  expect(new Set(positions).size).toBe(positions.length)
}

/** A slot frame's scope, which carries the instance assigning it. */
function slotAt(graph: SceneGraph, instanceName: string) {
  const scope = slotScope(graph, slotOf(graph, instanceName).id)
  if (scope.kind !== 'slot') throw new Error(`${instanceName} is ${scope.kind}`)
  return scope
}

/**
 * No record names slot content the file does not hold: an assignment must point at a frame the
 * archive carries, or the reader drops the content and the instance names a missing layer.
 */
function expectNoDanglingAssignments(records: readonly SlotRecord[]): void {
  const ids = new Set(records.map((record) => guidKey(record)))
  // `4294967295:4294967295` is the placeholder a slot definition carries when it names nothing.
  const named = records.flatMap((record) => assignedGuids(record))
  expect(named.filter((id) => id !== '4294967295:4294967295' && !ids.has(id))).toEqual([])
}

/** The same edit saved through the patch path and through the whole-document export. */
async function saveBothWays(edit: (graph: SceneGraph) => void) {
  const graph = await open()
  edit(graph)
  const patched = expectDefined(await patchedSave(graph), 'patched save')
  const fullGraph = await open()
  edit(fullGraph)
  releaseFigArchive(fullGraph)
  const full = await exportFigFile(fullGraph)
  return { graph, patched, full }
}

describe('saving an edit to slot content into its archive', () => {
  test('writes the edited slot content without the whole-document export', async () => {
    const original = await fixture()
    const { graph, patched, full } = await saveBothWays((graph) => {
      graph.updateNode(layerNamed(graph, 'Added text').id, { name: 'Edited text' })
      graph.createNode('ELLIPSE', slotOf(graph, 'A filled').id, {
        name: 'New dot',
        width: 12,
        height: 12
      })
    })

    const reopened = await reopen(patched)
    const names = (target: SceneGraph) =>
      target.getChildren(slotOf(target, 'A filled').id).map((child) => child.name)
    expect(names(reopened)).toEqual(['Edited text', 'Added rectangle', 'New dot'])
    // The patched file reads as the whole-document export of the same edit does.
    // The patched file shows the document that was saved, and the same structure the
    // whole-document export writes for the same edit (geometry differs per session's fonts).
    expect(shapeOf(reopened)).toEqual(shapeOf(graph))
    expect(structureOf(reopened)).toEqual(structureOf(await reopen(full)))

    const beforeRecords = recordsOf(new Uint8Array(original))
    const before = new Map(beforeRecords.map((record) => [guidKey(record), record]))
    // An instance whose slots nobody edited keeps the archive's record bytes, assignment included.
    const untouchedInstance = beforeRecords.find(
      (record) =>
        record.type === 'INSTANCE' &&
        assignedGuids(record).length > 0 &&
        !record.name?.includes('A filled')
    )
    const instanceKey = guidKey(expectDefined(untouchedInstance))
    const after = recordsOf(patched)
    expect(after.find((record) => guidKey(record) === instanceKey)).toEqual(before.get(instanceKey))
    // The replaced content frame goes; the other instances' frames stay as the archive saved them.
    expect(after.some((record) => guidKey(record) === '14:42')).toBe(false)
    for (const id of ['14:56', '14:87', '14:133', '14:136'])
      expect(after.find((record) => guidKey(record) === id)).toEqual(before.get(id))
    expect(after.filter((record) => record.isSlotContent)).toHaveLength(10)
    expectContentFramesPlaced(after, beforeRecords)
  })

  test('drops the content of a nested instance with the content frame holding it', async () => {
    const { patched, full } = await saveBothWays((graph) => {
      graph.updateNode(layerNamed(graph, 'Inner added').id, { name: 'Inner edited' })
    })
    const after = recordsOf(patched)
    for (const id of ['14:133', '14:134', '14:136'])
      expect(after.some((record) => guidKey(record) === id)).toBe(false)
    expect(after.filter((record) => record.isSlotContent)).toHaveLength(10)
    expectContentFramesPlaced(
      after,
      recordsOf(await fixture().then((buffer) => new Uint8Array(buffer)))
    )
    const reopened = await reopen(patched)
    expect(structureOf(reopened)).toEqual(structureOf(await reopen(full)))
    expect(JSON.stringify(structureOf(reopened))).toContain('"Inner edited"')
  })

  test('drops the content frames of an instance the edit removes', async () => {
    const graph = await open()
    graph.deleteNode(layerNamed(graph, 'A filled').id)
    const patched = expectDefined(await patchedSave(graph), 'patched save')
    const after = recordsOf(patched)
    expect(after.some((record) => guidKey(record) === '14:42')).toBe(false)
    expect(after.filter((record) => record.isSlotContent)).toHaveLength(9)
    expectContentFramesPlaced(
      after,
      recordsOf(await fixture().then((buffer) => new Uint8Array(buffer)))
    )
  })
})

describe('a slot whose owner changes', () => {
  test('reset to its component drops the assignment and the frame it named', async () => {
    const graph = await open()
    const instance = layerNamed(graph, 'A filled')
    resetSlotContent(graph, slotAt(graph, 'A filled'))
    const patched = expectDefined(await patchedSave(graph), 'patched save')
    const after = recordsOf(patched)
    const record = after.find((candidate) => guidKey(candidate) === instance.id)
    expect(assignedGuids(record ?? ({} as SlotRecord))).toEqual([])
    expect(after.some((candidate) => guidKey(candidate) === '14:42')).toBe(false)
    expectNoDanglingAssignments(after)

    const fullGraph = await open()
    resetSlotContent(fullGraph, slotAt(fullGraph, 'A filled'))
    releaseFigArchive(fullGraph)
    const full = await exportFigFile(fullGraph)
    const reopened = await reopen(patched)
    expect(structureOf(reopened)).toEqual(structureOf(await reopen(full)))
    expect(
      assignedGuids(
        recordsOf(patched).find((r) => guidKey(r) === instance.id) ?? ({} as SlotRecord)
      )
    ).toEqual(
      assignedGuids(recordsOf(full).find((r) => guidKey(r) === instance.id) ?? ({} as SlotRecord))
    )
  })

  test('claiming a slot that followed its component writes the assignment', async () => {
    const graph = await open()
    const instance = layerNamed(graph, 'A untouched')
    claimSlotContent(graph, slotAt(graph, 'A untouched'))
    const patched = expectDefined(await patchedSave(graph), 'patched save')
    const after = recordsOf(patched)
    expect(
      assignedGuids(
        after.find((candidate) => guidKey(candidate) === instance.id) ?? ({} as SlotRecord)
      )
    ).toHaveLength(1)
    expectNoDanglingAssignments(after)

    const fullGraph = await open()
    claimSlotContent(fullGraph, slotAt(fullGraph, 'A untouched'))
    releaseFigArchive(fullGraph)
    const full = await exportFigFile(fullGraph)
    expect(structureOf(await reopen(patched))).toEqual(structureOf(await reopen(full)))
  })
})

function guidKey(record: NodeChange): string {
  return record.guid ? guidToString(record.guid) : ''
}
