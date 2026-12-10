/**
 * Hand-written and generated S7b driver scripts (`history.ts`):
 * - `CHECKPOINT_SCRIPTS`: every branch and thrown error of `packages/scene-graph/src/checkpoint.ts`
 * - `TRANSFER_SCRIPTS`: every branch and thrown error of `packages/scene-graph/src/transfer/`
 * - `COLLECT_MUTATION_SCRIPTS`: every branch of `collectSceneMutation` (`mutation-impact.ts:70`)
 * - `generateS7bScripts` / `generateCollectScripts`: fixed-seed generators interleaving
 *   checkpoints, transfer, and `collectSceneMutation` with S1-S7 ops.
 */
import { prng } from '../core/generate.ts'

type Op = Record<string, unknown>

const create = (overrides: Op = {}): Op => ({
  op: 'createNode',
  type: 'FRAME',
  parent: '0:2',
  ...overrides
})
const end = (nodeId: string) => ({ nodeId, magnet: 'AUTO', position: { x: 0, y: 0 } })

// -----------------------------------------------------------------------------------------------
// Checkpoints (packages/scene-graph/src/checkpoint.ts)
// -----------------------------------------------------------------------------------------------

export const CHECKPOINT_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  {
    name: 'checkpoint graph: property-only ok, snapshot, full restore',
    ops: [
      create({ overrides: { name: 'Frame' } }),
      { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'Label', text: 'Hi' } },
      { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { name: 'Other' } },
      {
        op: 'createNode',
        type: 'CONNECTOR',
        parent: '0:2',
        overrides: { connectorStart: end('0:3'), connectorEnd: end('0:5') }
      },
      { op: 'createCollection', name: 'Theme' },
      { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: '0:7', value: 8 },
      { op: 'setImage', hash: 'img1', bytes: [1, 2, 3] },
      { op: 'setEnabledLibrary', id: 'lib1', value: 'v1' },
      {
        op: 'setDocumentMeta',
        documentKind: 'design',
        documentColorSpace: 'srgb',
        figKiwiVersion: 15,
        figSchemaDeflated: [9, 8]
      },
      { op: 'checkpointCapture', name: 'g', kind: 'graph' },
      { op: 'checkpointSnapshot', name: 'g' },
      { op: 'updateNode', id: '0:4', changes: { text: 'Updated', x: 42 } },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'deleteNode', id: '0:6' },
      { op: 'deleteNode', id: '0:4' },
      create({ overrides: { name: 'Extra' } }),
      { op: 'reparentNode', id: '0:5', parent: '0:3' },
      { op: 'setImage', hash: 'img2', bytes: [4, 5] },
      { op: 'deleteImage', hash: 'img1' },
      { op: 'deleteEnabledLibrary', id: 'lib1' },
      {
        op: 'setDocumentMeta',
        documentKind: 'board',
        documentColorSpace: 'display-p3',
        figKiwiVersion: 99,
        figSchemaDeflated: [1]
      },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'getDocumentMeta' },
      { op: 'getImages' },
      { op: 'getAbsolutePosition', id: '0:4' }
    ]
  },
  {
    name: 'checkpoint graph: error paths (nodes, hierarchy, variables, metadata)',
    ops: [
      create({ overrides: { name: 'A' } }),
      create({ overrides: { name: 'B' } }),
      { op: 'createCollection', name: 'C' },
      { op: 'createVariable', name: 'v', type: 'FLOAT', collectionId: '0:5', value: 1 },
      { op: 'setImage', hash: 'h1', bytes: [1, 2] },
      { op: 'checkpointCapture', name: 'g', kind: 'graph' },
      // checkpoint.ts:89 — node created
      create({ overrides: { name: 'C' } }),
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      // checkpoint.ts:89 — variable created
      { op: 'createVariable', name: 'v2', type: 'FLOAT', collectionId: '0:5', value: 2 },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      // checkpoint.ts:108 — hierarchy / identity errors
      { op: 'replaceNodeObject', id: '0:3' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateNodeDirect', id: '0:3', field: 'type', value: 'RECTANGLE' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateNodeDirect', id: '0:3', field: 'parentId', value: '0:4' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateNodeDirect', id: '0:3', field: 'componentId', value: '0:4' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateNodeDirect', id: '0:3', field: 'id', value: '9:9' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'reparentNode', id: '0:4', parent: '0:3' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      // checkpoint.ts:40 — variable identity errors (0:5 is collection, 0:6 is default mode, 0:7 is variable)
      { op: 'replaceVariableObject', id: '0:7' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateVariableDirect', id: '0:7', field: 'collectionId', value: 'other' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateVariableDirect', id: '0:7', field: 'type', value: 'STRING' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'mutateVariableDirect', id: '0:7', field: 'id', value: 'other-id' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      // checkpoint.ts:58 — document metadata / collections / assets
      { op: 'setDocumentMeta', documentKind: 'board' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'setDocumentMeta', documentColorSpace: 'display-p3' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'setDocumentMeta', figKiwiVersion: 42 },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'setDocumentMeta', figSchemaDeflated: [7, 7] },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'setDocumentMeta', rootId: '9:0' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      // Replacing image with SAME bytes still has a new Uint8Array identity!
      { op: 'setImage', hash: 'h1', bytes: [1, 2] },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'setEnabledLibrary', id: 'lib', value: 'x' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' },
      { op: 'addMode', collectionId: '0:5', modeId: 'm-dark', name: 'Dark' },
      { op: 'checkpointAssertPropertiesOnly', name: 'g' },
      { op: 'checkpointRestore', name: 'g' }
    ]
  },
  {
    name: 'checkpoint edit: changedNodes, direct write, release, assert, restore',
    ops: [
      create({ overrides: { name: 'Frame' } }),
      { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'Label', text: 'Hi' } },
      { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { name: 'Other' } },
      {
        op: 'createNode',
        type: 'CONNECTOR',
        parent: '0:2',
        overrides: { connectorStart: end('0:3'), connectorEnd: end('0:5') }
      },
      { op: 'checkpointCapture', name: 'e', kind: 'edit' },
      { op: 'checkpointSnapshot', name: 'e' },
      // Announced change + direct in-place mutation without willChangeNode
      { op: 'updateNode', id: '0:4', changes: { text: 'Changed' } },
      { op: 'mutateNodeDirect', id: '0:5', field: 'opacity', value: 0.5 },
      { op: 'checkpointChangedNodes', name: 'e' },
      { op: 'checkpointAssertPropertiesOnly', name: 'e' },
      // Release stops observing willChangeNode, but diffs still catch mutations
      { op: 'checkpointRelease', name: 'e' },
      { op: 'updateNode', id: '0:3', changes: { name: 'Frame' } }, // no-op after release -> not changed
      { op: 'checkpointChangedNodes', name: 'e' },
      { op: 'updateNode', id: '0:3', changes: { x: 99 } },
      { op: 'checkpointChangedNodes', name: 'e' },
      // Hierarchy / identity failures on edit checkpoint
      { op: 'replaceNodeObject', id: '0:5' },
      { op: 'checkpointAssertPropertiesOnly', name: 'e' }, // checkpoint.ts:280
      { op: 'checkpointRestore', name: 'e' },
      // A second checkpoint puts back deletes and a reparent. Restoring `e` again is outside the
      // contract: its restored layers share their child lists with its reference copies.
      { op: 'checkpointCapture', name: 'f', kind: 'edit' },
      { op: 'deleteNode', id: '0:6' },
      { op: 'reparentNode', id: '0:5', parent: '0:3' },
      { op: 'deleteNode', id: '0:4' },
      { op: 'checkpointRestore', name: 'f' },
      { op: 'getNode', id: '0:4' },
      { op: 'getNode', id: '0:5' }
    ]
  },
  {
    name: 'checkpoint argument errors',
    ops: [
      { op: 'checkpointCapture', name: 'a', kind: 'bogus' },
      { op: 'checkpointCapture', name: 'a', kind: 'graph' },
      { op: 'checkpointCapture', name: 'a', kind: 'graph' },
      { op: 'checkpointChangedNodes', name: 'a' },
      { op: 'checkpointRelease', name: 'a' },
      { op: 'checkpointRestore', name: 'nope' },
      { op: 'checkpointAssertPropertiesOnly', name: 'nope' }
    ]
  }
]

