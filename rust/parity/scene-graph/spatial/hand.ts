/**
 * Hand-written S2 driver scripts: each spatial operation's ordinary paths and its error paths.
 * A fresh graph holds the document root "0:1" and its first page "0:2"; new ids count on from
 * "0:3".
 */

const PAGE = '0:2'
const NAN = { $num: 'NaN' }
const INF = { $num: 'Infinity' }
const NEG_ZERO = { $num: '-0' }
const UNDEF = { $undefined: true }

/** `commandsBlob` bytes for a path: `[command, ...points]` per entry, points as float32 pairs. */
export function blob(commands: Array<[number, ...number[]]>): { $bytes: number[] } {
  const bytes: number[] = []
  for (const [command, ...points] of commands) {
    bytes.push(command)
    for (const value of points) {
      const view = new DataView(new ArrayBuffer(4))
      view.setFloat32(0, value, true)
      for (let i = 0; i < 4; i++) bytes.push(view.getUint8(i))
    }
  }
  return { $bytes: bytes }
}

const solid = (a: number) => ({ type: 'SOLID', color: { r: 1, g: 0, b: 0, a }, opacity: 1, visible: true })
const create = (type: string, parent: string, overrides: Record<string, unknown> = {}) => ({
  op: 'createNode',
  type,
  parent,
  overrides
})

/** A frame "0:3" with a rectangle "0:4", a rotated ellipse "0:5" and a group "0:6" holding "0:7". */
const BASE = [
  create('FRAME', PAGE, { x: 10, y: 20, width: 200, height: 150, fills: [solid(1)] }),
  create('RECTANGLE', '0:3', { x: 10, y: 10, width: 40, height: 30 }),
  create('ELLIPSE', '0:3', { x: 100, y: 40, width: 60, height: 40, rotation: 30 }),
  create('GROUP', '0:3', { x: 20, y: 80, width: 50, height: 50 }),
  create('RECTANGLE', '0:6', { x: 0, y: 0, width: 30, height: 30 })
]

const ALL_QUERIES = (px: number, py: number) => [
  { op: 'hitTest', px, py },
  { op: 'hitTestDeep', px, py },
  { op: 'hitTestDeep', px, py, pad: 6 },
  { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: [] },
  { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: ['0:4'] },
  { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: ['0:7', '0:3'], pad: 2, locked: true },
  { op: 'hitTestOpenContainer', px, py, scopeId: PAGE },
  { op: 'hitTestDropTarget', px, py, excludeIds: [] },
  { op: 'hitTestDropTarget', px, py, excludeIds: ['0:3'], scopeId: PAGE, componentSetIds: [] }
]

export interface HandScript {
  name: string
  ops: unknown[]
}

