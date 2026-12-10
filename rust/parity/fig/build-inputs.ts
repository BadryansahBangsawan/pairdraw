/**
 * Builds `rust/parity/fig/graph-inputs.jsonl` for `fig-graph-rs`: hand-written scripts covering
 * all 21 ops and every error path, plus real `.fig` fixture snapshots loaded via `loadSnapshot`.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '../../..')
const FIXTURES_DIR = resolve(ROOT, 'rust/parity/scene-graph/types/fixtures')
const OUT = resolve(import.meta.dirname, 'graph-inputs.jsonl')

function line(ops: unknown[]): string {
  return JSON.stringify({ fn: 'runFigScript', args: [JSON.stringify(ops)] })
}

const scripts: unknown[][] = [
  // 1. fillsOwnSizingAxis: NONE, HORIZONTAL, VERTICAL, FILL vs FIXED/HUG, error paths
  [
    { op: 'createNode', type: 'FRAME', parent: '0:1', fields: { layoutMode: 'HORIZONTAL', width: 200, height: 100 } },
    { op: 'createNode', type: 'FRAME', parent: '0:2', fields: { layoutMode: 'HORIZONTAL', layoutGrow: 1, layoutAlignSelf: 'STRETCH' } },
    { op: 'createNode', type: 'FRAME', parent: '0:2', fields: { layoutMode: 'VERTICAL', layoutGrow: 1, layoutAlignSelf: 'AUTO' } },
    { op: 'createNode', type: 'FRAME', parent: '0:2', fields: { layoutMode: 'NONE', layoutGrow: 1 } },
    { op: 'fillsOwnSizingAxis', id: '0:3', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '0:3', field: 'stackCounterSizing' },
    { op: 'fillsOwnSizingAxis', id: '0:4', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '0:4', field: 'stackCounterSizing' },
    { op: 'fillsOwnSizingAxis', id: '0:5', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '0:2', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '9:9', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '0:3', field: 'badField' }
  ],
  // 2. buildComponentPropIndex: empty, multiple components, duplicate id keeps first
  [
    { op: 'buildComponentPropIndex' },
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:1',
      fields: {
        name: 'CompA',
        componentPropertyDefinitions: [
          { id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'Hello' },
          { id: 'p2', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }
        ]
      }
    },
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:1',
      fields: {
        name: 'CompB',
        componentPropertyDefinitions: [
          { id: 'p1', name: 'DuplicateIgnored', type: 'TEXT', defaultValue: 'Nope' },
          { id: 'p3', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:2' }
        ]
      }
    },
    { op: 'buildComponentPropIndex' }
  ],
  // 3. relinkConnectorEnds: bound endpoints, missing target record, non-connector, error paths
  [
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', fields: { x: 0, y: 0, width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', fields: { x: 200, y: 0, width: 50, height: 50 } },
    {
      op: 'createNode',
      type: 'CONNECTOR',
      parent: '0:1',
      fields: {
        connectorStart: { nodeId: '0:2', position: { x: 10, y: 20 }, magnet: 'RIGHT' },
        connectorEnd: { nodeId: '0:3', position: { x: 30, y: 40 }, magnet: 'LEFT' }
      }
    },
    {
      op: 'createNode',
      type: 'CONNECTOR',
      parent: '0:1',
      fields: {
        connectorStart: { nodeId: null, position: { x: 1, y: 2 }, magnet: 'NONE' },
        connectorEnd: { nodeId: '9:99', position: { x: 3, y: 4 }, magnet: 'AUTO' }
      }
    },
    {
      op: 'relinkConnectorEnds',
      records: [
        { guid: { sessionID: 1, localID: 10 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 11 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 12 }, type: 'CONNECTOR' },
        { guid: { sessionID: 1, localID: 13 }, type: 'CONNECTOR' },
        { type: 'FRAME' }
      ],
      nodeIdToGuid: {
        '0:2': { sessionID: 1, localID: 10 },
        '0:3': { sessionID: 1, localID: 11 },
        '0:4': { sessionID: 1, localID: 12 },
        '0:5': { sessionID: 1, localID: 13 }
      }
    },
    {
      op: 'relinkConnectorEnds',
      records: [
        { guid: { sessionID: 1, localID: 10 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 12 }, type: 'CONNECTOR' }
      ],
      nodeIdToGuid: {
        '0:2': { sessionID: 1, localID: 10 },
        '0:3': { sessionID: 1, localID: 11 },
        '0:4': { sessionID: 1, localID: 12 }
      }
    },
    { op: 'relinkConnectorEnds', records: 'bad', nodeIdToGuid: {} }
  ],
  // 4. definitionSource + instanceExportAddress + snapshotInstanceGeometry on nested instances
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'InnerComp', width: 40, height: 20 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', fields: { name: 'Dot', x: 5, y: 5, width: 10, height: 10 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'OuterComp', width: 100, height: 60 } },
    { op: 'createInstance', componentId: '0:2', parent: '0:4' },
    { op: 'createNode', type: 'TEXT', parent: '0:4', fields: { name: 'Label', x: 20, y: 10, width: 60, height: 16 } },
    { op: 'createInstance', componentId: '0:4', parent: '0:1' },
    { op: 'definitionSource', id: '0:3' },
    { op: 'definitionSource', id: '0:6' },
    { op: 'definitionSource', id: '0:9' },
    { op: 'definitionSource', id: '0:10' },
    { op: 'definitionSource', id: '0:11' },
    { op: 'definitionSource', id: null },
    { op: 'definitionSource', id: '' },
    { op: 'definitionSource', id: '9:9' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:8', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:9', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:10', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:11', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:2', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:8', targetId: '0:10', resolver: 'map', guids: { '0:5': { sessionID: 7, localID: 1 } } },
    {
      op: 'snapshotInstanceGeometry',
      ownerId: '0:8',
      resolver: 'parse',
      retained: [
        { customTag: 'keep-me' },
        { guidPath: { guids: [{ sessionID: 0, localID: 5 }, { sessionID: 0, localID: 3 }] }, extraField: 42 },
        { guidPath: { guids: [{ sessionID: 9, localID: 9 }] }, stale: true }
      ]
    },
    {
      op: 'snapshotInstanceGeometry',
      ownerId: '0:8',
      resolver: 'map',
      guids: {
        '0:5': { sessionID: 1, localID: 1 },
        '0:7': { sessionID: 1, localID: 1 },
        '0:3': { sessionID: 1, localID: 2 }
      }
    }
  ],
  // 5. snapshotInstanceGeometry with unlinked child (warn path)
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'Card', width: 100, height: 100 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', fields: { name: 'Bg', width: 100, height: 100 } },
    { op: 'createInstance', componentId: '0:2', parent: '0:1' },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:4', fields: { name: 'Orphan', x: 1, y: 2, width: 12, height: 12 } },
    { op: 'snapshotInstanceGeometry', ownerId: '0:4', resolver: 'parse' }
  ],
  // 6. Wave 2: buildAssetRefToVarGuidMap, variableAlias, variableBindingEntry, textRunVariableEntries, overrideVariableBindingEntry, exportedVariableConsumptionEntries
  [
    {
      op: 'addCollection',
      collection: {
        id: '10:1',
        name: 'Tokens',
        modes: [
          { modeId: '10:2', name: 'Light' },
          { modeId: '10:3', name: 'Dark' }
        ],
        defaultModeId: '10:2',
        variableIds: ['10:4', '10:5', '10:6', '10:7']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:4',
        name: 'size',
        type: 'FLOAT',
        collectionId: '10:1',
        valuesByMode: { '10:2': 16, '10:3': 24 },
        description: '',
        hiddenFromPublishing: false,
        key: 'lib-size-key',
        version: 'v2'
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:5',
        name: 'label',
        type: 'STRING',
        collectionId: '10:1',
        valuesByMode: { '10:2': 'Hello', '10:3': 'Dark Hello' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:6',
        name: 'shown',
        type: 'BOOLEAN',
        collectionId: '10:1',
        valuesByMode: { '10:2': true, '10:3': false },
        description: '',
        hiddenFromPublishing: false,
        key: 'lib-shown-key'
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:7',
        name: 'opacityPct',
        type: 'FLOAT',
        collectionId: '10:1',
        valuesByMode: { '10:2': 50, '10:3': 80 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    { op: 'buildAssetRefToVarGuidMap', varIdToGuid: { '10:4': { sessionID: 99, localID: 4 } } },
    { op: 'variableAlias', variableId: '10:4' },
    { op: 'variableAlias', variableId: '10:5', ids: { '10:5': { sessionID: 55, localID: 5 } } },
    { op: 'variableAlias', variableId: '10:6' },
    { op: 'variableAlias', variableId: '99:99' },
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4' },
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: 2 },
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: 1, expression: true },
    { op: 'variableBindingEntry', field: 'visible', variableId: '10:6' },
    { op: 'variableBindingEntry', field: 'text', variableId: '10:4' },
    { op: 'variableBindingEntry', field: 'text', variableId: '10:5' },
    { op: 'variableBindingEntry', field: 'width' },
    { op: 'variableBindingEntry', field: 'unknownField', variableId: '10:4' },
    { op: 'variableBindingEntry', field: 'width', variableId: '9:999' },
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: { $num: 'NaN' } },
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      fields: {
        name: 'Title',
        text: 'Init',
        boundVariables: { fontSize: '10:4', text: '10:5', opacity: '10:7' },
        variableBindingScales: { fontSize: 2, opacity: 0.01 }
      }
    },
    {
      op: 'textRunVariableEntries',
      nodeId: '0:2',
      style: {
        boundVariables: { fontSize: '10:4', fontFamily: '10:5', missing: '9:9' },
        variableBindingScales: { fontSize: 1 }
      }
    },
    {
      op: 'createNode',
      type: 'INSTANCE',
      parent: '0:1',
      fields: {
        name: 'ScaledInst',
        componentScale: 2,
        boundVariables: { width: '10:4', opacity: '10:7' },
        variableBindingScales: { width: 4, opacity: 0.01 }
      }
    },
    { op: 'overrideVariableBindingEntry', field: 'width', targetId: '0:3', ownerId: '0:3' },
    { op: 'overrideVariableBindingEntry', field: 'opacity', targetId: '0:3', ownerId: '0:3' },
    { op: 'exportedVariableConsumptionEntries', nodeId: '0:2' },
    { op: 'exportedVariableConsumptionEntries', nodeId: '0:3' }
  ],
  // 7. Wave 2: exportedNode, applyDocumentValueBindings, applyDocumentLayoutBindings
  [
    {
      op: 'addCollection',
      collection: {
        id: '20:1',
        name: 'Theme',
        modes: [
          { modeId: '20:2', name: 'Default' },
          { modeId: '20:3', name: 'Compact' }
        ],
        defaultModeId: '20:2',
        variableIds: ['20:4', '20:5', '20:6', '20:7']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:4',
        name: 'w',
        type: 'FLOAT',
        collectionId: '20:1',
        valuesByMode: { '20:2': 120, '20:3': 80 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:5',
        name: 'copy',
        type: 'STRING',
        collectionId: '20:1',
        valuesByMode: { '20:2': 'Default Copy', '20:3': 'Compact Copy' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:6',
        name: 'vis',
        type: 'BOOLEAN',
        collectionId: '20:1',
        valuesByMode: { '20:2': false, '20:3': true },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:7',
        name: 'op',
        type: 'FLOAT',
        collectionId: '20:1',
        valuesByMode: { '20:2': 40, '20:3': 90 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    { op: 'setActiveMode', collectionId: '20:1', modeId: '20:3' },
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      fields: {
        name: 'BoundText',
        width: 10,
        height: 10,
        opacity: 1,
        text: 'Stale',
        visible: true,
        boundVariables: { width: '20:4', height: '20:4', text: '20:5', visible: '20:6', opacity: '20:7' },
        styleRuns: [
          {
            start: 0,
            length: 5,
            style: { boundVariables: { fontSize: '20:4' }, variableBindingScales: { fontSize: 0.25 } }
          }
        ]
      }
    },
    { op: 'exportedNode', nodeId: '0:2' },
    { op: 'applyDocumentValueBindings', nodeIds: ['0:2'] },
    {
      op: 'applyDocumentLayoutBindings',
      savedSizeNodes: ['0:2'],
      nodeIds: ['0:2'],
      layoutScales: { '0:2': 2 }
    }
  ],
  // 8. Wave 3: linkImportedInstanceChildren, syncSourceLayers, reconcileLiveComponentEdits
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'Btn', width: 100, height: 40 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', fields: { name: 'Bg', overrideKey: 'k1', width: 100, height: 40 } },
    { op: 'createNode', type: 'TEXT', parent: '0:2', fields: { name: 'Lbl', text: 'Click' } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', fields: { name: 'BtnInst', componentId: '0:2' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:5', fields: { name: 'BgCopy', overrideKey: 'k1', width: 100, height: 40 } },
    { op: 'createNode', type: 'TEXT', parent: '0:5', fields: { name: 'LblCopy', text: 'Old' } },
    { op: 'linkImportedInstanceChildren' },
    { op: 'syncSourceLayers', targetId: '0:6' },
    { op: 'syncSourceLayers', targetId: '0:7' },
    { op: 'updateNode', id: '0:4', fields: { text: 'Updated Live' } },
    { op: 'reconcileLiveComponentEdits', nodeIds: ['0:5', '0:6', '0:7'] }
  ],
  // 9. Wave 3: linkComponentPropertyValues, resolveVariantPropertyValues
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'IconA' } },
    {
      op: 'createNode',
      type: 'COMPONENT_SET',
      parent: '0:1',
      fields: {
        name: 'ButtonSet',
        componentPropertyDefinitions: [
          { id: 'def1', name: 'Size', type: 'VARIANT', defaultValue: 'md' },
          { id: 'def2', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: 'src-icon-a' }
        ]
      }
    },
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:3',
      fields: {
        name: 'Size=lg',
        variantPropSpecs: [
          { propDefId: 'def1', value: 'lg' },
          { propDefId: 'unknownDef', value: 'x' }
        ]
      }
    },
    {
      op: 'createNode',
      type: 'INSTANCE',
      parent: '0:1',
      fields: {
        name: 'UseBtn',
        componentId: '0:4',
        componentPropertyAssignments: { def2: 'src-icon-a' }
      }
    },
    {
      op: 'linkComponentPropertyValues',
      sources: { 'src-icon-a': '0:2' },
      nodeIds: ['0:3', '0:5']
    },
    {
      op: 'resolveVariantPropertyValues',
      nodeIds: ['0:4', '0:2']
    }
  ],
  // 10. Wave 3: syncInstancesOfReplacingComponents
  [
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'Inner' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', fields: { name: 'Box', width: 20, height: 20 } },
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', fields: { name: 'Outer' } },
    { op: 'createInstance', componentId: '0:2', parent: '0:4' },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:5', fields: { name: 'Replacement', width: 30, height: 30 } },
    { op: 'replaceInstanceLayer', targetId: '0:6', replacementId: '0:7' },
    { op: 'createInstance', componentId: '0:4', parent: '0:1' },
    { op: 'syncInstancesOfReplacingComponents', nodeIds: ['0:2', '0:4', '0:5', '0:8'] }
  ]
]

// 11. Real .fig fixture snapshots loaded via loadSnapshot
const FIXTURES = [
  'circle-text.fig.json',
  'design-system.fig.json',
  'gold-preview.fig.json',
  'slots.fig.json',
  'variable-override-precedence.fig.json'
]

const SNAPSHOT_BYTES = 40_000

type RawNode = {
  id: string
  type: string
  parentId?: string | null
  childIds?: string[]
  layoutMode?: string
  componentId?: string | null
}

function trimSnapshot(nodes: RawNode[], rootId: string): RawNode[] {
  const byId = new Map(nodes.map((n) => [n.id, n]))
  const keep = new Set<string>([rootId])
  const pages = nodes.filter((n) => n.type === 'CANVAS').map((n) => n.id)
  for (const p of pages) keep.add(p)
  let size = 0
  const stack = [...(byId.get(pages[0] ?? '')?.childIds ?? [])].reverse()
  while (stack.length > 0) {
    const id = stack.pop()!
    const node = byId.get(id)
    if (!node) continue
    size += JSON.stringify(node).length
    if (size > SNAPSHOT_BYTES) break
    keep.add(node.id)
    for (const cid of [...(node.childIds ?? [])].reverse()) stack.push(cid)
  }
  return nodes
    .filter((n) => keep.has(n.id))
    .map((n) => ({ ...n, childIds: (n.childIds ?? []).filter((c) => keep.has(c)) }))
}

for (const file of FIXTURES) {
  const rawNodes = JSON.parse(readFileSync(resolve(FIXTURES_DIR, file), 'utf8')) as string[]
  const allNodes = rawNodes.map((s) => JSON.parse(s) as RawNode)
  const rootId = allNodes[0].id
  const nodes = trimSnapshot(allNodes, rootId)
  const ops: unknown[] = [
    { op: 'loadSnapshot', rootId, nodes },
    { op: 'buildComponentPropIndex' },
    { op: 'buildAssetRefToVarGuidMap' }
  ]
  let layoutChecks = 0
  let instChecks = 0
  for (const node of nodes) {
    if ((node.layoutMode === 'HORIZONTAL' || node.layoutMode === 'VERTICAL') && layoutChecks < 6) {
      ops.push({ op: 'fillsOwnSizingAxis', id: node.id, field: 'stackPrimarySizing' })
      ops.push({ op: 'fillsOwnSizingAxis', id: node.id, field: 'stackCounterSizing' })
      layoutChecks++
    }
    if (node.type === 'INSTANCE' && instChecks < 4) {
      ops.push({ op: 'definitionSource', id: node.id })
      ops.push({ op: 'syncSourceLayers', targetId: node.id })
      ops.push({ op: 'instanceExportAddress', ownerId: node.id, targetId: node.id, resolver: 'parse' })
      ops.push({ op: 'snapshotInstanceGeometry', ownerId: node.id, resolver: 'parse' })
      ops.push({ op: 'exportedNode', nodeId: node.id })
      instChecks++
    }
  }
  scripts.push(ops)
}

writeFileSync(OUT, `${scripts.map(line).join('\n')}\n`)
console.log(`Wrote ${scripts.length} scripts to ${OUT}`)