// -----------------------------------------------------------------------------------------------
// Transfer (packages/scene-graph/src/transfer/)
// -----------------------------------------------------------------------------------------------

export const TRANSFER_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  {
    name: 'transfer full round-trip: styles, variables, expressions, instances, reactions, connectors, images',
    ops: [
      // Pre-populate target with a colliding style ID, a shared image, and a colliding namespace ID
      {
        op: 'createNode',
        type: 'RECTANGLE',
        parent: '0:2',
        overrides: { name: 'ExistingStyle', sharedStyleType: 'FILL', internalOnly: true }
      },
      { op: 'mutateNodeDirect', id: '0:3', field: 'sourceId', value: 'style:collide' },
      { op: 'setImage', hash: 'shared-img', bytes: [1, 2] },
      {
        op: 'transferSourceCreate',
        name: 'src',
        ops: [
          // Internal dependency page (0:3) with two styles: colliding (0:4) and non-colliding (0:5)
          { op: 'addPage', name: 'Styles' },
          { op: 'updateNode', id: '0:3', changes: { internalOnly: true } },
          {
            op: 'createNode',
            type: 'RECTANGLE',
            parent: '0:3',
            overrides: { name: 'IncomingCollide', sharedStyleType: 'FILL', internalOnly: true }
          },
          { op: 'mutateNodeDirect', id: '0:4', field: 'sourceId', value: 'style:collide' },
          {
            op: 'createNode',
            type: 'RECTANGLE',
            parent: '0:3',
            overrides: { name: 'IncomingFresh', sharedStyleType: 'TEXT', internalOnly: true }
          },
          { op: 'mutateNodeDirect', id: '0:5', field: 'sourceId', value: 'style:fresh' },
          // Variables & collection with 2 modes + alias + COMPOSE_COLOR + FORMULA + UNSUPPORTED + deleted var
          { op: 'createCollection', name: 'Tokens' }, // 0:6, default mode 0:7
          { op: 'addMode', collectionId: '0:6', modeId: 'm-dark', name: 'Dark' },
          {
            op: 'createVariable',
            name: 'base',
            type: 'COLOR',
            collectionId: '0:6',
            value: { r: 1, g: 0, b: 0, a: 1 }
          }, // 0:8
          { op: 'createVariable', name: 'alpha', type: 'FLOAT', collectionId: '0:6', value: 50 }, // 0:9
          {
            op: 'createVariable',
            name: 'alias',
            type: 'COLOR',
            collectionId: '0:6',
            value: { aliasId: '0:8' }
          }, // 0:10
          {
            op: 'createVariable',
            name: 'composed',
            type: 'COLOR',
            collectionId: '0:6',
            value: { expression: 'COMPOSE_COLOR', color: { aliasId: '0:8' }, opacity: { aliasId: '0:9' } }
          }, // 0:11
          {
            op: 'createVariable',
            name: 'calc',
            type: 'FLOAT',
            collectionId: '0:6',
            value: {
              expression: 'FORMULA',
              type: 'FLOAT',
              value: { operator: 'ADD', operands: [{ aliasId: '0:9' }, 5] }
            }
          }, // 0:12
          {
            op: 'createVariable',
            name: 'unsup',
            type: 'FLOAT',
            collectionId: '0:6',
            value: {
              expression: 'UNSUPPORTED',
              function: 'UNKNOWN',
              value: {},
              references: ['0:9', null],
              modes: ['0:7', 'outside-mode']
            }
          }, // 0:13
          { op: 'createVariable', name: 'gone', type: 'FLOAT', collectionId: '0:6', value: 3 }, // 0:14
          { op: 'removeVariable', id: '0:14' },
          { op: 'setActiveMode', collectionId: '0:6', modeId: 'm-dark' },
          // Root container (0:15) with component (0:16), swap target (0:17), instance (0:18), text (0:19), connector (0:20)
          {
            op: 'createNode',
            type: 'FRAME',
            parent: '0:2',
            overrides: {
              name: 'Root',
              fillStyleId: 'style:collide',
              boundVariables: { width: '0:9' },
              variableModes: { '0:6': 'm-dark' },
              prototypeReactions: [
                {
                  id: 'r1',
                  trigger: { type: 'ON_CLICK', delay: 0 },
                  actions: [
                    {
                      type: 'NODE',
                      navigation: 'NAVIGATE',
                      nodeId: '0:16',
                      transition: { type: 'INSTANT', duration: 0 },
                      overlayPosition: 'CENTER'
                    },
                    {
                      type: 'NODE',
                      navigation: 'NAVIGATE',
                      nodeId: 'left-behind',
                      transition: { type: 'INSTANT', duration: 0 },
                      overlayPosition: 'CENTER'
                    },
                    { type: 'BACK' }
                  ]
                }
              ]
            }
          }, // 0:15
          {
            op: 'createNode',
            type: 'COMPONENT',
            parent: '0:15',
            overrides: {
              name: 'Comp',
              componentPropertyDefinitions: [
                { id: 'p-text', name: 'Label', type: 'TEXT', defaultValue: 'Hello' },
                { id: 'p-swap', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:17' }
              ]
            }
          }, // 0:16
          { op: 'createNode', type: 'COMPONENT', parent: '0:15', overrides: { name: 'Icon' } }, // 0:17
          {
            op: 'createNode',
            type: 'INSTANCE',
            parent: '0:15',
            overrides: {
              name: 'Inst',
              componentId: '0:16',
              componentPropertyAssignments: { 'p-text': 'World', 'p-swap': '0:17' },
              componentPropertyReferences: [
                { propertyId: 'p-text', field: 'TEXT' },
                { propertyId: 'unowned-prop', field: 'VISIBLE' }
              ],
              componentPropertyValues: { Size: 'Large' },
              instanceOverrides: {
                self: {
                  $map: [
                    ['name', 'Custom'],
                    ['componentId', '0:16'],
                    ['boundVariables/width', '0:9'],
                    ['componentPropertyAssignments/p-text', 'Over'],
                    ['componentPropertyAssignments/unowned', 'DropMe']
                  ]
                },
                descendants: {
                  $map: [['0:17', { $map: [['sourceComponentId', '0:17']] }]]
                }
              }
            }
          }, // 0:18
          {
            op: 'createNode',
            type: 'TEXT',
            parent: '0:15',
            overrides: {
              name: 'Copy',
              text: 'Hello World',
              textStyleId: 'style:fresh',
              styleRuns: [
                {
                  start: 0,
                  length: 5,
                  style: {
                    boundVariables: { fontSize: '0:9' },
                    textStyleId: 'style:fresh',
                    fillStyleId: 'style:collide',
                    hyperlink: { type: 'NODE', value: '0:16' }
                  }
                },
                {
                  start: 5,
                  length: 6,
                  style: {
                    hyperlink: { type: 'NODE', value: 'left-behind' }
                  }
                }
              ]
            }
          }, // 0:19
          {
            op: 'createNode',
            type: 'CONNECTOR',
            parent: '0:15',
            overrides: {
              connectorStart: end('0:16'),
              connectorEnd: end('left-behind')
            }
          }, // 0:20
          { op: 'setImage', hash: 'shared-img', bytes: [1, 2] },
          { op: 'setImage', hash: 'new-img', bytes: [3, 4] }
        ]
      },
      // Namespace '0' collides with target's '0:0', '0:1', '0:2', '0:3' -> exercises allocate() loop!
      {
        op: 'transferPrepare',
        name: 'p1',
        source: 'src',
        rootIds: ['0:15'],
        dependencyPageIds: ['0:3'],
        parentId: '0:2',
        namespace: '0'
      },
      { op: 'transferApply', plan: 'p1' },
      // Post-placement edit + captureTransferredState + remove + re-apply captured snapshot
      { op: 'updateNode', id: '0:7', changes: { x: 120, y: 60 } },
      { op: 'transferCaptureState', name: 'snap', plan: 'p1' },
      { op: 'transferRemove', plan: 'p1' },
      { op: 'transferApply', plan: 'snap' },
      { op: 'getImages' }
    ]
  },
  {
    name: 'transfer plan errors (plan.ts:30, 49, 51, 70)',
    ops: [
      {
        op: 'transferSourceCreate',
        name: 'src',
        ops: [
          create({
            overrides: {
              name: 'A',
              componentPropertyDefinitions: [
                { id: 'dup', name: 'D1', type: 'TEXT', defaultValue: 'a' }
              ]
            }
          }), // 0:3
          {
            op: 'createNode',
            type: 'FRAME',
            parent: '0:3',
            overrides: {
              name: 'Child',
              componentPropertyDefinitions: [
                { id: 'dup', name: 'D2', type: 'BOOLEAN', defaultValue: 'true' }
              ]
            }
          } // 0:4
        ]
      },
      // plan.ts:30 — Missing transfer parent
      { op: 'transferPrepare', name: 'e1', source: 'src', rootIds: ['0:3'], parentId: 'missing' },
      // plan.ts:51 — Missing transfer source
      { op: 'transferPrepare', name: 'e2', source: 'src', rootIds: ['missing'], parentId: '0:2' },
      // plan.ts:49 — Repeated transfer node (ancestor + descendant)
      { op: 'transferPrepare', name: 'e3', source: 'src', rootIds: ['0:3', '0:4'], parentId: '0:2' },
      // plan.ts:70 — Conflicting property type
      { op: 'transferPrepare', name: 'e4', source: 'src', rootIds: ['0:3'], parentId: '0:2' }
    ]
  },
  {
    name: 'transfer variable & node direct errors (variables.ts:13, nodes.ts:67, overrides.ts:245, references.ts:7)',
    ops: [
      {
        op: 'transferSourceCreate',
        name: 'vsrc',
        ops: [
          { op: 'createCollection', name: 'C' }, // 0:3, mode 0:4
          { op: 'createVariable', name: 'v1', type: 'FLOAT', collectionId: '0:3', value: 1 }, // 0:5
          { op: 'createVariable', name: 'v2', type: 'FLOAT', collectionId: '0:3', value: 2 } // 0:6
        ]
      },
      // variables.ts:13 — Colliding variable transfer mappings
      {
        op: 'transferPrepareVariables',
        source: 'vsrc',
        variablesMap: [
          ['0:5', 'same'],
          ['0:6', 'same']
        ],
        collectionsMap: [['0:3', 'c1']],
        modesMap: [['0:4', 'm1']]
      },
      // references.ts:7 — Missing collection transfer mapping
      {
        op: 'transferPrepareVariables',
        source: 'vsrc',
        variablesMap: [
          ['0:5', 'a'],
          ['0:6', 'b']
        ],
        collectionsMap: [],
        modesMap: [['0:4', 'm1']]
      },
      // nodes.ts:67 — Missing property transfer type & overrides.ts:245 — Duplicate remapped override target
      create({
        overrides: {
          name: 'N',
          componentPropertyAssignments: { p1: 'val' },
          instanceOverrides: {
            self: { $map: [] },
            descendants: {
              $map: [
                ['d1', { $map: [['name', 'a']] }],
                ['d2', { $map: [['name', 'b']] }]
              ]
            }
          }
        }
      }), // 0:3
      // overrides.ts:245 — Duplicate remapped override target
      {
        op: 'transferPrepareNode',
        id: '0:3',
        nodesMap: [
          ['d1', 'same'],
          ['d2', 'same']
        ],
        variablesMap: [],
        collectionsMap: [],
        modesMap: [],
        stylesMap: [],
        propertiesMap: [['p1', 'mp1']],
        propertyTypesMap: [['p1', 'TEXT']]
      },
      // nodes.ts:67 — Missing property transfer type
      {
        op: 'transferPrepareNode',
        id: '0:3',
        nodesMap: [
          ['d1', 'nd1'],
          ['d2', 'nd2']
        ],
        variablesMap: [],
        collectionsMap: [],
        modesMap: [],
        stylesMap: [],
        propertiesMap: [['p1', 'mp1']],
        propertyTypesMap: []
      }
    ]
  },
  {
    name: 'transfer apply validation errors (apply.ts, validation.ts, variables.ts)',
    ops: [
      { op: 'setImage', hash: 'img', bytes: [1] },
      {
        op: 'transferSourceCreate',
        name: 'src',
        ops: [
          { op: 'createCollection', name: 'C' }, // 0:3, mode 0:4
          { op: 'createVariable', name: 'v', type: 'FLOAT', collectionId: '0:3', value: 1 }, // 0:5
          create({ overrides: { name: 'Root' } }), // 0:6
          { op: 'createNode', type: 'RECTANGLE', parent: '0:6', overrides: { name: 'Child' } }, // 0:7
          { op: 'setImage', hash: 'img', bytes: [1] }
        ]
      },
      // Repeated transfer root (validation.ts:49)
      { op: 'transferPrepare', name: 't_rep_root', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't1' },
      { op: 'transferTamper', plan: 't_rep_root', kind: 'addRoot', id: 't1:0' },
      { op: 'transferApply', plan: 't_rep_root' },
      // Invalid transfer root topology (validation.ts:52)
      { op: 'transferPrepare', name: 't_topo', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't2' },
      { op: 'transferTamper', plan: 't_topo', kind: 'addRoot', id: 't2:1' },
      { op: 'transferApply', plan: 't_topo' },
      // Invalid transfer dependency page (validation.ts:57)
      { op: 'transferPrepare', name: 't_dep', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't3' },
      { op: 'transferTamper', plan: 't_dep', kind: 'addDependencyPage', id: 't3:1' },
      { op: 'transferTamper', plan: 't_dep', kind: 'setNodeParent', index: 1, parentId: '0:2' },
      { op: 'transferApply', plan: 't_dep' },
      // Conflicting transfer property (validation.ts:23)
      { op: 'transferPrepare', name: 't_prop', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't4' },
      {
        op: 'transferTamper',
        plan: 't_prop',
        kind: 'setNodePropDefs',
        index: 0,
        defs: [{ id: 'p', name: 'P', type: 'TEXT', defaultValue: 'a' }]
      },
      {
        op: 'transferTamper',
        plan: 't_prop',
        kind: 'setNodePropDefs',
        index: 1,
        defs: [{ id: 'p', name: 'P', type: 'BOOLEAN', defaultValue: 'true' }]
      },
      { op: 'transferApply', plan: 't_prop' },
      // Invalid node variable mode (validation.ts:44) — mode from another collection
      {
        op: 'transferSourceCreate',
        name: 'src2col',
        ops: [
          { op: 'createCollection', name: 'C1' }, // 0:3, mode 0:4
          { op: 'createCollection', name: 'C2' }, // 0:5, mode 0:6
          create({ overrides: { name: 'R' } }) // 0:7
        ]
      },
      { op: 'transferPrepare', name: 't_vmode2', source: 'src2col', rootIds: ['0:7'], parentId: '0:2', namespace: 't5b' },
      { op: 'transferTamper', plan: 't_vmode2', kind: 'setNodeProps', index: 0, changes: { variableModes: { 't5b:1': 't5b:4' } } },
      { op: 'transferApply', plan: 't_vmode2' },
      // Missing mode transfer mapping (references.ts:7)
      { op: 'transferPrepare', name: 't_vmode', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't5' },
      { op: 'transferTamper', plan: 't_vmode', kind: 'setNodeProps', index: 0, changes: { variableModes: { 't5:3': 'bad-mode' } } },
      { op: 'transferApply', plan: 't_vmode' },
      // Missing binding / descendant override (references.ts:7 via validateTransferReferences)
      { op: 'transferPrepare', name: 't_bind', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't6' },
      { op: 'transferTamper', plan: 't_bind', kind: 'setNodeProps', index: 0, changes: { boundVariables: { width: 'missing' } } },
      { op: 'transferApply', plan: 't_bind' },
      { op: 'transferPrepare', name: 't_ovr', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't7' },
      { op: 'transferTamper', plan: 't_ovr', kind: 'addDescendantOverride', index: 0, targetId: 'missing' },
      { op: 'transferApply', plan: 't_ovr' },
      // Duplicate source variable resource (variables.ts:23)
      { op: 'transferPrepare', name: 't_dupv', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't8' },
      { op: 'transferTamper', plan: 't_dupv', kind: 'duplicateVariable', index: 0 },
      { op: 'transferApply', plan: 't_dupv' },
      // Invalid modes for collection (variables.ts:27)
      { op: 'transferPrepare', name: 't_cmode', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't9' },
      { op: 'transferTamper', plan: 't_cmode', kind: 'setCollectionDefaultMode', index: 0, modeId: 'nope' },
      { op: 'transferApply', plan: 't_cmode' },
      // Invalid variable membership (variables.ts:30)
      { op: 'transferPrepare', name: 't_vmem', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't10' },
      { op: 'transferTamper', plan: 't_vmem', kind: 'setVariableCollection', index: 0, collectionId: 'other' },
      { op: 'transferApply', plan: 't_vmem' },
      // Missing collection membership (variables.ts:37)
      { op: 'transferPrepare', name: 't_cmem', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't11' },
      { op: 'transferTamper', plan: 't_cmem', kind: 'removeCollectionVariableId', index: 0, varId: 't11:2' },
      { op: 'transferApply', plan: 't_cmem' },
      // Unknown mode for variable (variables.ts:40)
      { op: 'transferPrepare', name: 't_umode', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't12' },
      { op: 'transferTamper', plan: 't_umode', kind: 'addVariableValueMode', index: 0, modeId: 'bogus', value: 5 },
      { op: 'transferApply', plan: 't_umode' },
      // Invalid transferred active mode (apply.ts:33)
      { op: 'transferPrepare', name: 't_amode', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't13' },
      { op: 'transferTamper', plan: 't_amode', kind: 'setActiveMode', collectionId: 't13:3', modeId: 'bogus' },
      { op: 'transferApply', plan: 't_amode' },
      // Transfer props cannot override hierarchy identity (apply.ts:41)
      { op: 'transferPrepare', name: 't_hier', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't14' },
      { op: 'transferTamper', plan: 't_hier', kind: 'setNodeHierarchyProp', index: 0, key: 'id', value: 'x' },
      { op: 'transferApply', plan: 't_hier' },
      // Missing transfer parent (apply.ts:42)
      { op: 'transferPrepare', name: 't_par', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't15' },
      { op: 'transferTamper', plan: 't_par', kind: 'setNodeParent', index: 0, parentId: 'missing' },
      { op: 'transferApply', plan: 't_par' },
      // Missing transfer root (apply.ts:46)
      { op: 'transferPrepare', name: 't_mroot', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't16' },
      { op: 'transferTamper', plan: 't_mroot', kind: 'addRoot', id: 'missing-root' },
      { op: 'transferApply', plan: 't_mroot' },
      // Transfer image collision (apply.ts:54)
      { op: 'transferPrepare', name: 't_img', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't17' },
      { op: 'transferTamper', plan: 't_img', kind: 'setImage', hash: 'img', bytes: [9, 9] },
      { op: 'transferApply', plan: 't_img' },
      // Transfer identity collision (apply.ts:19) on re-apply
      { op: 'transferPrepare', name: 't_ok', source: 'src', rootIds: ['0:6'], parentId: '0:2', namespace: 't18' },
      { op: 'transferApply', plan: 't_ok' },
      { op: 'transferApply', plan: 't_ok' }
    ]
  },
  {
    name: 'transfer rollback on slice failure, committed event error, remove errors, capture errors',
    ops: [
      { op: 'setImage', hash: 'keep', bytes: [1] },
      // Source whose root is a SLICE with a child: applying creates the SLICE, then fails on its child -> rollback!
      {
        op: 'transferSourceCreate',
        name: 'sliceSrc',
        ops: [
          { op: 'createCollection', name: 'S' }, // 0:3
          { op: 'createVariable', name: 'sv', type: 'FLOAT', collectionId: '0:3', value: 1 }, // 0:5
          { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'R' } }, // 0:6
          { op: 'createNode', type: 'RECTANGLE', parent: '0:6', overrides: { name: 'C' } }, // 0:7
          { op: 'setImage', hash: 'keep', bytes: [1] },
          { op: 'setImage', hash: 'drop', bytes: [2] }
        ]
      },
      { op: 'transferPrepare', name: 'rb', source: 'sliceSrc', rootIds: ['0:6'], parentId: '0:2', namespace: 'rb' },
      { op: 'transferTamper', plan: 'rb', kind: 'setNodeType', index: 0, type: 'SLICE' },
      { op: 'transferApply', plan: 'rb' },
      { op: 'getImages' },
      // Now apply cleanly, then test removeGraphTransfer errors (remove.ts:21, 25, 29)
      { op: 'transferPrepare', name: 'ok', source: 'sliceSrc', rootIds: ['0:6'], parentId: '0:2', namespace: 'ok' },
      { op: 'transferApply', plan: 'ok' },
      // remove.ts:21 — non-owned child
      { op: 'createNode', type: 'RECTANGLE', parent: 'ok:0', overrides: { name: 'Foreign' } }, // 0:3
      { op: 'transferRemove', plan: 'ok' },
      { op: 'deleteNode', id: '0:3' },
      // remove.ts:25 — external node references transferred variable
      { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { name: 'Ext', boundVariables: { width: 'ok:2' } } }, // 0:4
      { op: 'transferRemove', plan: 'ok' },
      { op: 'deleteNode', id: '0:4' },
      // remove.ts:29 — external variable aliases transferred variable
      { op: 'createCollection', name: 'ExtCol' }, // 0:5
      { op: 'createVariable', name: 'extV', type: 'FLOAT', collectionId: '0:5', value: { aliasId: 'ok:2' } }, // 0:7
      { op: 'transferRemove', plan: 'ok' },
      { op: 'removeVariable', id: '0:7' },
      // captureTransferredState errors (history.ts:11, 20)
      { op: 'mutateNodeDirect', id: 'ok:0', field: 'parentId', value: null },
      { op: 'transferCaptureState', name: 'bad1', plan: 'ok' },
      { op: 'mutateNodeDirect', id: 'ok:0', field: 'parentId', value: '0:2' },
      { op: 'deleteImage', hash: 'drop' },
      { op: 'transferCaptureState', name: 'bad2', plan: 'ok' },
      { op: 'setImage', hash: 'drop', bytes: [2] },
      // remove succeeds cleanly
      { op: 'transferRemove', plan: 'ok' },
      // history.ts:11 — Missing transferred node
      { op: 'transferCaptureState', name: 'bad3', plan: 'ok' },
      // CommittedGraphEventError when listener throws after commit
      { op: 'onNodeEvents', name: 'boom', events: ['created'], throws: 'created' },
      { op: 'transferPrepare', name: 'ev', source: 'sliceSrc', rootIds: ['0:6'], parentId: '0:2', namespace: 'ev' },
      { op: 'transferApply', plan: 'ev' },
      { op: 'unsubscribe', name: 'boom' }
    ]
  },
  {
    name: 'remapCopiedReferences: instances, connectors, swap properties (local and left-behind), no-op',
    ops: [
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'Button',
          componentPropertyDefinitions: [
            { id: 'icon', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:4' },
            { id: 'label', name: 'Label', type: 'TEXT', defaultValue: 'Go' }
          ]
        }
      }, // 0:3
      { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Star' } }, // 0:4
      { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'StarCopy' } }, // 0:5
      {
        op: 'createNode',
        type: 'INSTANCE',
        parent: '0:2',
        overrides: {
          name: 'Inst',
          componentId: '0:3',
          componentPropertyAssignments: { icon: '0:4', label: '0:4' },
          instanceOverrides: {
            self: { $map: [['name', 'Renamed']] },
            descendants: { $map: [['0:4', { $map: [['componentId', '0:4']] }]] }
          }
        }
      }, // 0:6
      {
        op: 'createNode',
        type: 'CONNECTOR',
        parent: '0:2',
        overrides: { connectorStart: end('0:4'), connectorEnd: end('0:6') }
      }, // 0:7
      // No-op remap: no reference changes -> 0 updated events
      { op: 'remapCopiedReferences', mappedIds: [['0:6', '0:6']] },
      // Remap Star -> StarCopy (Button 0:3 is left behind!)
      {
        op: 'remapCopiedReferences',
        mappedIds: [
          ['0:4', '0:5'],
          ['0:6', '0:6'],
          ['0:7', '0:7']
        ]
      },
      // Also remap Button itself to a copy
      {
        op: 'createNode',
        type: 'COMPONENT',
        parent: '0:2',
        overrides: {
          name: 'ButtonCopy',
          componentPropertyDefinitions: [
            { id: 'icon', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:4' }
          ]
        }
      }, // 0:8
      {
        op: 'remapCopiedReferences',
        mappedIds: [
          ['0:3', '0:8'],
          ['0:4', '0:5'],
          ['0:6', '0:6']
        ]
      }
    ]
  }
]