export const HAND_SCRIPTS: HandScript[] = [
  {
    name: 'every query on a small tree',
    ops: [
      ...BASE,
      ...ALL_QUERIES(35, 45),
      ...ALL_QUERIES(140, 80),
      ...ALL_QUERIES(45, 115),
      ...ALL_QUERIES(500, 500),
      { op: 'isOpenContainer', nodeId: '0:3' },
      { op: 'isOpenContainer', nodeId: '0:6' },
      { op: 'isOpenContainer', nodeId: 'missing' },
      { op: 'isPointInNode', nodeId: '0:5', px: 130, py: 80 },
      { op: 'isPointInNode', nodeId: 'missing', px: 0, py: 0 },
      { op: 'hitTestDeepInRect', rect: { x: 0, y: 0, width: 100, height: 100 }, scopeId: PAGE },
      { op: 'hitTestDeepInRect', rect: { x: 0, y: 0, width: 300, height: 300 }, scopeId: '0:3' },
      { op: 'hitTestDeepInRect', rect: { x: 0, y: 0, width: 1, height: 1 }, scopeId: 'missing' },
      { op: 'clippingMasks', childIds: ['0:4', '0:5', '0:6'] },
      { op: 'showsPaint', id: '0:3' },
      { op: 'showsPaint', id: '0:4' },
      { op: 'drawnChildIds', id: '0:3' },
      { op: 'getWorldMatrix', id: '0:5' },
      { op: 'getAxisAlignedWorldBounds', id: '0:5' },
      { op: 'getAxisAlignedBoundsAt', id: '0:5', world: [1, 0, 5, 0, 1, 5, 0, 0, 1] },
      { op: 'getParentWorldMatrix', parent: '0:3' },
      { op: 'getParentWorldMatrix', parent: '0:1' },
      { op: 'getParentWorldMatrix' },
      { op: 'getAxisAlignedBoundsInParent', ids: ['0:4', '0:5'], parentId: '0:3' },
      { op: 'getAxisAlignedBoundsInParent', ids: [], parentId: 'missing' },
      { op: 'coordinate.getAbsolutePosition', id: '0:7' },
      { op: 'getAbsoluteRotation', id: '0:5' },
      { op: 'getAbsolutePositionFull', id: '0:5' },
      { op: 'getNodeRotationOrigin', id: '0:5' },
      { op: 'getNodeLocalMatrix', id: '0:5' },
      { op: 'getNodeLocalMatrix', id: '0:5', position: { x: 0, y: 0 } },
      { op: 'getNodeWorldBounds', id: '0:5' },
      { op: 'getWorldHandles', id: '0:5' },
      { op: 'getWorldHandles', id: '0:5', localRect: { x: 5, y: 5, width: 10, height: 10 } },
      { op: 'localTransformFromWorld', id: '0:5', world: [0, -1, 50, 1, 0, 20, 0, 0, 1], parentWorld: [1, 0, 10, 0, 1, 20, 0, 0, 1] },
      { op: 'localTransformFromWorld', id: '0:5', world: [1, 0, 0, 0, 1, 0, 0, 0, 1], parentWorld: [0, 0, 0, 0, 0, 0, 0, 0, 0] },
      { op: 'getParentToContainerMatrix', id: '0:7' },
      { op: 'computeBounds', rects: [] },
      { op: 'computeBounds', rects: [{ x: 1, y: 2, width: 3, height: 4 }, { x: -1, y: NAN, width: 1, height: 1 }] },
      { op: 'computeAbsoluteBounds', ids: ['0:4', '0:5', '0:7'] },
      { op: 'computeAbsoluteBounds', ids: [] },
      { op: 'computeSnap', movingIds: ['0:4'], movingBounds: { x: 18, y: 32, width: 40, height: 30 }, ids: ['0:3', '0:4', '0:5', '0:7'] },
      { op: 'computeSnap', movingIds: [], movingBounds: { x: 0, y: 0, width: 10, height: 10 }, ids: ['0:4'], threshold: 100 },
      { op: 'computeSnap', movingIds: ['0:4'], movingBounds: { x: 0, y: 0, width: 10, height: 10 }, ids: ['0:4'] },
      { op: 'computeSelectionBounds', ids: [] },
      { op: 'computeSelectionBounds', ids: ['0:4', '0:5'] },
      { op: 'spacingTargets', movingIds: ['0:4'], ids: ['0:3', '0:4', '0:5', '0:7'] },
      { op: 'groupBounds', childIds: ['0:7'], parentId: '0:3', origin: { x: 1, y: 2 } },
      { op: 'groupBounds', childIds: [], parentId: '0:3', origin: { x: 1, y: 2 } },
      { op: 'fitEnclosingGroups', parentIds: ['0:6'], then: ['undo', 'redo', 'undo'] },
      { op: 'fitEnclosingGroups', parentIds: ['0:6'] },
      { op: 'fitEnclosingGroups', parentIds: ['0:6'] },
      { op: 'groupFitCount' },
      { op: 'resetGroupFitCount' },
      { op: 'groupFitCount' }
    ]
  },
  {
    name: 'error paths',
    ops: [
      ...BASE,
      { op: 'hitTest' },
      { op: 'hitTest', px: 1 },
      { op: 'hitTest', px: 1, py: 2, scopeId: 3 },
      { op: 'hitTestDeep', px: 1, py: 2, pad: 'x' },
      { op: 'hitTestSelectable', px: 1, py: 2 },
      { op: 'hitTestSelectable', px: 1, py: 2, scopeId: PAGE, selectedIds: [1] },
      { op: 'hitTestSelectable', px: 1, py: 2, scopeId: PAGE, locked: 1 },
      { op: 'hitTestOpenContainer', px: 1, py: 2 },
      { op: 'isOpenContainer' },
      { op: 'isPointInNode', nodeId: '0:3' },
      { op: 'hitTestDropTarget', px: 1, py: 2 },
      { op: 'hitTestDropTarget', px: 1, py: 2, excludeIds: 'x' },
      { op: 'hitTestDropTarget', componentSetIds: [3] },
      { op: 'hitTestDeepInRect', rect: [1, 2], scopeId: PAGE },
      { op: 'hitTestDeepInRect', rect: { x: 1, y: 2, width: 3 }, scopeId: PAGE },
      { op: 'hitTestDeepInRect', rect: { x: 1, y: 2, width: 3, height: 4 } },
      { op: 'clippingMasks', childIds: 'x' },
      { op: 'isPointMaskedOut', masks: ['missing'], px: 1, py: 2 },
      { op: 'isPointMaskedOut', px: 1 },
      { op: 'showsPaint' },
      { op: 'showsPaint', id: 'missing' },
      { op: 'drawnChildIds', id: 'missing' },
      { op: 'getWorldMatrix', id: 'missing' },
      { op: 'getAxisAlignedBoundsAt', id: '0:3' },
      { op: 'getAxisAlignedBoundsAt', id: '0:3', world: [1, 2, 3] },
      { op: 'getAxisAlignedBoundsAt', id: '0:3', world: [1, 0, 0, 0, 1, 0, 0, 0, 'x'] },
      { op: 'getAxisAlignedBoundsAt', id: 'missing', world: 1 },
      { op: 'getParentWorldMatrix', parent: 1 },
      { op: 'getAxisAlignedBoundsInParent', ids: ['missing'], parentId: '0:3' },
      { op: 'getAxisAlignedBoundsInParent', ids: ['0:4'] },
      { op: 'getNodeLocalMatrix', id: '0:4', position: 1 },
      { op: 'getNodeLocalMatrix', id: '0:4', position: { x: 1 } },
      { op: 'getWorldHandles', id: '0:4', localRect: null },
      { op: 'localTransformFromWorld', id: '0:4', world: [1, 0, 0, 0, 1, 0, 0, 0, 1] },
      { op: 'computeBounds' },
      { op: 'computeBounds', rects: [1] },
      { op: 'computeAbsoluteBounds', ids: [1] },
      { op: 'polygonVertices', id: 'missing' },
      { op: 'computeSnap', movingIds: [], ids: [] },
      { op: 'computeSnap', movingIds: [], movingBounds: { x: 0, y: 0, width: 1, height: 1 }, ids: [], threshold: 'x' },
      { op: 'spacingTargets', movingIds: 1 },
      { op: 'groupBounds', childIds: [], parentId: '0:3' },
      { op: 'fitEnclosingGroups', parentIds: ['0:6'], then: ['sideways'] },
      { op: 'fitEnclosingGroups', parentIds: 'x' },
      { op: 'groupFitCount' }
    ]
  },
  {
    name: 'a polygon with too many points',
    ops: [
      create('POLYGON', PAGE, { width: 10, height: 10, pointCount: 20000 }),
      { op: 'polygonVertices', id: '0:3' },
      { op: 'hitTest', px: 1, py: 1 },
      { op: 'hitTestDeep', px: 1, py: 1 },
      { op: 'hitTestSelectable', px: 1, py: 1, scopeId: PAGE },
      { op: 'hitTestOpenContainer', px: 1, py: 1, scopeId: PAGE },
      { op: 'isPointMaskedOut', px: 1, py: 1 },
      { op: 'isPointInNode', nodeId: '0:3', px: 1, py: 1 },
      { op: 'updateNode', id: '0:3', changes: { pointCount: INF } },
      { op: 'hitTest', px: 1, py: 1 },
      { op: 'updateNode', id: '0:3', changes: { pointCount: NAN } },
      { op: 'polygonVertices', id: '0:3' },
      { op: 'updateNode', id: '0:3', changes: { pointCount: 5.7, type: 'STAR', starInnerRadius: 0.4 } },
      { op: 'polygonVertices', id: '0:3' }
    ]
  },
  {
    name: 'masks, corners, polygons and vector outlines',
    ops: [
      create('FRAME', PAGE, { width: 300, height: 300 }),
      create('ELLIPSE', '0:3', { x: 0, y: 0, width: 100, height: 100, isMask: true }),
      create('RECTANGLE', '0:3', { x: 0, y: 0, width: 100, height: 100 }),
      create('RECTANGLE', '0:3', { x: 150, y: 0, width: 100, height: 100, isMask: true, cornerRadius: 40 }),
      create('RECTANGLE', '0:3', { x: 150, y: 0, width: 100, height: 100, isMask: true, independentCorners: true, topLeftRadius: 80, topRightRadius: 80, bottomRightRadius: 0, bottomLeftRadius: -5 }),
      create('RECTANGLE', '0:3', { x: 150, y: 0, width: 100, height: 100 }),
      create('STAR', '0:3', { x: 0, y: 150, width: 100, height: 100, isMask: true, pointCount: 5, starInnerRadius: 0.4 }),
      create('RECTANGLE', '0:3', { x: 0, y: 150, width: 100, height: 100 }),
      create('VECTOR', '0:3', {
        x: 150,
        y: 150,
        width: 100,
        height: 100,
        isMask: true,
        fillGeometry: [
          { commandsBlob: blob([[1, 0, 0], [2, 100, 0], [3, 100, 100, 0, 100], [4, 10, 90, 5, 50, 0, 0], [0], [1, 40, 40], [2, 60, 40], [2, 60, 60]]), windingRule: 'NONZERO' },
          { commandsBlob: blob([[2, 1, 1], [9]]), windingRule: 'EVENODD' }
        ]
      }),
      create('RECTANGLE', '0:3', { x: 150, y: 150, width: 100, height: 100 }),
      create('POLYGON', '0:3', { x: 0, y: 0, width: 0, height: 50, isMask: true, visible: false }),
      ...[
        [50, 50], [5, 5], [95, 95], [160, 5], [245, 95], [155, 50], [50, 160], [50, 200], [5, 155],
        [200, 200], [155, 245], [245, 160], [50, 245], [149, 1]
      ].flatMap(([px, py]) => [
        { op: 'hitTestDeep', px, py },
        { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: ['0:3'] }
      ]),
      { op: 'clippingMasks', childIds: ['0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11', '0:12', '0:13', 'missing'] },
      { op: 'isPointMaskedOut', masks: ['0:4', '0:6'], px: 50, py: 50 },
      { op: 'isPointMaskedOut', masks: [], px: 50, py: 50 },
      { op: 'isPointMaskedOut', masks: ['0:9'], px: 52, py: 230 },
      { op: 'polygonVertices', id: '0:9' },
      { op: 'hitTestDeepInRect', rect: { x: 40, y: 40, width: 20, height: 20 }, scopeId: PAGE },
      { op: 'hitTestDeepInRect', rect: { x: 140, y: 140, width: 300, height: 300 }, scopeId: PAGE },
      { op: 'updateNode', id: '0:3', changes: { clipsContent: true, rotation: 10 } },
      { op: 'hitTestDeep', px: 50, py: 50 },
      { op: 'hitTestDeepInRect', rect: { x: -100, y: -100, width: 150, height: 150 }, scopeId: PAGE }
    ]
  },
  {
    name: 'connectors, locked, hidden and opaque containers',
    ops: [
      create('CONNECTOR', PAGE, { x: 0, y: 0, width: 100, height: 100 }),
      create('VECTOR', '0:3', {
        width: 100,
        height: 100,
        strokeWeight: 2,
        vectorNetwork: {
          vertices: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }],
          segments: [
            { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
            { start: 1, end: 2, tangentStart: { x: 30, y: 0 }, tangentEnd: { x: 0, y: -30 } }
          ],
          regions: []
        }
      }),
      create('FRAME', '0:3'),
      create('TEXT', '0:3'),
      create('COMPONENT', PAGE, { x: 200, y: 0, width: 100, height: 100 }),
      create('RECTANGLE', '0:7', { x: 10, y: 10, width: 20, height: 20 }),
      create('INSTANCE', PAGE, { x: 400, y: 0, width: 100, height: 100 }),
      create('RECTANGLE', PAGE, { x: 600, y: 0, width: 100, height: 100, locked: true }),
      create('RECTANGLE', PAGE, { x: 600, y: 0, width: 50, height: 50, visible: false }),
      create('SECTION', PAGE, { x: 0, y: 200, width: 300, height: 300 }),
      create('FRAME', '0:12', { x: 10, y: 10, width: 100, height: 100, layoutMode: 'HORIZONTAL' }),
      create('RECTANGLE', '0:13', { x: 10, y: 10, width: 10, height: 10 }),
      create('FRAME', '0:12', { x: 150, y: 10, width: 100, height: 100 }),
      create('COMPONENT_SET', PAGE, { x: 800, y: 0, width: 100, height: 100 }),
      create('SLICE', PAGE, { x: 900, y: 0, width: 50, height: 50 }),
      create('LINE', PAGE, { x: 0, y: 600, width: 100, height: 0, rotation: 45 }),
      ...[
        [50, 1], [99, 50], [120, 60], [50, 50], [215, 15], [250, 50], [450, 50], [610, 10], [625, 25],
        [25, 225], [65, 255], [60, 250], [5, 205], [200, 250], [850, 50], [920, 20], [30, 630], [30, 602]
      ].flatMap(([px, py]) => [
        { op: 'hitTest', px, py },
        { op: 'hitTestDeep', px, py, pad: 3 },
        { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: [] },
        { op: 'hitTestSelectable', px, py, scopeId: PAGE, selectedIds: ['0:13'], locked: true },
        { op: 'hitTestOpenContainer', px, py, scopeId: PAGE },
        { op: 'hitTestDropTarget', px, py, excludeIds: [] },
        { op: 'hitTestDropTarget', px, py, excludeIds: [], componentSetIds: ['0:16'] }
      ]),
      { op: 'isOpenContainer', nodeId: '0:12' },
      { op: 'isOpenContainer', nodeId: '0:16' },
      { op: 'isOpenContainer', nodeId: '0:13' },
      { op: 'hitTestDeepInRect', rect: { x: 0, y: 0, width: 1000, height: 1000 }, scopeId: PAGE },
      { op: 'updateNode', id: '0:4', changes: { vectorNetwork: { vertices: [{ x: 0, y: 0 }], segments: [{ start: 0, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }], regions: [] } } },
      { op: 'hitTest', px: 50, py: 1 },
      { op: 'updateNode', id: '0:4', changes: { vectorNetwork: { vertices: [{ x: 0, y: 0 }, { x: 5, y: 5 }], segments: [{ start: 0.5, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }], regions: [] } } },
      { op: 'hitTest', px: 50, py: 1 },
      { op: 'updateNode', id: '0:4', changes: { vectorNetwork: null } },
      { op: 'hitTest', px: 50, py: 1 }
    ]
  },
  {
    name: 'odd numbers and the position cache',
    ops: [
      create('FRAME', PAGE, { x: NAN, y: 0, width: 100, height: 100 }),
      create('RECTANGLE', PAGE, { x: 0, y: 0, width: UNDEF, height: 0, rotation: UNDEF }),
      create('RECTANGLE', PAGE, { x: NEG_ZERO, y: 0, width: 10, height: 10, flipX: true, flipY: true }),
      create('LINE', PAGE, { x: 5, y: 5, width: 50, height: 0, rotation: NAN }),
      { op: 'hitTest', px: 2, py: 0 },
      { op: 'hitTestDeep', px: 5, py: 5, pad: NAN },
      { op: 'hitTestDeep', px: INF, py: 5 },
      { op: 'getAbsolutePositionFull', id: '0:3' },
      { op: 'getAbsolutePositionFull', id: '0:4' },
      { op: 'getWorldHandles', id: '0:4' },
      { op: 'getNodeRotationOrigin', id: '0:6' },
      { op: 'getAbsoluteRotation', id: '0:5' },
      { op: 'getAbsoluteRotation', id: '0:6' },
      { op: 'getAbsolutePosition', id: '0:5' },
      { op: 'deleteNode', id: '0:5' },
      { op: 'createNode', type: 'RECTANGLE', parent: PAGE, overrides: { x: 0, y: 0, width: 10, height: 10 } },
      { op: 'hitTestDeep', px: 5, py: 5 },
      { op: 'computeSnap', movingIds: [], movingBounds: { x: NAN, y: 0, width: 10, height: 10 }, ids: ['0:3', '0:4', '0:6'] },
      { op: 'spacingTargets', movingIds: [], ids: ['0:3', '0:4', '0:6', '0:7'] },
      { op: 'computeSelectionBounds', ids: ['0:3', '0:4'] },
      { op: 'polygonVertices', id: '0:4' }
    ]
  },
  {
    name: 'group fits: empty groups, booleans, connectors and rotated groups',
    ops: [
      create('FRAME', PAGE, { width: 500, height: 500 }),
      create('GROUP', '0:3', { x: 10, y: 10, width: 100, height: 100 }),
      create('GROUP', '0:4', { x: 0, y: 0, width: 50, height: 50 }),
      create('RECTANGLE', '0:5', { x: 5, y: 5, width: 20, height: 20 }),
      create('RECTANGLE', '0:5', { x: 30, y: 30, width: 20, height: 20, isMask: true }),
      create('RECTANGLE', '0:5', { x: 100, y: 100, width: 20, height: 20 }),
      create('CONNECTOR', '0:4', { x: 60, y: 60, width: 10, height: 10, connectorStart: { nodeId: null, position: { x: 1, y: 2 }, magnet: 'NONE' }, connectorEnd: { nodeId: '0:6', position: { x: 0, y: 0 }, magnet: 'AUTO' } }),
      create('GROUP', '0:3', { x: 200, y: 200, width: 10, height: 10 }),
      create('BOOLEAN_OPERATION', '0:3', { x: 300, y: 300, width: 10, height: 10 }),
      create('GROUP', '0:3', { x: 400, y: 400, width: 10, height: 10, rotation: 45 }),
      create('RECTANGLE', '0:12', { x: 0, y: 0, width: 5, height: 5 }),
      create('RECTANGLE', '0:11', { x: 1, y: 1, width: 5, height: 5, visible: false }),
      { op: 'groupBounds', childIds: ['0:6', '0:7', '0:8'], parentId: '0:4', origin: { x: 0, y: 0 } },
      { op: 'groupBounds', childIds: ['0:14'], parentId: '0:3', origin: { x: 7, y: 8 } },
      { op: 'fitEnclosingGroups', parentIds: ['0:5', '0:10', '0:11', '0:12', '0:13', 'missing', '0:3'], then: ['undo'] },
      { op: 'fitEnclosingGroups', parentIds: ['0:5', '0:10', '0:11', '0:12'], then: ['undo', 'redo'] },
      { op: 'groupFitCount' },
      { op: 'deleteNode', id: '0:6' },
      { op: 'deleteNode', id: '0:7' },
      { op: 'deleteNode', id: '0:8' },
      { op: 'fitEnclosingGroups', parentIds: ['0:5'], then: ['undo', 'redo', 'undo'] },
      { op: 'fitEnclosingGroups', parentIds: ['0:5'] },
      { op: 'groupFitCount' }
    ]
  }
]
