/**
 * Builds `rust/parity/fig/graph-inputs.jsonl` for `fig-graph-rs`:
 * - Hand-written scripts reaching every branch and thrown error of all 21 (later 23) ops.
 * - Real `.fig` fixture snapshots loaded via `loadSnapshot` with seeded variables for their
 *   bound variables so binding, geometry, linkage, and component ops run on real nodes.
 *
 * Fresh graph IDs: `0:0` = DOCUMENT, `0:1` = Page 1 (CANVAS), `0:2` = internal/library page,
 * so the first `createNode` returns `0:3`.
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
  // =========================================================================
  // 1. fillsOwnSizingAxis (all 4 layoutMode x field combos, true & false, NONE, GRID, errors)
  // =========================================================================
  [
    // 0:3 = HORIZONTAL auto-layout parent
    { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { layoutMode: 'HORIZONTAL', width: 300, height: 120 } },
    // 0:4 = VERTICAL auto-layout parent
    { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { layoutMode: 'VERTICAL', width: 300, height: 120 } },
    // 0:5 = HORIZONTAL child in HORIZONTAL parent: layoutGrow=1 (fills H=primary), layoutAlignSelf='STRETCH' (fills V=counter)
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { layoutMode: 'HORIZONTAL', layoutGrow: 1, layoutAlignSelf: 'STRETCH' } },
    // 0:6 = VERTICAL child in HORIZONTAL parent: layoutGrow=1 (fills H=counter), layoutAlignSelf='STRETCH' (fills V=primary)
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { layoutMode: 'VERTICAL', layoutGrow: 1, layoutAlignSelf: 'STRETCH' } },
    // 0:7 = HORIZONTAL child in VERTICAL parent: layoutGrow=0 (not filling V=counter), layoutAlignSelf='STRETCH' (fills H=primary)
    { op: 'createNode', type: 'FRAME', parent: '0:4', overrides: { layoutMode: 'HORIZONTAL', layoutGrow: 0, layoutAlignSelf: 'STRETCH' } },
    // 0:8 = VERTICAL child in VERTICAL parent: layoutGrow=1 (fills V=primary), layoutAlignSelf='AUTO' (not filling H=counter)
    { op: 'createNode', type: 'FRAME', parent: '0:4', overrides: { layoutMode: 'VERTICAL', layoutGrow: 1, layoutAlignSelf: 'AUTO' } },
    // 0:9 = NONE layoutMode child in HORIZONTAL parent (returns false regardless of layoutGrow)
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { layoutMode: 'NONE', layoutGrow: 1, layoutAlignSelf: 'STRETCH' } },
    // 0:10 = GRID layoutMode child in HORIZONTAL parent (returns false)
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { layoutMode: 'GRID', layoutGrow: 1, layoutAlignSelf: 'STRETCH' } },
    // All true/false combinations
    { op: 'fillsOwnSizingAxis', id: '0:5', field: 'stackPrimarySizing' }, // true (H in H, grow=1)
    { op: 'fillsOwnSizingAxis', id: '0:5', field: 'stackCounterSizing' }, // true (H in H, stretch)
    { op: 'fillsOwnSizingAxis', id: '0:6', field: 'stackPrimarySizing' }, // true (V in H, stretch -> V fill)
    { op: 'fillsOwnSizingAxis', id: '0:6', field: 'stackCounterSizing' }, // true (V in H, grow=1 -> H fill)
    { op: 'fillsOwnSizingAxis', id: '0:7', field: 'stackPrimarySizing' }, // true (H in V, stretch -> H fill)
    { op: 'fillsOwnSizingAxis', id: '0:7', field: 'stackCounterSizing' }, // false (H in V, grow=0)
    { op: 'fillsOwnSizingAxis', id: '0:8', field: 'stackPrimarySizing' }, // true (V in V, grow=1)
    { op: 'fillsOwnSizingAxis', id: '0:8', field: 'stackCounterSizing' }, // false (V in V, align=AUTO)
    { op: 'fillsOwnSizingAxis', id: '0:9', field: 'stackPrimarySizing' }, // false (NONE)
    { op: 'fillsOwnSizingAxis', id: '0:10', field: 'stackCounterSizing' }, // false (GRID)
    { op: 'fillsOwnSizingAxis', id: '0:3', field: 'stackPrimarySizing' }, // false (parent is CANVAS)
    // Error paths
    { op: 'fillsOwnSizingAxis', id: '9:9', field: 'stackPrimarySizing' },
    { op: 'fillsOwnSizingAxis', id: '0:5', field: 'badField' }
  ],

  // =========================================================================
  // 2. buildComponentPropIndex (empty, multiple components + component set, duplicate id keeps first)
  // =========================================================================
  [
    { op: 'buildComponentPropIndex' },
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:1',
      overrides: {
        name: 'CompA',
        componentPropertyDefinitions: [
          { id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'Hello' },
          { id: 'p2', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }
        ]
      }
    },
    {
      op: 'createNode',
      type: 'COMPONENT_SET',
      parent: '0:1',
      overrides: {
        name: 'SetB',
        componentPropertyDefinitions: [
          { id: 'p1', name: 'DuplicateIgnored', type: 'TEXT', defaultValue: 'Nope' },
          { id: 'p3', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:3' },
          { id: 'p4', name: 'Size', type: 'VARIANT', defaultValue: 'md', variantOptions: ['sm', 'md', 'lg'] }
        ]
      }
    },
    { op: 'buildComponentPropIndex' }
  ],

  // =========================================================================
  // 3. relinkConnectorEnds (both ends, single end, missing target, non-connector, missing guid, errors)
  // =========================================================================
  [
    // 0:3, 0:4 = target rectangles
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { x: 0, y: 0, width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { x: 200, y: 0, width: 50, height: 50 } },
    // 0:5 = CONNECTOR with both ends bound
    {
      op: 'createNode',
      type: 'CONNECTOR',
      parent: '0:1',
      overrides: {
        connectorStart: { nodeId: '0:3', position: { x: 10, y: 20 }, magnet: 'RIGHT' },
        connectorEnd: { nodeId: '0:4', position: { x: 30, y: 40 }, magnet: 'LEFT' }
      }
    },
    // 0:6 = CONNECTOR with start free (null) and end bound to missing node 9:99
    {
      op: 'createNode',
      type: 'CONNECTOR',
      parent: '0:1',
      overrides: {
        connectorStart: { nodeId: null, position: { x: 1, y: 2 }, magnet: 'NONE' },
        connectorEnd: { nodeId: '9:99', position: { x: 3, y: 4 }, magnet: 'AUTO' }
      }
    },
    // 0:7 = CONNECTOR with null connectorStart and bound connectorEnd
    {
      op: 'createNode',
      type: 'CONNECTOR',
      parent: '0:1',
      overrides: {
        connectorStart: null,
        connectorEnd: { nodeId: '0:3', position: { x: 5, y: 6 }, magnet: 'TOP' }
      }
    },
    // Case A: all targets present in records -> 0:5 gets both ends relinked, 0:7 gets end relinked, 0:6 unchanged, non-connector record skipped, record without guid skipped
    {
      op: 'relinkConnectorEnds',
      records: [
        { guid: { sessionID: 1, localID: 10 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 11 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 12 }, type: 'CONNECTOR' },
        { guid: { sessionID: 1, localID: 13 }, type: 'CONNECTOR' },
        { guid: { sessionID: 1, localID: 14 }, type: 'CONNECTOR' },
        { guid: { sessionID: 1, localID: 15 }, type: 'FRAME' },
        { type: 'FRAME' }
      ],
      nodeIdToGuid: {
        '0:3': { sessionID: 1, localID: 10 },
        '0:4': { sessionID: 1, localID: 11 },
        '0:5': { sessionID: 1, localID: 12 },
        '0:6': { sessionID: 1, localID: 13 },
        '0:7': { sessionID: 1, localID: 14 },
        '9:88': { sessionID: 1, localID: 15 }
      }
    },
    // Case B: target 0:4 is in nodeIdToGuid but NOT in records -> only connectorStart on 0:5 is relinked
    {
      op: 'relinkConnectorEnds',
      records: [
        { guid: { sessionID: 1, localID: 10 }, type: 'RECTANGLE' },
        { guid: { sessionID: 1, localID: 12 }, type: 'CONNECTOR' }
      ],
      nodeIdToGuid: {
        '0:3': { sessionID: 1, localID: 10 },
        '0:4': { sessionID: 1, localID: 11 },
        '0:5': { sessionID: 1, localID: 12 }
      }
    },
    // Error paths
    { op: 'relinkConnectorEnds', records: 'bad', nodeIdToGuid: {} },
    { op: 'relinkConnectorEnds', records: [123], nodeIdToGuid: {} },
    { op: 'relinkConnectorEnds', records: [], nodeIdToGuid: { '0:3': 'not-a-guid' } }
  ],

  // =========================================================================
  // 4. definitionSource + instanceExportAddress + snapshotInstanceGeometry on nested instances
  // =========================================================================
  [
    // 0:3 = InnerComp
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'InnerComp', width: 40, height: 20 } },
    // 0:4 = Dot inside InnerComp
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Dot', x: 5, y: 5, width: 10, height: 10 } },
    // 0:5 = OuterComp
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'OuterComp', width: 100, height: 60 } },
    // 0:6 = Frame inside OuterComp (non-instance intermediate container)
    { op: 'createNode', type: 'FRAME', parent: '0:5', overrides: { name: 'Wrap', x: 0, y: 0, width: 80, height: 40 } },
    // 0:7 = nested instance of InnerComp inside OuterComp (child 0:8 = Dot copy)
    { op: 'createInstance', componentId: '0:3', parent: '0:5' },
    // 0:9 = Label inside Wrap
    { op: 'createNode', type: 'TEXT', parent: '0:6', overrides: { name: 'Label', x: 20, y: 10, width: 60, height: 16 } },
    // 0:10 = top-level instance of OuterComp (copies: 0:11=Wrap, 0:12=Label, 0:13=nested inst, 0:14=Dot copy)
    { op: 'createInstance', componentId: '0:5', parent: '0:1' },
    // definitionSource: definition node, 1-level copy, 2-level nested copy, null, empty, missing
    { op: 'definitionSource', id: '0:4' },
    { op: 'definitionSource', id: '0:8' },
    { op: 'definitionSource', id: '0:11' },
    { op: 'definitionSource', id: '0:12' },
    { op: 'definitionSource', id: '0:13' },
    { op: 'definitionSource', id: '0:14' },
    { op: 'definitionSource', id: null },
    { op: 'definitionSource', id: '' },
    { op: 'definitionSource', id: '9:9' },
    // instanceExportAddress: self, direct child, child inside FRAME, nested instance, child inside nested instance, non-descendant, map resolver miss, mapOrParse
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:10', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:11', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:12', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:13', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:14', resolver: 'parse' },
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:3', resolver: 'parse' }, // non-descendant -> undefined
    { op: 'instanceExportAddress', ownerId: '0:3', targetId: '0:3', resolver: 'parse' }, // self with no componentId -> undefined
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:10', resolver: 'map', guids: {} }, // self resolver miss -> undefined
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:14', resolver: 'map', guids: { '0:7': { sessionID: 7, localID: 1 } } }, // second segment resolver miss -> undefined
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:14', resolver: 'mapOrParse', guids: { '0:7': { sessionID: 7, localID: 1 } } },
    // snapshotInstanceGeometry: unaddressed retained, matching retained (merged), stale retained, nested instances
    {
      op: 'snapshotInstanceGeometry',
      ownerId: '0:10',
      resolver: 'parse',
      retained: [
        { customTag: 'keep-me' },
        { guidPath: { guids: [] }, emptyPath: true },
        { guidPath: { guids: [{ sessionID: 0, localID: 7 }, { sessionID: 0, localID: 4 }] }, extraField: 42 },
        { guidPath: { guids: [{ sessionID: 9, localID: 9 }] }, stale: true }
      ]
    },
    // snapshotInstanceGeometry: duplicate address collision -> THROWS Error: Ambiguous instance geometry address
    {
      op: 'snapshotInstanceGeometry',
      ownerId: '0:10',
      resolver: 'map',
      guids: {
        '0:6': { sessionID: 1, localID: 1 },
        '0:7': { sessionID: 1, localID: 1 },
        '0:9': { sessionID: 1, localID: 2 },
        '0:4': { sessionID: 1, localID: 3 }
      }
    },
    // Error paths
    { op: 'instanceExportAddress', ownerId: '0:10', targetId: '0:11', resolver: 'bad' },
    { op: 'snapshotInstanceGeometry', ownerId: '0:10', resolver: 'parse', geometry: 'bad' }
  ],

  // =========================================================================
  // 5. definitionSource cycle + snapshotInstanceGeometry orphan child, replaced layer, and owned slot content
  // =========================================================================
  [
    // 0:3 = Card component
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'Card', width: 100, height: 100 } },
    // 0:4 = Bg rectangle
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Bg', width: 100, height: 100 } },
    // 0:5 = Slot container inside Card
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'SlotBox', width: 80, height: 40 } },
    // Create slot property on Card bound to 0:5
    { op: 'createSlotProperty', id: '0:5', propertyId: 'slot-prop-1' },
    // 0:6 = instance of Card (0:7 = Bg copy, 0:8 = SlotBox copy)
    { op: 'createInstance', componentId: '0:3', parent: '0:1' },
    // 0:9 = Orphan ellipse inside instance (no componentId -> instanceExportAddress undefined -> skipped)
    { op: 'createNode', type: 'ELLIPSE', parent: '0:6', overrides: { name: 'Orphan', x: 1, y: 2, width: 12, height: 12 } },
    // 0:10 = Replacement rectangle for Bg copy 0:7
    { op: 'createNode', type: 'RECTANGLE', parent: '0:6', overrides: { name: 'BgReplacement', width: 90, height: 90 } },
    { op: 'replaceInstanceLayer', id: '0:7', replacement: '0:10' },
    // 0:11 = Owned slot content inside SlotBox copy 0:8 (ownsSlotContent=true -> 0:8 recorded, 0:11 NOT visited!)
    { op: 'createNode', type: 'RECTANGLE', parent: '0:8', overrides: { name: 'SlotItem', width: 20, height: 20 } },
    { op: 'claimSlotContent', id: '0:8' },
    // snapshotInstanceGeometry exercises: showsReplacedLayer skip (0:10), unlinked orphan skip (0:9), ownsSlotContent stop (0:8 -> 0:11 skipped)
    { op: 'snapshotInstanceGeometry', ownerId: '0:6', resolver: 'parse' },
    // definitionSource on orphan child -> undefined
    { op: 'definitionSource', id: '0:9' },
    // definitionSource cycle: create an instance 0:12 whose child 0:13 points to itself as componentId
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'CycleInst', componentId: '0:3' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:12', overrides: { name: 'SelfRef', componentId: '0:13' } },
    { op: 'definitionSource', id: '0:13' }
  ],

  // =========================================================================
  // 6. buildAssetRefToVarGuidMap, variableAlias, variableBindingEntry (all branches + both throws)
  // =========================================================================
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
    // buildAssetRefToVarGuidMap: with version & mapped guid (10:4), without version & fallback stringToGuid (10:6), without key skipped (10:5, 10:7)
    { op: 'buildAssetRefToVarGuidMap', varIdToGuid: { '10:4': { sessionID: 99, localID: 4 } } },
    // variableAlias: key+version, key-only, local with ids map, local without ids map, missing var
    { op: 'variableAlias', variableId: '10:4' },
    { op: 'variableAlias', variableId: '10:6' },
    { op: 'variableAlias', variableId: '10:5', ids: { '10:5': { sessionID: 55, localID: 5 } } },
    { op: 'variableAlias', variableId: '10:5' },
    { op: 'variableAlias', variableId: '99:99' },
    // variableBindingEntry:
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4' }, // FLOAT, mult=1, expr=false -> ALIAS
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: 2 }, // FLOAT, mult=2 -> MULTIPLY
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: 1, expression: true }, // FLOAT, mult=1, expr=true -> MULTIPLY
    { op: 'variableBindingEntry', field: 'visible', variableId: '10:6' }, // VISIBLE -> IS_TRUTHY
    { op: 'variableBindingEntry', field: 'text', variableId: '10:4' }, // TEXT_DATA + FLOAT -> STRINGIFY
    { op: 'variableBindingEntry', field: 'text', variableId: '10:6' }, // TEXT_DATA + BOOLEAN -> STRINGIFY
    { op: 'variableBindingEntry', field: 'text', variableId: '10:5' }, // TEXT_DATA + STRING -> ALIAS
    { op: 'variableBindingEntry', field: 'fontFamily', variableId: '10:5', multiplier: 2, expression: true }, // STRING on non-TEXT_DATA -> ALIAS
    { op: 'variableBindingEntry', field: 'width' }, // undefined variableId -> clearing { variableField }
    { op: 'variableBindingEntry', field: 'width', variableId: '' }, // empty variableId -> clearing { variableField }
    { op: 'variableBindingEntry', field: 'unknownField', variableId: '10:4' }, // unknown field -> undefined
    // Thrown errors:
    { op: 'variableBindingEntry', field: 'width', variableId: '9:999' }, // Missing bound variable
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: { $num: 'NaN' } }, // Non-finite multiplier (NaN)
    { op: 'variableBindingEntry', field: 'width', variableId: '10:4', multiplier: { $num: 'Infinity' } } // Non-finite multiplier (Infinity)
  ],

  // =========================================================================
  // 7. textRunVariableEntries, overrideVariableBindingEntry, exportedVariableConsumptionEntries
  // =========================================================================
  [
    {
      op: 'addCollection',
      collection: {
        id: '10:1',
        name: 'Tokens',
        modes: [{ modeId: '10:2', name: 'Light' }],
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
        valuesByMode: { '10:2': 16 },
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
        name: 'font',
        type: 'STRING',
        collectionId: '10:1',
        valuesByMode: { '10:2': 'Inter' },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:6',
        name: 'rot',
        type: 'FLOAT',
        collectionId: '10:1',
        valuesByMode: { '10:2': 45 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:7',
        name: 'opacityPct',
        type: 'FLOAT',
        collectionId: '10:1',
        valuesByMode: { '10:2': 50 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // 0:3 = TEXT node with boundVariables, scales, AND rawNodeFields containing an unbound variableConsumptionMap entry + non-variable entry
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      overrides: {
        name: 'Title',
        text: 'Init',
        boundVariables: { fontSize: '10:4', text: '10:5', opacity: '10:7', 'fills/0/color': '10:4' },
        variableBindingScales: { fontSize: 2, opacity: 0.01 },
        source: {
          format: 'fig',
          id: null,
          orderKey: null,
          editedFields: [],
          fig: {
            rawSize: null,
            rawTransform: null,
            rawNodeFields: {
              variableConsumptionMap: {
                entries: [
                  {
                    variableField: 'WIDTH',
                    variableData: { dataType: 'ALIAS', resolvedDataType: 'FLOAT', value: { alias: { guid: { sessionID: 10, localID: 4 } } } }
                  },
                  {
                    variableField: 'HEIGHT',
                    variableData: { dataType: 'FLOAT', resolvedDataType: 'FLOAT', value: { floatValue: 10 } }
                  },
                  {
                    variableField: 'UNKNOWN_RAW_FIELD',
                    variableData: { dataType: 'ALIAS', resolvedDataType: 'FLOAT', value: { alias: { guid: { sessionID: 10, localID: 4 } } } }
                  }
                ]
              }
            },
            layout: null,
            symbolOverrides: [],
            componentPropAssignments: [],
            derivedSymbolData: [],
            derivedSymbolDataLayoutVersion: null,
            uniformScaleFactor: null
          }
        }
      }
    },
    // textRunVariableEntries:
    // - fontSize: node binds fontSize with scale=2 (fallback=2), run has scale=1 -> multiplier=1 != fallback=2 -> MULTIPLY by 1!
    // - letterSpacing: node does NOT bind letterSpacing (fallback=1), run has scale=0.5 -> MULTIPLY by 0.5
    // - lineHeight: node does NOT bind lineHeight (fallback=1), run has no scale -> multiplier=1 === fallback=1 -> plain ALIAS
    // - fontFamily: unscaled field -> plain ALIAS
    // - missing / unknown / empty: skipped
    {
      op: 'textRunVariableEntries',
      nodeId: '0:3',
      style: {
        boundVariables: {
          fontSize: '10:4',
          letterSpacing: '10:4',
          lineHeight: '10:4',
          fontFamily: '10:5',
          paragraphSpacing: '9:999',
          notATextField: '10:4'
        },
        variableBindingScales: { fontSize: 1, letterSpacing: 0.5 }
      }
    },
    // textRunVariableEntries: empty style -> []
    { op: 'textRunVariableEntries', nodeId: '0:3', style: {} },
    // 0:4 = INSTANCE with componentScale=2, bound width/opacity/rotation
    {
      op: 'createNode',
      type: 'INSTANCE',
      parent: '0:1',
      overrides: {
        name: 'ScaledInst',
        componentScale: 2,
        boundVariables: { width: '10:4', opacity: '10:7', rotation: '10:6', height: '10:4' },
        variableBindingScales: { width: 4, opacity: 0.02, rotation: 3 }
      }
    },
    // overrideVariableBindingEntry:
    { op: 'overrideVariableBindingEntry', field: 'width', targetId: '0:4', ownerId: '0:4' }, // scale 4 / componentScale 2 = 2 -> MULTIPLY 2
    { op: 'overrideVariableBindingEntry', field: 'opacity', targetId: '0:4', ownerId: '0:4' }, // scale 0.02 / 0.01 = 2 -> MULTIPLY 2
    { op: 'overrideVariableBindingEntry', field: 'rotation', targetId: '0:4', ownerId: '0:4' }, // units=1 (not componentScale!), scale 3 / 1 = 3 -> MULTIPLY 3
    { op: 'overrideVariableBindingEntry', field: 'height', targetId: '0:4', ownerId: '0:4' }, // scale undefined -> mult=1 -> ALIAS
    { op: 'overrideVariableBindingEntry', field: 'cornerRadius', targetId: '0:4', ownerId: '0:4' }, // unbound -> clearing { variableField }
    { op: 'overrideVariableBindingEntry', field: 'unknownField', targetId: '0:4', ownerId: '0:4' }, // unknown -> undefined
    // 0:5 = INSTANCE with componentScale=0 to trigger non-finite scale/0 error
    {
      op: 'createNode',
      type: 'INSTANCE',
      parent: '0:1',
      overrides: {
        name: 'ZeroScaleInst',
        componentScale: 0,
        boundVariables: { width: '10:4' },
        variableBindingScales: { width: 2 }
      }
    },
    { op: 'overrideVariableBindingEntry', field: 'width', targetId: '0:5', ownerId: '0:5' }, // throws Non-finite multiplier
    // exportedVariableConsumptionEntries:
    { op: 'exportedVariableConsumptionEntries', nodeId: '0:3' }, // includes fontSize (mult 2), text (ALIAS), opacity (0.01/0.01=1 -> ALIAS), WIDTH clearing entry from rawNodeFields
    { op: 'exportedVariableConsumptionEntries', nodeId: '0:4' } // INSTANCE with componentScale=2 -> expression=true on FLOAT fields!
  ],

  // =========================================================================
  // 8. exportedNode, applyDocumentValueBindings, applyDocumentLayoutBindings (all branches!)
  // =========================================================================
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
        variableIds: ['20:4', '20:5', '20:6', '20:7', '20:8']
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
    {
      op: 'addVariable',
      variable: {
        id: '20:8',
        name: 'col',
        type: 'COLOR',
        collectionId: '20:1',
        valuesByMode: { '20:2': { r: 1, g: 0, b: 0, a: 1 }, '20:3': { r: 0, g: 1, b: 0, a: 1 } },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // Set active mode to Compact (20:3); exportedNode must still resolve in Default (20:2) unless node has explicit variableModes!
    { op: 'setActiveMode', collectionId: '20:1', modeId: '20:3' },
    // 0:3 = TEXT node without explicit mode: exportedNode resolves Default (w=120, copy='Default Copy', vis=false, op=0.4, run fontSize=30)
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      overrides: {
        name: 'BoundText',
        width: 10,
        height: 10,
        cornerRadius: 0,
        opacity: 1,
        text: 'Stale',
        visible: true,
        boundVariables: {
          width: '20:4',
          height: '20:4',
          cornerRadius: '20:4',
          text: '20:5',
          visible: '20:6',
          opacity: '20:7'
        },
        variableBindingScales: { cornerRadius: 0.5 },
        styleRuns: [
          {
            start: 0,
            length: 5,
            style: { boundVariables: { fontSize: '20:4' }, variableBindingScales: { fontSize: 0.25 } }
          }
        ]
      }
    },
    // 0:4 = TEXT node WITH explicit variableModes = Compact (20:3), already has text='Compact Copy' (same-text skip branch)
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      overrides: {
        name: 'ExplicitModeText',
        text: 'Compact Copy',
        visible: false,
        variableModes: { '20:1': '20:3' },
        boundVariables: { text: '20:5', visible: '20:6' }
      }
    },
    // 0:5 = RECTANGLE with bound text (non-TEXT skip) and missing/color bindings
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:1',
      overrides: {
        name: 'NonTextBound',
        width: 50,
        height: 50,
        boundVariables: { text: '20:5', visible: '9:999', width: '9:999', height: '20:5', opacity: '20:7' }
      }
    },
    // 0:6 = Unbound rectangle (exportedNode returns unchanged)
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { name: 'PlainRect', width: 30, height: 40 } },
    // 0:7 = TEXT bound to FLOAT variable (tests variableText numeric stringification) + COLOR variable test
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      overrides: { name: 'NumText', text: 'old', boundVariables: { text: '20:4' } }
    },
    // exportedNode checks:
    { op: 'exportedNode', nodeId: '0:3' },
    { op: 'exportedNode', nodeId: '0:4' },
    { op: 'exportedNode', nodeId: '0:6' },
    // applyDocumentValueBindings: updates 0:3 (text + visible), updates 0:4 (visible only, text already matches), skips 0:5, updates 0:7 (text='80')
    { op: 'applyDocumentValueBindings', nodeIds: ['0:3', '0:4', '0:5', '0:6', '0:7'] },
    // applyDocumentLayoutBindings:
    // - 0:3 is in savedSizeNodes (width & height skipped!), cornerRadius keeps declaration scale 0.5 -> 40, opacity -> 0.9
    // - 0:5 has missing width, non-number height, opacity -> 0.9
    {
      op: 'applyDocumentLayoutBindings',
      savedSizeNodes: ['0:3'],
      nodeIds: ['0:3', '0:5', '0:6'],
      layoutScales: { '0:3': 2, '0:5': 1.5 }
    }
  ],

  // =========================================================================
  // 9. applyDocumentLayoutBindings with INSTANCE sizesOverridden (self & descendants)
  // =========================================================================
  [
    {
      op: 'addCollection',
      collection: {
        id: '21:1',
        name: 'Dims',
        modes: [{ modeId: '21:2', name: 'M' }],
        defaultModeId: '21:2',
        variableIds: ['21:3']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '21:3',
        name: 'v',
        type: 'FLOAT',
        collectionId: '21:1',
        valuesByMode: { '21:2': 100 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // 0:3 = Component with child 0:4
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'BoxComp', width: 50, height: 50 } },
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:3',
      overrides: { name: 'Inner', width: 20, height: 20, boundVariables: { width: '21:3', height: '21:3' } }
    },
    // 0:5 = Instance of BoxComp (0:6 = Inner copy)
    { op: 'createInstance', componentId: '0:3', parent: '0:1' },
    // Bind width & height on instance 0:5, and mark width overridden on self (0:5) and height overridden on descendant (0:6)
    {
      op: 'updateNode',
      id: '0:5',
      changes: {
        width: 77,
        boundVariables: { width: '21:3', height: '21:3' },
        instanceOverrides: {
          self: { $map: [['width', 77]] },
          descendants: { $map: [['0:6', { $map: [['height', 33]] }]] }
        }
      }
    },
    { op: 'updateNode', id: '0:6', changes: { height: 33 } },
    // Now applyDocumentLayoutBindings on [0:5, 0:6]:
    // - 0:5.width is overridden (stays 77), 0:5.height is NOT overridden (becomes 100 * 2 = 200)
    // - 0:6.height is overridden (stays 33), 0:6.width is NOT overridden (becomes 100)
    {
      op: 'applyDocumentLayoutBindings',
      savedSizeNodes: [],
      nodeIds: ['0:5', '0:6'],
      layoutScales: { '0:5': 2 }
    }
  ],

  // =========================================================================
  // 10. linkImportedInstanceChildren (scoped vs unscoped, overrideKey, positional, incompatible, nested INSTANCE, existing componentId)
  // =========================================================================
  [
    // 0:3 = SubComp
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'SubComp' } },
    // 0:4 = SubRect inside SubComp
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'SubRect' } },
    // 0:5 = Btn component
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'Btn', width: 100, height: 40 } },
    // 0:6 = Frame inside Btn with overrideKey='k-wrap'
    { op: 'createNode', type: 'FRAME', parent: '0:5', overrides: { name: 'Wrap', overrideKey: 'k-wrap' } },
    // 0:7 = Text inside Wrap (no overrideKey -> positional)
    { op: 'createNode', type: 'TEXT', parent: '0:6', overrides: { name: 'Lbl', text: 'Click' } },
    // 0:8 = Nested INSTANCE of SubComp inside Btn with overrideKey='k-sub'
    { op: 'createNode', type: 'INSTANCE', parent: '0:5', overrides: { name: 'SubSlot', componentId: '0:3', overrideKey: 'k-sub' } },
    // 0:9 = Instance #1 of Btn (reordered children: SubSlot first, then Wrap; plus SubSlot has child SubRect)
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'BtnInst1', componentId: '0:5' } },
    // 0:10 = nested INSTANCE copy inside BtnInst1 (overrideKey='k-sub')
    { op: 'createNode', type: 'INSTANCE', parent: '0:9', overrides: { name: 'SubSlotCopy', componentId: '0:3', overrideKey: 'k-sub' } },
    // 0:11 = child of nested INSTANCE copy (linked by outer loop for 0:10, NOT by 0:9)
    { op: 'createNode', type: 'RECTANGLE', parent: '0:10', overrides: { name: 'SubRectCopy' } },
    // 0:12 = Frame copy inside BtnInst1 (overrideKey='k-wrap')
    { op: 'createNode', type: 'FRAME', parent: '0:9', overrides: { name: 'WrapCopy', overrideKey: 'k-wrap' } },
    // 0:13 = Text copy inside WrapCopy (no overrideKey -> positional match with 0:7)
    { op: 'createNode', type: 'TEXT', parent: '0:12', overrides: { name: 'LblCopy', text: 'Old' } },
    // 0:14 = Instance #2 of Btn with incompatible remaining types (ELLIPSE instead of FRAME) -> Pass 2 skips
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'BtnInst2', componentId: '0:5' } },
    { op: 'createNode', type: 'ELLIPSE', parent: '0:14', overrides: { name: 'WrongType', overrideKey: 'k-wrap' } }, // same overrideKey, wrong type -> Pass 1 skips, Pass 2 incompatible
    // 0:15 = Instance #3 with dangling componentId -> skipped
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'DanglingInst', componentId: '9:99' } },
    // Scoped link on only ['0:9'] first -> 0:10 gets sourceComponentId='0:8', 0:12 gets componentId='0:6', 0:13 gets '0:7', but 0:11 NOT linked yet!
    { op: 'linkImportedInstanceChildren', instanceIds: ['0:9'] },
    // Unscoped link -> now 0:10 links 0:11 to 0:4, and 0:14/0:15 safely skip
    { op: 'linkImportedInstanceChildren' }
  ],

  // =========================================================================
  // 11. syncSourceLayers + reconcileLiveComponentEdits (nested instances, protected overrides, preserveSourceMetadata)
  // =========================================================================
  [
    // 0:3 = InnerComp
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'InnerComp' } },
    // 0:4 = InnerText inside InnerComp
    { op: 'createNode', type: 'TEXT', parent: '0:3', overrides: { name: 'InnerText', text: 'Base', opacity: 1 } },
    // 0:5 = OuterComp
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'OuterComp' } },
    // 0:6 = nested instance of InnerComp inside OuterComp (0:7 = InnerText copy)
    { op: 'createInstance', componentId: '0:3', parent: '0:5' },
    // 0:8 = top-level instance of OuterComp (0:9 = nested inst copy, 0:10 = InnerText copy)
    { op: 'createInstance', componentId: '0:5', parent: '0:1' },
    // 0:11 = standalone rect (syncSourceLayers -> [])
    { op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { name: 'Alone' } },
    // syncSourceLayers: standalone, top-level instance, nested instance, leaf inside nested instance
    { op: 'syncSourceLayers', targetId: '0:11' },
    { op: 'syncSourceLayers', targetId: '0:8' },
    { op: 'syncSourceLayers', targetId: '0:9' },
    { op: 'syncSourceLayers', targetId: '0:10' },
    // Protect opacity on 0:10 via owner 0:8's instanceOverrides, and edit both text and opacity on source layer 0:7 (and 0:4)
    {
      op: 'updateNode',
      id: '0:8',
      changes: {
        instanceOverrides: {
          self: { $map: [] },
          descendants: { $map: [['0:10', { $map: [['opacity', 0.25]] }]] }
        }
      }
    },
    { op: 'updateNode', id: '0:10', changes: { opacity: 0.25 } },
    { op: 'updateNode', id: '0:7', changes: { text: 'Live Edited', opacity: 0.8 } },
    // Also create a direct instance of InnerComp (0:12, child 0:13) and edit 0:4
    { op: 'createInstance', componentId: '0:3', parent: '0:1' },
    { op: 'updateNode', id: '0:4', changes: { text: 'Inner Live' } },
    // reconcileLiveComponentEdits on [0:8, 0:9, 0:10, 0:12, 0:13]:
    // - 0:10 gets text='Live Edited', keeps opacity=0.25 (protected by override!)
    // - 0:13 gets text='Inner Live'
    { op: 'reconcileLiveComponentEdits', nodeIds: ['0:8', '0:9', '0:10', '0:12', '0:13'] }
  ],

  // =========================================================================
  // 12. linkComponentPropertyValues + resolveVariantPropertyValues (all branches)
  // =========================================================================
  [
    // 0:3 = IconA component
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'IconA' } },
    // 0:4 = IconB component
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'IconB' } },
    // 0:5 = ButtonSet (COMPONENT_SET) with VARIANT, INSTANCE_SWAP (mapped & unmapped), TEXT defs
    {
      op: 'createNode',
      type: 'COMPONENT_SET',
      parent: '0:1',
      overrides: {
        name: 'ButtonSet',
        componentPropertyDefinitions: [
          { id: 'def1', name: 'Size', type: 'VARIANT', defaultValue: 'md' },
          { id: 'def2', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: 'src-icon-a' },
          { id: 'def3', name: 'MissingIcon', type: 'INSTANCE_SWAP', defaultValue: 'src-missing' },
          { id: 'def4', name: 'Label', type: 'TEXT', defaultValue: 'src-icon-a' }
        ]
      }
    },
    // 0:6 = Variant COMPONENT inside ButtonSet
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:5',
      overrides: {
        name: 'Size=lg',
        variantPropSpecs: [
          { propDefId: 'def1', value: 'lg' },
          { propDefId: 'unknownDef', value: 'x' }
        ]
      }
    },
    // 0:7 = Standalone COMPONENT (parent is CANVAS, not COMPONENT_SET) with variantPropSpecs -> skipped
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:1',
      overrides: {
        name: 'NotInSet',
        variantPropSpecs: [{ propDefId: 'def1', value: 'sm' }]
      }
    },
    // 0:8 = INSTANCE with INSTANCE_SWAP + TEXT assignments
    {
      op: 'createNode',
      type: 'INSTANCE',
      parent: '0:1',
      overrides: {
        name: 'UseBtn',
        componentId: '0:6',
        componentPropertyAssignments: {
          def2: 'src-icon-b',
          def3: 'src-missing',
          def4: 'src-icon-a',
          externalSwap: 'src-icon-a'
        }
      }
    },
    // Unseeded linkComponentPropertyValues (scans graph): rewrites def2 defaultValue -> '0:3', def2 assignment -> '0:4'; leaves def3, def4, externalSwap alone
    {
      op: 'linkComponentPropertyValues',
      sources: { 'src-icon-a': '0:3', 'src-icon-b': '0:4' },
      nodeIds: ['0:5', '0:8']
    },
    // Seeded linkComponentPropertyValues with definitionTypes containing externalSwap -> rewrites externalSwap assignment -> '0:3'
    {
      op: 'linkComponentPropertyValues',
      sources: { 'src-icon-a': '0:3' },
      nodeIds: ['0:8'],
      definitionTypes: { externalSwap: 'INSTANCE_SWAP', def4: 'TEXT' }
    },
    // resolveVariantPropertyValues: resolves 0:6, skips 0:3 (empty specs), skips 0:7 (parent not COMPONENT_SET), skips 0:8 (not COMPONENT)
    {
      op: 'resolveVariantPropertyValues',
      nodeIds: ['0:6', '0:3', '0:7', '0:8']
    },
    // Error path: missing sources
    { op: 'linkComponentPropertyValues', nodeIds: [] }
  ],

  // =========================================================================
  // 13. syncInstancesOfReplacingComponents (no replacing -> false, nested depth sorting -> true, cycle safety)
  // =========================================================================
  [
    // 0:3 = Inner component
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'Inner' } },
    // 0:4 = Box inside Inner
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Box', width: 20, height: 20 } },
    // 0:5 = Middle component containing instance of Inner with a replaced layer
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'Middle' } },
    // 0:6 = instance of Inner inside Middle (0:7 = Box copy)
    { op: 'createInstance', componentId: '0:3', parent: '0:5' },
    // 0:8 = Replacement ellipse inside 0:6
    { op: 'createNode', type: 'ELLIPSE', parent: '0:6', overrides: { name: 'Replacement', width: 30, height: 30 } },
    { op: 'replaceInstanceLayer', id: '0:7', replacement: '0:8' },
    // 0:9 = Outer component containing instance of Middle
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'Outer' } },
    // 0:10 = instance of Middle inside Outer (copies 0:6, 0:7, 0:8...)
    { op: 'createInstance', componentId: '0:5', parent: '0:9' },
    // Top-level instances: create Outer instance first, Middle instance second, Inner instance third
    // (find their IDs dynamically? No, deterministic! Let's check: createInstance 0:5 -> 0:10(inst), 0:11(0:6 copy), 0:12(0:7 hidden), 0:13(0:8 replacement))
    { op: 'createInstance', componentId: '0:9', parent: '0:1' }, // 0:13 = top-level Outer instance
    { op: 'createInstance', componentId: '0:5', parent: '0:1' }, // 0:17 = top-level Middle instance
    { op: 'createInstance', componentId: '0:3', parent: '0:1' }, // 0:20 = top-level Inner instance (does NOT replace)
    // First call on only Inner instance -> false
    { op: 'syncInstancesOfReplacingComponents', nodeIds: ['0:20', '0:3'] },
    // Call with Outer instance BEFORE Middle instance + nested instance 0:6 (skipped because owningInstance) -> sorts depth and syncs both, returns true
    { op: 'syncInstancesOfReplacingComponents', nodeIds: ['0:13', '0:17', '0:6', '0:20'] }
  ],

  // =========================================================================
  // 14. syncInstancesOfReplacingComponents: self-referencing component cycle
  // =========================================================================
  [
    // 0:3 = CycleComp containing an INSTANCE pointing back to 0:3
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'CycleComp' } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:3', overrides: { name: 'SelfInst', componentId: '0:3' } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'TopCycleInst', componentId: '0:3' } },
    { op: 'createNode', type: 'INSTANCE', parent: '0:1', overrides: { name: 'NullCompInst', componentId: null } },
    { op: 'syncInstancesOfReplacingComponents', nodeIds: ['0:5', '0:6'] }
  ],

  // =========================================================================
  // 15. applyDocumentPaintBindings (fills, strokes, recordWrittenBoundPaints cache, copiesComponentPaints true vs false)
  // =========================================================================
  [
    {
      op: 'addCollection',
      collection: {
        id: '30:1',
        name: 'Palette',
        modes: [
          { modeId: '30:2', name: 'Light' },
          { modeId: '30:3', name: 'Dark' }
        ],
        defaultModeId: '30:2',
        variableIds: ['30:4', '30:5', '30:6']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '30:4',
        name: 'bg',
        type: 'COLOR',
        collectionId: '30:1',
        valuesByMode: {
          '30:2': { r: 1, g: 0, b: 0, a: 1 },
          '30:3': { r: 0, g: 0, b: 1, a: 0.5 }
        },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '30:5',
        name: 'border',
        type: 'COLOR',
        collectionId: '30:1',
        valuesByMode: {
          '30:2': { r: 0, g: 1, b: 0, a: 1 },
          '30:3': { r: 1, g: 1, b: 0, a: 0.8 }
        },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '30:6',
        name: 'w',
        type: 'FLOAT',
        collectionId: '30:1',
        valuesByMode: { '30:2': 40, '30:3': 80 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // 0:3 = standalone rect with stale fill & stroke colors bound to 30:4, 30:5, plus non-paint binding width=30:6
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:1',
      overrides: {
        name: 'BoundPaintRect',
        fills: [{ type: 'SOLID', color: { r: 0.5, g: 0.5, b: 0.5, a: 1 }, opacity: 1, visible: true }],
        strokes: [{ type: 'SOLID', color: { r: 0.2, g: 0.2, b: 0.2, a: 1 }, opacity: 1, weight: 2, align: 'INSIDE', visible: true }],
        boundVariables: { 'fills/0/color': '30:4', 'strokes/0/color': '30:5', width: '30:6' }
      }
    },
    // First apply: shownPaintBindings updates fills (to red) & strokes (to green), and recordWrittenBoundPaints records appliedColors
    { op: 'applyDocumentPaintBindings', nodeIds: ['0:3'] },
    // Manually tweak fill color without changing variable; second apply must NOT overwrite because appliedColors vouches for it!
    {
      op: 'updateNode',
      id: '0:3',
      changes: {
        fills: [{ type: 'SOLID', color: { r: 0.9, g: 0.1, b: 0.9, a: 1 }, opacity: 1, visible: true }]
      }
    },
    { op: 'applyDocumentPaintBindings', nodeIds: ['0:3'] },
    // 0:4 = Component with child 0:5 having bound fill 30:4 (already red)
    { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'ChipComp' } },
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:4',
      overrides: {
        name: 'ChipBg',
        fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
        boundVariables: { 'fills/0/color': '30:4' }
      }
    },
    // 0:6 = Instance #1 of ChipComp in Dark mode (30:3), child 0:7 does NOT override fills -> copiesComponentPaints=true -> becomes blue (0,0,1,0.5)
    { op: 'createInstance', componentId: '0:4', parent: '0:1', overrides: { variableModes: { '30:1': '30:3' } } },
    // 0:8 = Instance #2 of ChipComp in Dark mode (30:3), child 0:9 overrides fills -> copiesComponentPaints=false
    { op: 'createInstance', componentId: '0:4', parent: '0:1', overrides: { variableModes: { '30:1': '30:3' } } },
    {
      op: 'updateNode',
      id: '0:8',
      changes: {
        instanceOverrides: {
          self: { $map: [] },
          descendants: {
            $map: [
              [
                '0:9',
                {
                  $map: [
                    [
                      'fills',
                      [{ type: 'SOLID', color: { r: 0.3, g: 0.3, b: 0.3, a: 1 }, opacity: 1, visible: true }]
                    ]
                  ]
                }
              ]
            ]
          }
        }
      }
    },
    {
      op: 'updateNode',
      id: '0:9',
      changes: {
        fills: [{ type: 'SOLID', color: { r: 0.3, g: 0.3, b: 0.3, a: 1 }, opacity: 1, visible: true }]
      }
    },
    // Record applied on 0:9 first so shownPaintBindings skips it, then test copiesComponentPaints on both 0:7 and 0:9
    { op: 'applyDocumentPaintBindings', nodeIds: ['0:7', '0:9'] }
  ],

  // =========================================================================
  // 16. applyDocumentMetadata (undefined/null no-op, pluginData, rawNodeFields, annotationCategories presets/custom/no-id, enabledLibraries valid/invalid, error)
  // =========================================================================
  [
    // Undefined document -> no-op, root.source.format remains null
    { op: 'applyDocumentMetadata' },
    { op: 'applyDocumentMetadata', document: null },
    // Minimal document (no pluginData, no strokeJoin/strokeWeight, no categories)
    { op: 'applyDocumentMetadata', document: {} },
    // Rich document with pluginData, strokeJoin/strokeWeight, all annotation category variants, and enabledLibraries (valid + invalid entries)
    {
      op: 'applyDocumentMetadata',
      document: {
        strokeJoin: 'ROUND',
        strokeWeight: 2,
        pluginData: [
          { pluginID: 'other-plugin', key: 'k1', value: 'v1' },
          {
            pluginID: 'pairdraw',
            key: 'enabledLibraries',
            value: JSON.stringify([
              { libraryId: 'lib-1', revisionId: 'rev-1', enabled: true },
              { libraryId: 'lib-2', revisionId: 'rev-2', enabled: false },
              { libraryId: 'lib-3', revisionId: 'rev-3', enabled: 'yes' },
              { libraryId: 'lib-4', revisionId: 'rev-4' },
              { libraryId: 123, revisionId: 'bad' },
              'not-an-object'
            ])
          }
        ],
        annotationCategories: {
          version: 1,
          items: [
            { id: { sessionID: 1, localID: 1 }, preset: 'ACCESSIBILITY' },
            { id: { sessionID: 1, localID: 2 }, preset: 'DEVELOPMENT' },
            { id: { sessionID: 1, localID: 3 }, preset: 'UNKNOWN_PRESET' },
            {
              id: { sessionID: 1, localID: 4 },
              preset: 'NONE',
              custom: {
                label: 'Review',
                color: 'RED',
                customColor: { r: 0.9, g: 0.1, b: 0.2, a: 1 }
              }
            },
            {
              id: { sessionID: 1, localID: 5 },
              custom: { label: 'Fallback', color: 'NOT_A_COLOR' }
            },
            { preset: 'CONTENT' } // no id -> skipped
          ]
        }
      }
    },
    // Invalid JSON in enabledLibraries -> safely ignored (existing enabledLibraries kept)
    {
      op: 'applyDocumentMetadata',
      document: {
        strokeJoin: 'MITER',
        pluginData: [{ pluginID: 'pairdraw', key: 'enabledLibraries', value: '{not-json' }]
      }
    },
    // Error path: document not an object
    { op: 'applyDocumentMetadata', document: 123 }
  ]
]

// =========================================================================
// 15..19. Real `.fig` fixture snapshots loaded via `loadSnapshot`
// =========================================================================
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
  boundVariables?: Record<string, string>
  variantPropSpecs?: unknown[]
  componentPropertyDefinitions?: unknown[]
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
  const ops: unknown[] = [{ op: 'loadSnapshot', rootId, nodes }]

  // Seed variables for any boundVariables referenced in the snapshot so binding ops run non-trivially
  const boundVarTypes = new Map<string, 'FLOAT' | 'STRING' | 'BOOLEAN' | 'COLOR'>()
  for (const node of nodes) {
    for (const [field, varId] of Object.entries(node.boundVariables ?? {})) {
      if (boundVarTypes.has(varId)) continue
      if (field === 'text' || field === 'fontFamily' || field === 'fontStyle') boundVarTypes.set(varId, 'STRING')
      else if (field === 'visible') boundVarTypes.set(varId, 'BOOLEAN')
      else if (field.includes('color')) boundVarTypes.set(varId, 'COLOR')
      else boundVarTypes.set(varId, 'FLOAT')
    }
  }
  if (boundVarTypes.size > 0) {
    const varIds = [...boundVarTypes.keys()]
    ops.push({
      op: 'addCollection',
      collection: {
        id: '900:1',
        name: 'FixtureVars',
        modes: [
          { modeId: '900:2', name: 'Default' },
          { modeId: '900:3', name: 'Alt' }
        ],
        defaultModeId: '900:2',
        variableIds: varIds
      }
    })
    let idx = 0
    for (const [varId, type] of boundVarTypes) {
      idx++
      const valuesByMode =
        type === 'STRING'
          ? { '900:2': `val-${idx}`, '900:3': `alt-${idx}` }
          : type === 'BOOLEAN'
            ? { '900:2': true, '900:3': false }
            : type === 'COLOR'
              ? { '900:2': { r: 0.2, g: 0.4, b: 0.8, a: 1 }, '900:3': { r: 0.8, g: 0.2, b: 0.2, a: 1 } }
              : { '900:2': 12 + idx, '900:3': 24 + idx }
      ops.push({
        op: 'addVariable',
        variable: {
          id: varId,
          name: `v_${idx}`,
          type,
          collectionId: '900:1',
          valuesByMode,
          description: '',
          hiddenFromPublishing: false,
          ...(idx === 1 ? { key: `fk-${idx}`, version: '1' } : {})
        }
      })
    }
    ops.push({ op: 'setActiveMode', collectionId: '900:1', modeId: '900:3' })
  }

  ops.push({ op: 'buildComponentPropIndex' })
  ops.push({ op: 'buildAssetRefToVarGuidMap' })

  const byId = new Map(nodes.map((n) => [n.id, n]))
  let layoutChecks = 0
  let instChecks = 0
  let boundChecks = 0
  const boundNodeIds: string[] = []
  const variantIds: string[] = []
  const instIds: string[] = []

  for (const node of nodes) {
    if ((node.layoutMode === 'HORIZONTAL' || node.layoutMode === 'VERTICAL') && layoutChecks < 6) {
      ops.push({ op: 'fillsOwnSizingAxis', id: node.id, field: 'stackPrimarySizing' })
      ops.push({ op: 'fillsOwnSizingAxis', id: node.id, field: 'stackCounterSizing' })
      layoutChecks++
    }
    if (node.type === 'INSTANCE') {
      instIds.push(node.id)
      if (instChecks < 4) {
        ops.push({ op: 'definitionSource', id: node.id })
        ops.push({ op: 'syncSourceLayers', targetId: node.id })
        ops.push({ op: 'instanceExportAddress', ownerId: node.id, targetId: node.id, resolver: 'parse' })
        const firstChild = (node.childIds ?? []).find((cid) => byId.has(cid))
        if (firstChild) {
          ops.push({ op: 'definitionSource', id: firstChild })
          ops.push({ op: 'syncSourceLayers', targetId: firstChild })
          ops.push({ op: 'instanceExportAddress', ownerId: node.id, targetId: firstChild, resolver: 'parse' })
        }
        ops.push({ op: 'snapshotInstanceGeometry', ownerId: node.id, resolver: 'parse' })
        ops.push({ op: 'exportedNode', nodeId: node.id })
        instChecks++
      }
    }
    if (node.boundVariables && Object.keys(node.boundVariables).length > 0 && boundChecks < 4) {
      boundNodeIds.push(node.id)
      ops.push({ op: 'exportedNode', nodeId: node.id })
      ops.push({ op: 'exportedVariableConsumptionEntries', nodeId: node.id })
      boundChecks++
    }
    if (node.type === 'COMPONENT' && (node.variantPropSpecs?.length ?? 0) > 0) {
      variantIds.push(node.id)
    }
  }

  if (boundNodeIds.length > 0) {
    ops.push({ op: 'applyDocumentValueBindings', nodeIds: boundNodeIds })
    ops.push({ op: 'applyDocumentLayoutBindings', savedSizeNodes: [], nodeIds: boundNodeIds })
    ops.push({ op: 'applyDocumentPaintBindings', nodeIds: boundNodeIds })
  }
  if (variantIds.length > 0) {
    ops.push({ op: 'resolveVariantPropertyValues', nodeIds: variantIds })
  }
  if (instIds.length > 0) {
    ops.push({ op: 'syncInstancesOfReplacingComponents', nodeIds: instIds.slice(0, 6) })
  }

  scripts.push(ops)
}

writeFileSync(OUT, `${scripts.map(line).join('\n')}\n`)
console.log(`Wrote ${scripts.length} scripts to ${OUT}`)