// -----------------------------------------------------------------------------------------------
// collectSceneMutation (packages/scene-graph/src/mutation-impact.ts:70)
// -----------------------------------------------------------------------------------------------

export const COLLECT_MUTATION_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  {
    name: 'collectSceneMutation: sync create, update, reparent, insertChildAt, delete, unbind after',
    ops: [
      create({ overrides: { name: 'Left' } }), // 0:3
      create({ overrides: { name: 'Right' } }), // 0:4
      {
        op: 'collectSceneMutation',
        result: 'created-frame',
        ops: [
          { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Child' } }, // 0:5
          { op: 'updateNode', id: '0:5', changes: { width: 240 } },
          { op: 'updateNodePreview', id: '0:5', changes: { x: 10 } }
        ]
      },
      // Subsequent edit outside collectSceneMutation must not affect earlier impact
      { op: 'updateNode', id: '0:3', changes: { x: 99 } },
      {
        op: 'collectSceneMutation',
        asyncOp: true,
        result: 'moved',
        ops: [
          { op: 'reparentNode', id: '0:5', parent: '0:4' },
          { op: 'insertChildAt', id: '0:5', parent: '0:3', index: 0 },
          { op: 'insertChildAt', id: '0:5', parent: '0:3', index: 0 }
        ]
      },
      {
        op: 'collectSceneMutation',
        ops: [{ op: 'deleteNode', id: '0:5' }]
      }
    ]
  },
  {
    name: 'collectSceneMutation: throws/rejects and unsubscribes in finally',
    ops: [
      {
        op: 'collectSceneMutation',
        ops: [create({ overrides: { name: 'BeforeFail' } })],
        reject: 'failed'
      },
      {
        op: 'collectSceneMutation',
        asyncOp: true,
        ops: [{ op: 'deleteNode', id: '0:1' }]
      },
      // After rejection, normal mutation + empty collect proves previous listener unbound
      create({ overrides: { name: 'AfterFail' } }),
      {
        op: 'collectSceneMutation',
        ops: []
      },
      // Argument error
      {
        op: 'collectSceneMutation',
        ops: 42
      }
    ]
  },
  {
    name: 'collectSceneMutation interleaved with undo, checkpoint, and transfer',
    ops: [
      create({ overrides: { name: 'A' } }), // 0:3
      { op: 'undoCreate', marks: true },
      { op: 'checkpointCapture', name: 'cp', kind: 'edit' },
      {
        op: 'collectSceneMutation',
        result: 'undo-step',
        ops: [
          {
            op: 'undoExecute',
            entry: {
              label: 'make',
              forward: [{ op: 'createNode', type: 'RECTANGLE', parent: '0:3' }],
              inverse: [{ op: 'deleteNode', id: '0:4' }]
            }
          },
          { op: 'undoUndo' },
          { op: 'undoRedo' }
        ]
      },
      {
        op: 'collectSceneMutation',
        asyncOp: true,
        result: 'restored',
        ops: [{ op: 'checkpointRestore', name: 'cp' }]
      },
      {
        op: 'transferSourceCreate',
        name: 's',
        ops: [create({ overrides: { name: 'Xfer' } })]
      },
      {
        op: 'transferPrepare',
        name: 'p',
        source: 's',
        rootIds: ['0:3'],
        parentId: '0:2',
        namespace: 'cm'
      },
      {
        op: 'collectSceneMutation',
        result: 'applied',
        ops: [{ op: 'transferApply', plan: 'p' }]
      },
      {
        op: 'collectSceneMutation',
        result: 'removed',
        ops: [{ op: 'transferRemove', plan: 'p' }]
      }
    ]
  }
]

