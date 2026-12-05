import type { SceneNode } from '@pairdraw/scene-graph'

import { entranceDelays } from '#core/canvas/overlays/ai/motion'
import type { SkiaRenderer } from '#core/canvas/renderer'
import { changesShaping } from '#core/canvas/text/paragraph/inputs'

export function invalidateScenePicture(r: SkiaRenderer): void {
  r.scenePicture?.delete()
  r.scenePicture = null
  r.scenePictureVersion = -1
  r.scenePictureFontGeneration = -1
  r.sceneBacking?.image.delete()
  r.sceneBacking = null
  r.sceneBackingBuild?.surface.dispose()
  r.sceneBackingBuild = null
}

export function clearSubtreePictureCache(r: SkiaRenderer): void {
  for (const entry of r.subtreePictureCache.values()) entry.picture.delete()
  r.subtreePictureCache.clear()
  r.subtreePictureCachePageId = null
  r.subtreePictureCacheSceneVersion = -1
  r.subtreePictureCachePositionPreviewVersion = -1
  r.subtreePictureCacheFontGeneration = -1
}

/** Resolved bound-paint key each cached node picture was recorded with, when it had one. */
const nodePicturePaintKeys = new WeakMap<SkiaRenderer, Map<string, string | null>>()

export function getNodePicturePaintKey(r: SkiaRenderer, nodeId: string): string | null {
  return nodePicturePaintKeys.get(r)?.get(nodeId) ?? null
}

export function setNodePicturePaintKey(r: SkiaRenderer, nodeId: string, key: string | null): void {
  if (key === null) {
    nodePicturePaintKeys.get(r)?.delete(nodeId)
    return
  }
  let keys = nodePicturePaintKeys.get(r)
  if (!keys) {
    keys = new Map()
    nodePicturePaintKeys.set(r, keys)
  }
  keys.set(nodeId, key)
}

export function deleteNodePicturePaintKey(r: SkiaRenderer, nodeId: string): void {
  nodePicturePaintKeys.get(r)?.delete(nodeId)
}

export function clearNodePicturePaintKeys(r: SkiaRenderer): void {
  nodePicturePaintKeys.delete(r)
}

export function invalidateAllPictures(r: SkiaRenderer, { keepShapedText = false } = {}): void {
  if (keepShapedText) r.textPreparationCache.releaseLayers()
  else r.textPreparationCache.clear()
  invalidateScenePicture(r)
  r.tiledScene.invalidateStructure()
  for (const pic of r.nodePictureCache.values()) pic?.delete()
  r.nodePictureCache.clear()
  r.nodePictureCacheGenerations.clear()
  clearNodePicturePaintKeys(r)
  r.effectRasterCache.clear()
  clearSubtreePictureCache(r)
}

export function invalidateNodePicture(
  r: SkiaRenderer,
  nodeId: string,
  changedKeys?: readonly (keyof SceneNode)[]
): void {
  r.textPreparationCache.deleteNode(nodeId, {
    keepShaping: changedKeys !== undefined && !changesShaping(changedKeys)
  })
  r.effectRasterCache.delete(nodeId)
  const pic = r.nodePictureCache.get(nodeId)
  if (pic) {
    pic.delete()
    r.nodePictureCache.delete(nodeId)
    r.nodePictureCacheGenerations.delete(nodeId)
  }
  deleteNodePicturePaintKey(r, nodeId)
  const subtree = r.subtreePictureCache.get(nodeId)
  if (subtree) {
    subtree.picture.delete()
    r.subtreePictureCache.delete(nodeId)
  }
}

export function flashNode(r: SkiaRenderer, nodeId: string): void {
  r._flashes.push({ nodeId, startTime: performance.now() })
}

export function aiMarkActive(r: SkiaRenderer, nodeIds: string[]): void {
  for (const id of nodeIds) r._aiActiveNodes.add(id)
}

export function aiMarkDone(r: SkiaRenderer, nodeIds: string[]): void {
  const now = performance.now()
  for (const id of nodeIds) {
    if (r._aiActiveNodes.delete(id)) {
      r._aiDoneFlashes.push({ nodeId: id, startTime: now })
    }
  }
}

export function aiFlashDone(r: SkiaRenderer, nodeIds: string[]): void {
  const now = performance.now()
  for (const id of nodeIds) {
    r._aiDoneFlashes.push({ nodeId: id, startTime: now })
  }
}

export function aiEnter(r: SkiaRenderer, nodeIds: string[]): void {
  const now = performance.now()
  const entering = new Set(nodeIds)
  // A layer added again before it finished tracing starts over rather than tracing twice.
  r._aiEntrances = r._aiEntrances.filter((entrance) => !entering.has(entrance.nodeId))
  const delays = entranceDelays(nodeIds.length)
  nodeIds.forEach((nodeId, index) => {
    r._aiEntrances.push({ nodeId, startTime: now + (delays[index] ?? 0) })
  })
}

export function aiClearAll(r: SkiaRenderer): void {
  r._aiActiveNodes.clear()
  r._aiDoneFlashes = []
  r._aiEntrances = []
}

export function hasActiveFlashes(r: SkiaRenderer): boolean {
  return (
    r._flashes.length > 0 ||
    r._aiActiveNodes.size > 0 ||
    r._aiDoneFlashes.length > 0 ||
    r._aiEntrances.length > 0
  )
}