// -----------------------------------------------------------------------------------------------
// Generated sequences interleaving checkpoints, transfer, and collectSceneMutation with S1-S7 ops
// -----------------------------------------------------------------------------------------------

const NODE_IDS = ['0:3', '0:4', '0:5', '0:6']

export function generateS7bScripts(seed: number, count: number, length: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    let cpSeq = 0
    let planSeq = 0
    const cps: Array<{ name: string; kind: 'graph' | 'edit' }> = []
    const plans: string[] = []
    const ops: Op[] = [
      create({ overrides: { name: 'A' } }),
      create({ overrides: { name: 'B', x: 40 } }),
      { op: 'undoCreate', marks: random() < 0.5 },
      { op: 'impactStart', name: 'i' },
      {
        op: 'transferSourceCreate',
        name: 'src',
        ops: [
          { op: 'createCollection', name: 'C' },
          { op: 'createVariable', name: 'v', type: 'FLOAT', collectionId: '0:3', value: 10 },
          create({ overrides: { name: 'SrcRoot' } })
        ]
      }
    ]
    for (let i = 0; i < length; i++) {
      const roll = random()
      if (roll < 0.18) {
        const kind: 'graph' | 'edit' = random() < 0.5 ? 'graph' : 'edit'
        const name = `cp${cpSeq++}`
        cps.push({ name, kind })
        ops.push({ op: 'checkpointCapture', name, kind })
      } else if (roll < 0.3 && cps.length > 0) {
        const cp = pick(cps)
        const action = pick(['checkpointAssertPropertiesOnly', 'checkpointRestore', 'checkpointSnapshot'])
        ops.push({ op: action, name: cp.name })
      } else if (roll < 0.38 && cps.some((c) => c.kind === 'edit')) {
        const cp = pick(cps.filter((c) => c.kind === 'edit'))
        ops.push({ op: random() < 0.7 ? 'checkpointChangedNodes' : 'checkpointRelease', name: cp.name })
      } else if (roll < 0.5) {
        const name = `p${planSeq++}`
        plans.push(name)
        ops.push({
          op: 'transferPrepare',
          name,
          source: 'src',
          rootIds: ['0:6'],
          parentId: pick(['0:2', '0:3', 'missing']),
          namespace: `g${n}_${planSeq}`
        })
      } else if (roll < 0.62 && plans.length > 0) {
        const plan = pick(plans)
        const act = pick(['transferApply', 'transferRemove', 'transferCaptureState'])
        if (act === 'transferCaptureState') {
          const snap = `s${planSeq++}`
          plans.push(snap)
          ops.push({ op: act, name: snap, plan })
        } else {
          ops.push({ op: act, plan })
        }
      } else if (roll < 0.74) {
        const id = pick(NODE_IDS)
        const to = Math.floor(random() * 100)
        ops.push({
          op: 'undoExecute',
          entry: {
            label: `m${i}`,
            forward: [{ op: 'updateNode', id, changes: { x: to } }],
            inverse: [{ op: 'updateNode', id, changes: { x: 0 } }]
          }
        })
      } else if (roll < 0.84) {
        ops.push({ op: random() < 0.5 ? 'undoUndo' : 'undoRedo' })
      } else if (roll < 0.92) {
        ops.push({ op: 'mutateNodeDirect', id: pick(NODE_IDS), field: 'opacity', value: Math.round(random() * 10) / 10 })
      } else {
        ops.push({ op: 'setDocumentMeta', documentKind: pick(['design', 'board']) })
      }
    }
    ops.push({ op: 'impactRead', name: 'i' }, { op: 'undoState' }, { op: 'getDocumentMeta' })
    scripts.push(ops)
  }
  return scripts
}

export function generateCollectScripts(seed: number, count: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const ops: Op[] = [create({ overrides: { name: 'A' } }), create({ overrides: { name: 'B' } })]
    for (let i = 0; i < 6; i++) {
      const inner: Op[] = []
      const steps = 1 + Math.floor(random() * 3)
      for (let s = 0; s < steps; s++) {
        const r = random()
        if (r < 0.35) inner.push(create({ parent: pick(['0:2', '0:3', '0:4']) }))
        else if (r < 0.65) inner.push({ op: 'updateNode', id: pick(NODE_IDS), changes: { x: Math.floor(random() * 50) } })
        else if (r < 0.85) inner.push({ op: 'reparentNode', id: pick(NODE_IDS), parent: pick(['0:2', '0:3', '0:4']) })
        else inner.push({ op: 'deleteNode', id: pick(NODE_IDS) })
      }
      ops.push({
        op: 'collectSceneMutation',
        ops: inner,
        asyncOp: random() < 0.5,
        result: `r${i}`,
        ...(random() < 0.2 ? { reject: `err${i}` } : {})
      })
      if (random() < 0.4) ops.push({ op: 'updateNode', id: '0:3', changes: { y: i } })
    }
    scripts.push(ops)
  }
  return scripts
}
