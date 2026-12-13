/**
 * Builds `rust/fig-graph-rs/inputs.jsonl` (packed to inputs.jsonl.gz by recordings.sh when over 50 MB) for `fig-graph-rs`:
 * - Hand-written scripts reaching every branch and thrown error of all 21 (later 23) ops.
 * - Real `.fig` fixture snapshots loaded via `loadSnapshot` with seeded variables for their
 *   bound variables so binding, geometry, linkage, and component ops run on real nodes.
 *
 * Fresh graph IDs: `0:0` = DOCUMENT, `0:1` = Page 1 (CANVAS), `0:2` = internal/library page,
 * so the first `createNode` returns `0:3`.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

import { parseFigBuffer } from '../../../packages/fig/src/archive.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { interpScripts } from './interp-inputs.ts'

const ROOT = resolve(import.meta.dirname, '../../..')
const FIXTURES_DIR = resolve(ROOT, 'rust/parity/scene-graph/types/fixtures')
const OUT = resolve(import.meta.dirname, '../../fig-graph-rs/inputs.jsonl')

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
  ],

  // =========================================================================
  // 16. sceneNodeToKiwi: all basic node types, paints (incl. mesh/image/gradient), strokes,
  //     corner radii, masks, effects, layoutGrids, guides, annotations, measurements, status,
  //     exportSettings, librarySource, pluginRelaunchData
  // =========================================================================
  [
    // 0:3 = rich FRAME with fills (SOLID, GRADIENT_LINEAR, IMAGE, MESH), strokes, effects, layoutGrids, guides, annotations, measurements, status, exportSettings, librarySource, pluginRelaunchData
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:1',
      overrides: {
        name: 'RichFrame',
        x: 10,
        y: 20,
        width: 320,
        height: 240,
        opacity: 0.9,
        blendMode: 'MULTIPLY',
        clipsContent: true,
        overflowDirection: 'VERTICAL',
        scrollBehavior: 'FIXED',
        locked: true,
        autoRename: false,
        cornerRadius: 12,
        independentCorners: true,
        topLeftRadius: 8,
        topRightRadius: 12,
        bottomLeftRadius: 4,
        bottomRightRadius: 16,
        cornerSmoothing: 0.6,
        independentStrokeWeights: true,
        borderTopWeight: 1,
        borderRightWeight: 2,
        borderBottomWeight: 3,
        borderLeftWeight: 4,
        strokeCap: 'ROUND',
        strokeJoin: 'BEVEL',
        strokeMiterLimit: 10,
        horizontalConstraint: 'CENTER',
        verticalConstraint: 'SCALE',
        fills: [
          { type: 'SOLID', color: { r: 0.1, g: 0.2, b: 0.3, a: 1 }, opacity: 1, visible: true },
          {
            type: 'GRADIENT_LINEAR',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 0.8,
            visible: true,
            gradientStops: [
              { color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 },
              { color: { r: 0, g: 0, b: 1, a: 1 }, position: 1 }
            ],
            gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
          },
          {
            type: 'IMAGE',
            color: { r: 1, g: 1, b: 1, a: 1 },
            opacity: 1,
            visible: true,
            imageHash: '0102030405060708',
            imageScaleMode: 'CROP',
            imageRotation: 90,
            filters: { exposure: 0.2, contrast: 0.5, saturation: -0.1 }
          },
          {
            type: 'MESH',
            color: { r: 0.5, g: 0.5, b: 0.5, a: 1 },
            opacity: 1,
            visible: true,
            meshColumns: 1,
            meshRows: 1,
            meshPoints: [
              { position: { x: 0, y: 0 }, color: { r: 1, g: 0, b: 0, a: 1 } },
              { position: { x: 1, y: 0 }, color: { r: 0, g: 1, b: 0, a: 1 } },
              { position: { x: 0, y: 1 }, color: { r: 0, g: 0, b: 1, a: 1 } },
              { position: { x: 1, y: 1 }, color: { r: 1, g: 1, b: 0, a: 1 } }
            ]
          }
        ],
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 1,
            visible: true,
            weight: 2,
            align: 'INSIDE',
            dashPattern: [4, 2]
          }
        ],
        effects: [
          {
            type: 'DROP_SHADOW',
            color: { r: 0, g: 0, b: 0, a: 0.25 },
            offset: { x: 0, y: 4 },
            radius: 8,
            spread: 1,
            visible: true,
            showShadowBehindNode: true
          },
          {
            type: 'LAYER_BLUR',
            color: { r: 0, g: 0, b: 0, a: 0 },
            offset: { x: 0, y: 0 },
            radius: 4,
            spread: 0,
            visible: true
          },
          {
            type: 'NOISE',
            color: { r: 1, g: 1, b: 1, a: 1 },
            visible: true,
            noise: { noiseType: 'DUOTONE', noiseSize: { x: 2, y: 2 }, density: 0.5, seed: 42 }
          },
          {
            type: 'NOISE',
            color: { r: 0.2, g: 0.3, b: 0.4, a: 1 },
            visible: true,
            noise: { noiseType: 'MULTITONE', noiseSize: { x: 3, y: 3 }, density: 0.7, opacity: 0.4 }
          },
          {
            type: 'TEXTURE',
            color: { r: 0, g: 0, b: 0, a: 1 },
            radius: 6,
            visible: true,
            texture: { noiseSize: { x: 4, y: 4 }, clipToShape: true, seed: 7 }
          }
        ],
        layoutGrids: [
          { pattern: 'COLUMNS', count: 12, gutterSize: 16, offset: 24, alignment: 'STRETCH', visible: true },
          { pattern: 'GRID', sectionSize: 8, visible: true }
        ],
        guides: [
          { id: 'g1', axis: 'x', position: 40 },
          { id: 'g2', axis: 'y', position: 80, figGuid: { sessionID: 1, localID: 55 } }
        ],
        annotations: [
          { label: 'Note', labelMarkdown: '**Note**', properties: ['fills', 'width'], categoryId: '1:9' }
        ],
        measurements: [
          {
            id: '1:50',
            fromNodeId: '0:3',
            toNodeId: '0:4',
            fromNodeSide: 'RIGHT',
            toSameSide: false,
            innerOffsetRelative: 0.5,
            outerOffsetFixed: 16,
            freeText: '16px'
          }
        ],
        status: 'ready-for-dev',
        exportSettings: [{ scale: 2, format: 'png' }, { scale: 1, format: 'jpg', quality: 80 }],
        librarySource: {
          identity: { assetKey: 'k-1', libraryId: 'lib-1', revisionId: 'r-1' },
          sourceNodeId: null,
          readOnly: false
        },
        pluginRelaunchData: [{ pluginId: 'p1', command: 'open', message: 'Edit', isDeleted: false }]
      }
    },
    // 0:4..0:12 = diverse child node types inside 0:3
    { op: 'createNode', type: 'ELLIPSE', parent: '0:3', overrides: { name: 'Arc', width: 50, height: 50, arcData: { startingAngle: 0, endingAngle: 3.14, innerRadius: 0.5 } } },
    { op: 'createNode', type: 'STAR', parent: '0:3', overrides: { name: 'Star', pointCount: 6, starInnerRadius: 0.4 } },
    { op: 'createNode', type: 'POLYGON', parent: '0:3', overrides: { name: 'Hex', pointCount: 6 } },
    { op: 'createNode', type: 'BOOLEAN_OPERATION', parent: '0:3', overrides: { name: 'Xor', booleanOperation: 'EXCLUDE' } },
    { op: 'createNode', type: 'GROUP', parent: '0:3', overrides: { name: 'Grp' } },
    { op: 'createNode', type: 'SECTION', parent: '0:3', overrides: { name: 'Sec', status: 'completed' } },
    { op: 'createNode', type: 'SLICE', parent: '0:3', overrides: { name: 'Slice' } },
    { op: 'createNode', type: 'SCRIPT', parent: '0:3', overrides: { name: 'ScriptLayer' } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'MaskRect', isMask: true, maskType: 'VECTOR', maskIsOutline: true } },
    { op: 'sceneNodeToKiwi', id: '0:3', localIdStart: 200 },
    // Error paths
    { op: 'sceneNodeToKiwi', id: '9:99' },
    { op: 'sceneNodeToKiwi', id: '0:3', parentGuid: 'bad' }
  ],

  // =========================================================================
  // 17. sceneNodeToKiwi: TEXT (styleRuns, textParagraphs, fontFeatures, fontVariations,
  //     decorations, derivedTextGlyphs + fontDigestMap) + VECTOR (vectorNetwork + geometry)
  // =========================================================================
  [
    {
      op: 'addCollection',
      collection: {
        id: '10:1',
        name: 'TextVars',
        modes: [{ modeId: '10:2', name: 'Default' }],
        defaultModeId: '10:2',
        variableIds: ['10:3']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '10:3',
        name: 'RunSize',
        type: 'FLOAT',
        collectionId: '10:1',
        valuesByMode: { '10:2': 20 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // 0:3 = rich TEXT node
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:1',
      overrides: {
        name: 'RichText',
        width: 200,
        height: 80,
        text: 'Hello\nWorld\nItem',
        fontFamily: 'Inter',
        fontSize: 16,
        fontWeight: 500,
        italic: false,
        textAutoResize: 'TRUNCATE',
        maxLines: 2,
        leadingTrim: 'CAP_HEIGHT',
        lineHeight: { value: 150, unit: 'PERCENT' },
        letterSpacing: { value: 0.5, unit: 'PIXELS' },
        textCase: 'UPPER',
        textDecoration: 'UNDERLINE',
        textDecorationStyle: 'WAVY',
        textDecorationThickness: 2,
        textUnderlineOffset: 3,
        textDecorationSkipInk: false,
        textDecorationFills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
        paragraphSpacing: 8,
        paragraphIndent: 12,
        listSpacing: 4,
        hangingList: true,
        opticalSizeFromFontSize: false,
        fontVariations: [{ axis: 'wght', value: 650 }],
        fontFeatures: [
          { tag: 'LIGA', enabled: false },
          { tag: 'SMCP', enabled: true },
          { tag: 'SS01', enabled: true },
          { tag: 'KERN', enabled: false }
        ],
        textParagraphs: [
          { listType: 'NONE', indentation: 0, paragraphSpacing: 10 },
          { listType: 'ORDERED', indentation: 1 },
          { listType: 'UNORDERED', indentation: 1 }
        ],
        styleRuns: [
          {
            start: 0,
            length: 5,
            style: {
              fontWeight: 700,
              italic: true,
              fontSize: 18,
              hyperlink: { type: 'URL', value: 'https://example.com' },
              textStyleId: '1:88',
              fillStyleId: null,
              boundVariables: { fontSize: '10:3' }
            }
          }
        ],
        derivedTextGlyphs: [
          {
            commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
            x: 0,
            y: 14,
            fontSize: 16,
            firstCharacter: 0,
            advance: 10
          }
        ]
      }
    },
    // 0:4 = VECTOR node with vectorNetwork, fillGeometry, strokeGeometry
    {
      op: 'createNode',
      type: 'VECTOR',
      parent: '0:1',
      overrides: {
        name: 'Vec',
        width: 100,
        height: 100,
        vectorNetwork: {
          vertices: [
            { x: 0, y: 0, handleMirroring: 'ANGLE', strokeCap: 'ROUND', cornerRadius: 4 },
            { x: 100, y: 0 },
            { x: 100, y: 100 }
          ],
          segments: [
            { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
            { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
            { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
          ],
          regions: [{ windingRule: 'EVENODD', loops: [[0, 1, 2]] }]
        },
        fillGeometry: [
          {
            windingRule: 'EVENODD',
            commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
            fills: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }]
          }
        ],
        strokeGeometry: [
          { windingRule: 'NONZERO', commandsBlob: { $bytes: [0] } }
        ]
      }
    },
    {
      op: 'sceneNodeToKiwi',
      id: '0:3',
      fontDigestMap: { 'Inter|500|0|': { $bytes: [1, 2, 3, 4] } }
    },
    { op: 'sceneNodeToKiwi', id: '0:4' }
  ],

  // =========================================================================
  // 18. sceneNodeToKiwi: Auto-layout, GRID layout, prototypeReactions + overlay destination,
  //     variable bindings & variableModes
  // =========================================================================
  [
    {
      op: 'addCollection',
      collection: {
        id: '20:1',
        name: 'Theme',
        modes: [
          { modeId: '20:2', name: 'Light' },
          { modeId: '20:3', name: 'Dark' }
        ],
        defaultModeId: '20:2',
        variableIds: ['20:4', '20:5']
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:4',
        name: 'Gap',
        type: 'FLOAT',
        collectionId: '20:1',
        valuesByMode: { '20:2': 12, '20:3': 24 },
        description: '',
        hiddenFromPublishing: false
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: '20:5',
        name: 'Bg',
        type: 'COLOR',
        collectionId: '20:1',
        valuesByMode: { '20:2': { r: 1, g: 1, b: 1, a: 1 }, '20:3': { r: 0, g: 0, b: 0, a: 1 } },
        description: '',
        hiddenFromPublishing: false
      }
    },
    // 0:3 = auto-layout parent with SPACE_AROUND, WRAP, STRETCH counterAxisAlign, variableModes & bindings
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:1',
      overrides: {
        name: 'AutoLayout',
        width: 300,
        height: 200,
        layoutMode: 'HORIZONTAL',
        itemSpacing: 12,
        paddingLeft: 8,
        paddingRight: 10,
        paddingTop: 6,
        paddingBottom: 14,
        primaryAxisSizing: 'HUG',
        counterAxisSizing: 'FIXED',
        primaryAxisAlign: 'SPACE_AROUND',
        counterAxisAlign: 'STRETCH',
        layoutWrap: 'WRAP',
        counterAxisSpacing: 8,
        strokesIncludedInLayout: true,
        itemReverseZIndex: true,
        minWidth: 100,
        maxHeight: 500,
        targetAspectRatio: { x: 16, y: 9 },
        variableModes: { '20:1': '20:3' },
        boundVariables: { itemSpacing: '20:4', 'fills/0/color': '20:5' },
        fills: [{ type: 'SOLID', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true }]
      }
    },
    // 0:4 = child inheriting counterAxisAlign STRETCH
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Stretched', width: 50, height: 30 } },
    // 0:5 = GRID parent
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:1',
      overrides: {
        name: 'GridFrame',
        width: 400,
        height: 300,
        layoutMode: 'GRID',
        gridTemplateColumns: [
          { sizing: 'FR', value: 1 },
          { sizing: 'FIXED', value: 120 }
        ],
        gridTemplateRows: [
          { sizing: 'AUTO', value: 0 },
          { sizing: 'FR', value: 2 }
        ],
        gridColumnGap: 16,
        gridRowGap: 12
      }
    },
    // 0:6 = GRID child with gridPosition & alignment
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:5',
      overrides: {
        name: 'Cell',
        width: 100,
        height: 80,
        gridPosition: { column: 1, row: 0, columnSpan: 1, rowSpan: 2 },
        gridChildHorizontalAlign: 'CENTER',
        gridChildVerticalAlign: 'MAX'
      }
    },
    // 0:7 = Overlay target frame
    { op: 'createNode', type: 'FRAME', parent: '0:1', overrides: { name: 'Modal', width: 200, height: 150 } },
    // 0:8 = Trigger button with prototypeReactions (NODE OVERLAY + DISSOLVE, AFTER_TIMEOUT BACK + SET_VARIABLE + CONDITIONAL)
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:1',
      overrides: {
        name: 'Trigger',
        width: 100,
        height: 40,
        prototypeReactions: [
          {
            id: '1:70',
            trigger: { type: 'ON_CLICK', delay: 0 },
            actions: [
              {
                type: 'NODE',
                nodeId: '0:7',
                navigation: 'OVERLAY',
                overlayPosition: 'TOP_CENTER',
                transition: { type: 'DISSOLVE', duration: 0.3, easing: 'EASE_IN_AND_OUT' }
              }
            ]
          },
          {
            id: '1:71',
            trigger: { type: 'AFTER_TIMEOUT', delay: 0.5 },
            actions: [
              { type: 'BACK' },
              { type: 'CLOSE' },
              { type: 'SET_VARIABLE', variableId: '20:4', value: { kind: 'number', value: 32 } },
              { type: 'SET_VARIABLE_MODE', collectionId: '20:1', modeId: '20:3' },
              {
                type: 'CONDITIONAL',
                blocks: [
                  {
                    condition: {
                      kind: 'expression',
                      fn: 'GREATER_THAN',
                      args: [
                        { kind: 'alias', variableId: '20:4' },
                        { kind: 'number', value: 10 }
                      ]
                    },
                    actions: [{ type: 'CLOSE' }]
                  }
                ]
              }
            ]
          }
        ]
      }
    },
    { op: 'sceneNodeToKiwi', id: '0:3' },
    { op: 'sceneNodeToKiwi', id: '0:5' },
    { op: 'sceneNodeToKiwi', id: '0:7' },
    { op: 'sceneNodeToKiwi', id: '0:8' }
  ],

  // =========================================================================
  // 19. sceneNodeToKiwi: COMPONENT, COMPONENT_SET, INSTANCE (runtime overrides, scale,
  //     slot content) + generated frames (SHAPE_WITH_TEXT, STICKY, CONNECTOR)
  // =========================================================================
  [
    // 0:3 = COMPONENT with TEXT, BOOLEAN, SLOT definitions
    {
      op: 'createNode',
      type: 'COMPONENT',
      parent: '0:1',
      overrides: {
        name: 'Button',
        width: 120,
        height: 40,
        componentKey: 'btn-key',
        symbolDescription: 'Primary button',
        symbolLinks: [{ uri: 'https://docs.example.com/button' }],
        componentPropertyDefinitions: [
          { id: 'prop:label', name: 'Label', type: 'TEXT', defaultValue: 'Click', description: 'Button text' },
          { id: 'prop:show', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }
        ]
      }
    },
    // 0:4 = Text child bound to prop:label
    {
      op: 'createNode',
      type: 'TEXT',
      parent: '0:3',
      overrides: {
        name: 'BtnLabel',
        text: 'Click',
        width: 80,
        height: 20,
        componentPropertyReferences: [
          { propertyId: 'prop:label', field: 'TEXT' },
          { propertyId: 'prop:show', field: 'VISIBLE' }
        ]
      }
    },
    // 0:5 = Slot frame inside Button
    { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'IconSlot', width: 20, height: 20 } },
    { op: 'createSlotProperty', id: '0:5', propertyId: 'prop:icon' },
    // 0:6 = INSTANCE of Button (copies 0:7=BtnLabel, 0:8=IconSlot)
    { op: 'createInstance', componentId: '0:3', parent: '0:1' },
    // Override label text & opacity on 0:7, and claim slot content on 0:8
    { op: 'updateNode', id: '0:7', changes: { text: 'Submit', opacity: 0.75 } },
    { op: 'updateNode', id: '0:6', changes: { componentPropertyAssignments: { 'prop:label': 'Submit', 'prop:show': 'true', 'prop:icon': 'custom' } } },
    // 0:9 = slot content child inside 0:8
    { op: 'createNode', type: 'RECTANGLE', parent: '0:8', overrides: { name: 'CustomIcon', width: 16, height: 16 } },
    // 0:10 = SHAPE_WITH_TEXT + label child (0:11)
    {
      op: 'createNode',
      type: 'SHAPE_WITH_TEXT',
      parent: '0:1',
      overrides: {
        name: 'FlowBox',
        width: 160,
        height: 80,
        shapeWithTextType: 'ROUNDED_RECTANGLE',
        shapeUserHeight: 80,
        shapeTruncates: true,
        fills: [{ type: 'SOLID', color: { r: 0.9, g: 0.9, b: 1, a: 1 }, opacity: 1, visible: true }]
      }
    },
    { op: 'createNode', type: 'TEXT', parent: '0:10', overrides: { name: 'Label', text: 'Step 1', width: 120, height: 24 } },
    { op: 'sceneNodeToKiwi', id: '0:3' },
    { op: 'sceneNodeToKiwi', id: '0:6', collectSlotContent: true },
    { op: 'sceneNodeToKiwi', id: '0:10' },
    // Invalid instance uniform scale -> throws Error: Invalid instance uniform scale
    { op: 'updateNode', id: '0:6', changes: { componentScale: 0 } },
    { op: 'sceneNodeToKiwi', id: '0:6' }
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

  // Serialize real nodes from the fixture snapshot (diverse types, single-node & subtree)
  const serializedTypes = new Set<string>()
  let serializedCount = 0
  for (const node of nodes) {
    if (node.type === 'DOCUMENT' || node.type === 'CANVAS') continue
    if (serializedCount >= 80) break
    serializedTypes.add(node.type)
    ops.push({
      op: 'sceneNodeToKiwi',
      id: node.id,
      writeChildren: serializedCount < 2,
      collectSlotContent: node.type === 'INSTANCE',
      localIdStart: 500 + serializedCount * 50
    })
    serializedCount++
  }

  scripts.push(ops)
}


// =========================================================================
// 20. Seeded random nodes through `sceneNodeToKiwi`: every field the serializer reads takes
//     values from a pool, over frames, text, vectors, components, instances and variables.
// =========================================================================
function mulberry32(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

type Rng = () => number
const pick = <T>(r: Rng, list: readonly T[]): T => list[Math.floor(r() * list.length)]
const chance = (r: Rng, p: number): boolean => r() < p
const int = (r: Rng, lo: number, hi: number): number => lo + Math.floor(r() * (hi - lo + 1))
const num = (r: Rng): number => pick(r, [0, 1, 2, 4, 8, 12, 16, 24, 0.5, 33.5, 100, 120, 240, -5])
const col = (r: Rng) => ({
  r: pick(r, [0, 0.25, 0.5, 1]),
  g: pick(r, [0, 0.4, 1]),
  b: pick(r, [0, 0.75, 1]),
  a: pick(r, [1, 1, 0.5, 0])
})
const vec = (r: Rng) => ({ x: num(r), y: num(r) })
const xform = (r: Rng) => ({
  m00: pick(r, [1, 0.5, 0]),
  m01: pick(r, [0, 0.5]),
  m02: pick(r, [0, 0.25]),
  m10: pick(r, [0, -0.5]),
  m11: pick(r, [1, 0.5]),
  m12: pick(r, [0, 0.5])
})
const BLENDS = ['NORMAL', 'MULTIPLY', 'SCREEN', 'OVERLAY', 'DARKEN', 'COLOR_DODGE', 'PASS_THROUGH']

function paint(r: Rng): Record<string, unknown> {
  const base = {
    color: col(r),
    opacity: pick(r, [1, 0.5, 0.8]),
    visible: chance(r, 0.85),
    ...(chance(r, 0.3) ? { blendMode: pick(r, BLENDS) } : {})
  }
  const kind = pick(r, [
    'SOLID',
    'SOLID',
    'GRADIENT_LINEAR',
    'GRADIENT_RADIAL',
    'GRADIENT_ANGULAR',
    'GRADIENT_DIAMOND',
    'IMAGE',
    'MESH',
    'NOISE',
    'PATTERN'
  ])
  switch (kind) {
    case 'GRADIENT_LINEAR':
    case 'GRADIENT_RADIAL':
    case 'GRADIENT_ANGULAR':
    case 'GRADIENT_DIAMOND':
      return {
        ...base,
        type: kind,
        gradientStops: [
          { color: col(r), position: 0 },
          { color: col(r), position: pick(r, [0.3, 0.5, 1]) }
        ],
        gradientTransform: xform(r)
      }
    case 'IMAGE':
      return {
        ...base,
        type: 'IMAGE',
        imageHash: pick(r, ['0102030405060708', 'aabbccdd', '']),
        imageScaleMode: pick(r, ['FILL', 'FIT', 'TILE', 'CROP']),
        ...(chance(r, 0.4) ? { imageRotation: pick(r, [0, 90, 180, 270]) } : {}),
        ...(chance(r, 0.4) ? { imageTransform: xform(r) } : {}),
        ...(chance(r, 0.3) ? { scale: pick(r, [0.5, 1, 2]) } : {}),
        ...(chance(r, 0.4) ? { filters: { exposure: 0.1, contrast: -0.2, saturation: 0.3 } } : {})
      }
    case 'MESH': {
      const columns = pick(r, [1, 2])
      const rows = pick(r, [1, 2])
      const points = []
      for (let i = 0; i < (columns + 1) * (rows + 1); i++) {
        points.push({ position: { x: (i % (columns + 1)) / columns, y: Math.floor(i / (columns + 1)) / rows }, color: col(r) })
      }
      return { ...base, type: 'MESH', meshColumns: columns, meshRows: rows, meshPoints: chance(r, 0.85) ? points : points.slice(1) }
    }
    case 'NOISE':
      return {
        ...base,
        type: 'NOISE',
        noiseType: pick(r, ['MONOTONE', 'DUOTONE', 'MULTITONE']),
        density: pick(r, [0.3, 0.7]),
        noiseSize: { x: 2, y: 3 }
      }
    case 'PATTERN':
      return {
        ...base,
        type: 'PATTERN',
        sourceNodeId: pick(r, ['0:3', '0:4', 'zz']),
        patternSpacing: { x: 4, y: 5 },
        patternTileType: pick(r, ['RECTANGULAR', 'HORIZONTAL_HEXAGONAL', 'VERTICAL_HEXAGONAL']),
        horizontalAlignment: pick(r, ['START', 'CENTER', 'END']),
        verticalAlignment: pick(r, ['START', 'CENTER', 'END']),
        scale: 1
      }
    default:
      return { ...base, type: 'SOLID' }
  }
}

function stroke(r: Rng): Record<string, unknown> {
  return {
    ...paint(r),
    weight: pick(r, [1, 2, 0, 3.5]),
    align: pick(r, ['INSIDE', 'CENTER', 'OUTSIDE']),
    ...(chance(r, 0.3) ? { cap: pick(r, ['NONE', 'ROUND', 'SQUARE', 'ARROW_LINES']) } : {}),
    ...(chance(r, 0.3) ? { join: pick(r, ['MITER', 'BEVEL', 'ROUND']) } : {}),
    ...(chance(r, 0.4) ? { dashPattern: pick(r, [[4, 2], [1], [3, 3, 1, 1]]) } : {})
  }
}

function effect(r: Rng): Record<string, unknown> {
  const t = pick(r, ['DROP_SHADOW', 'INNER_SHADOW', 'LAYER_BLUR', 'BACKGROUND_BLUR', 'FOREGROUND_BLUR', 'NOISE', 'TEXTURE'])
  const common = { color: col(r), visible: chance(r, 0.85), ...(chance(r, 0.3) ? { blendMode: pick(r, BLENDS) } : {}) }
  if (t === 'NOISE') {
    const noiseType = pick(r, ['MONOTONE', 'DUOTONE', 'MULTITONE'])
    return {
      type: 'NOISE',
      ...common,
      noise: {
        noiseType,
        noiseSize: { x: 2, y: 3 },
        density: 0.5,
        ...(noiseType === 'DUOTONE' ? { secondaryColor: col(r) } : {}),
        ...(noiseType === 'MULTITONE' ? { opacity: 0.4 } : {}),
        ...(chance(r, 0.5) ? { seed: 9 } : {})
      }
    }
  }
  if (t === 'TEXTURE') {
    return { type: 'TEXTURE', ...common, radius: 6, texture: { noiseSize: { x: 4, y: 4 }, clipToShape: chance(r, 0.5), ...(chance(r, 0.5) ? { seed: 7 } : {}) } }
  }
  return {
    type: t,
    ...common,
    offset: vec(r),
    radius: pick(r, [0, 4, 8]),
    spread: pick(r, [0, 1, 2]),
    ...(chance(r, 0.4) ? { showShadowBehindNode: chance(r, 0.5) } : {})
  }
}

function vectorNetwork(r: Rng): Record<string, unknown> {
  const n = int(r, 2, 4)
  const vertices = []
  for (let i = 0; i < n; i++) {
    vertices.push({
      x: i * 10,
      y: pick(r, [0, 5, 10]),
      ...(chance(r, 0.4) ? { handleMirroring: pick(r, ['NONE', 'ANGLE', 'ANGLE_AND_LENGTH']) } : {}),
      ...(chance(r, 0.3) ? { strokeCap: pick(r, ['NONE', 'ROUND']) } : {}),
      ...(chance(r, 0.3) ? { strokeJoin: pick(r, ['MITER', 'ROUND']) } : {}),
      ...(chance(r, 0.3) ? { cornerRadius: pick(r, [0, 2, 4]) } : {})
    })
  }
  const segments = []
  for (let i = 0; i + 1 < n; i++) {
    segments.push({
      start: i,
      end: i + 1,
      tangentStart: chance(r, 0.4) ? vec(r) : { x: 0, y: 0 },
      tangentEnd: chance(r, 0.4) ? vec(r) : { x: 0, y: 0 }
    })
  }
  return {
    vertices,
    segments,
    regions: chance(r, 0.4)
      ? [{ windingRule: pick(r, ['NONZERO', 'EVENODD']), loops: [Array.from({ length: n - 1 }, (_, i) => i)] }]
      : []
  }
}

function protoValue(r: Rng, depth = 0): Record<string, unknown> {
  const kind = pick(r, depth > 1 ? ['boolean', 'number', 'string', 'color', 'alias'] : ['boolean', 'number', 'string', 'color', 'alias', 'expression', 'expression'])
  switch (kind) {
    case 'boolean':
      return { kind, value: chance(r, 0.5) }
    case 'number':
      return { kind, value: pick(r, [0, 3, 7.5]) }
    case 'string':
      return { kind, value: pick(r, ['', 'abc']) }
    case 'color':
      return { kind, value: col(r) }
    case 'alias':
      return { kind, variableId: pick(r, ['10:3', '10:4', '10:5', '10:6', '99:1']) }
    default:
      return {
        kind: 'expression',
        fn: pick(r, ['ADDITION', 'EQUALS', 'AND', 'NOT', 'STRINGIFY', 'TERNARY', 'IS_TRUTHY', 'COMPOSE_COLOR', 'NEGATE']),
        args: Array.from({ length: int(r, 1, 3) }, () => protoValue(r, depth + 1))
      }
  }
}

function protoAction(r: Rng, depth = 0): Record<string, unknown> {
  const type = pick(r, depth > 0 ? ['NODE', 'BACK', 'CLOSE', 'SET_VARIABLE', 'SET_VARIABLE_MODE'] : ['NODE', 'NODE', 'BACK', 'CLOSE', 'SET_VARIABLE', 'SET_VARIABLE_MODE', 'CONDITIONAL'])
  switch (type) {
    case 'NODE': {
      const easing = pick(r, ['LINEAR', 'EASE_IN', 'EASE_OUT_BACK', 'CUSTOM_CUBIC_BEZIER', 'GENTLE', 'CUSTOM_SPRING', undefined])
      return {
        type,
        nodeId: pick(r, ['0:3', '0:4', null, 'zz']),
        navigation: pick(r, ['NAVIGATE', 'OVERLAY', 'CHANGE_TO', 'SCROLL_TO']),
        transition: {
          type: pick(r, ['INSTANT', 'DISSOLVE', 'SMART_ANIMATE']),
          duration: pick(r, [0, 0.3]),
          ...(easing ? { easing } : {}),
          ...(easing === 'CUSTOM_CUBIC_BEZIER' ? { easingCurve: { x1: 0.1, y1: 0.2, x2: 0.3, y2: 0.4 } } : {}),
          ...(easing === 'CUSTOM_SPRING' ? { easingSpring: { mass: 1, stiffness: 100, damping: 15, initialVelocity: 0 } } : {})
        },
        overlayPosition: pick(r, ['CENTER', 'TOP_LEFT', 'BOTTOM_RIGHT'])
      }
    }
    case 'SET_VARIABLE':
      return { type, variableId: pick(r, ['10:3', '10:4', null, '99:1']), value: protoValue(r) }
    case 'SET_VARIABLE_MODE':
      return { type, collectionId: pick(r, ['10:1', null]), modeId: pick(r, ['10:2', '10:9', null]) }
    case 'CONDITIONAL':
      return {
        type,
        blocks: [
          { condition: protoValue(r), actions: [protoAction(r, 1)] },
          { actions: [protoAction(r, 1)] }
        ]
      }
    default:
      return { type }
  }
}

function reaction(r: Rng, index: number): Record<string, unknown> {
  return {
    id: `r${index}`,
    trigger: { type: pick(r, ['ON_CLICK', 'ON_HOVER', 'ON_PRESS', 'MOUSE_ENTER', 'MOUSE_LEAVE', 'AFTER_TIMEOUT']), delay: pick(r, [0, 0.5]) },
    actions: Array.from({ length: int(r, 1, 2) }, () => protoAction(r))
  }
}

// Field pools: a name and the values it takes. Values a node rejects only waste one op.
const FIELD_POOLS: Record<string, (r: Rng) => unknown> = {
  name: (r) => pick(r, ['Layer', 'Frame 1', 'héllo', '', 'a/b']),
  x: num,
  y: num,
  width: (r) => pick(r, [0, 10, 100, 200.5]),
  height: (r) => pick(r, [0, 10, 50, 120]),
  rotation: (r) => pick(r, [0, 45, 90, -30]),
  opacity: (r) => pick(r, [1, 0.5, 0]),
  visible: (r) => chance(r, 0.8),
  locked: (r) => chance(r, 0.3),
  clipsContent: (r) => chance(r, 0.5),
  overflowDirection: (r) => pick(r, ['NONE', 'HORIZONTAL', 'VERTICAL', 'BOTH']),
  scrollBehavior: (r) => pick(r, ['SCROLLS', 'FIXED', 'STICKY_SCROLLS']),
  blendMode: (r) => pick(r, BLENDS),
  fills: (r) => Array.from({ length: int(r, 0, 3) }, () => paint(r)),
  strokes: (r) => Array.from({ length: int(r, 0, 2) }, () => stroke(r)),
  effects: (r) => Array.from({ length: int(r, 0, 3) }, () => effect(r)),
  layoutGrids: (r) =>
    pick(r, [
      [{ pattern: 'COLUMNS', count: 4, gutterSize: 8, offset: 4, alignment: 'STRETCH', visible: true }],
      [{ pattern: 'ROWS', sectionSize: 10, alignment: 'MIN', visible: false, color: { r: 1, g: 0, b: 0, a: 0.1 } }],
      [{ pattern: 'GRID', sectionSize: 8 }],
      [{ pattern: 'COLUMNS', count: null }]
    ]),
  guides: (r) => [{ id: `g${int(r, 1, 9)}`, axis: pick(r, ['x', 'y']), position: num(r) }],
  fillStyleId: (r) => pick(r, [null, '1:88', 'S:abc']),
  strokeStyleId: (r) => pick(r, [null, '1:89']),
  textStyleId: (r) => pick(r, [null, '1:90']),
  effectStyleId: (r) => pick(r, [null, '1:91']),
  gridStyleId: (r) => pick(r, [null, '1:92']),
  sharedStyleType: (r) => pick(r, [null, 'FILL', 'TEXT', 'EFFECT', 'GRID']),
  cornerRadius: num,
  topLeftRadius: num,
  topRightRadius: num,
  bottomLeftRadius: num,
  bottomRightRadius: num,
  independentCorners: (r) => chance(r, 0.5),
  cornerSmoothing: (r) => pick(r, [0, 0.6]),
  horizontalConstraint: (r) => pick(r, ['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE']),
  verticalConstraint: (r) => pick(r, ['MIN', 'CENTER', 'MAX', 'STRETCH', 'SCALE']),
  layoutMode: (r) => pick(r, ['NONE', 'HORIZONTAL', 'VERTICAL', 'GRID']),
  layoutDirection: (r) => pick(r, ['AUTO', 'LTR', 'RTL']),
  layoutWrap: (r) => pick(r, ['NO_WRAP', 'WRAP']),
  primaryAxisAlign: (r) => pick(r, ['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_AROUND']),
  counterAxisAlign: (r) => pick(r, ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']),
  primaryAxisSizing: (r) => pick(r, ['FIXED', 'HUG']),
  counterAxisSizing: (r) => pick(r, ['FIXED', 'HUG']),
  itemSpacing: num,
  counterAxisSpacing: num,
  paddingTop: num,
  paddingRight: num,
  paddingBottom: num,
  paddingLeft: num,
  layoutPositioning: (r) => pick(r, ['AUTO', 'ABSOLUTE']),
  layoutGrow: (r) => pick(r, [0, 1]),
  layoutAlignSelf: (r) => pick(r, ['AUTO', 'MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']),
  counterAxisAlignContent: (r) => pick(r, ['AUTO', 'SPACE_BETWEEN']),
  itemReverseZIndex: (r) => chance(r, 0.4),
  strokesIncludedInLayout: (r) => chance(r, 0.4),
  gridTemplateColumns: (r) => Array.from({ length: int(r, 1, 3) }, () => ({ sizing: pick(r, ['FIXED', 'FR', 'AUTO']), value: pick(r, [1, 2, 80]) })),
  gridTemplateRows: (r) => Array.from({ length: int(r, 1, 3) }, () => ({ sizing: pick(r, ['FIXED', 'FR', 'AUTO']), value: pick(r, [1, 2, 80]) })),
  gridColumnGap: num,
  gridRowGap: num,
  gridPosition: (r) => pick(r, [null, { column: 0, row: 0, columnSpan: 1, rowSpan: 1 }, { column: 1, row: 2, columnSpan: 2, rowSpan: 1 }]),
  gridChildHorizontalAlign: (r) => pick(r, ['AUTO', 'MIN', 'CENTER', 'MAX']),
  gridChildVerticalAlign: (r) => pick(r, ['AUTO', 'MIN', 'CENTER', 'MAX']),
  minWidth: (r) => pick(r, [null, 10]),
  maxWidth: (r) => pick(r, [null, 300]),
  minHeight: (r) => pick(r, [null, 10]),
  maxHeight: (r) => pick(r, [null, 300]),
  targetAspectRatio: (r) => pick(r, [null, { x: 16, y: 9 }]),
  strokeCap: (r) => pick(r, ['NONE', 'ROUND', 'SQUARE', 'ARROW_LINES', 'ARROW_EQUILATERAL']),
  strokeJoin: (r) => pick(r, ['MITER', 'BEVEL', 'ROUND']),
  strokeMiterLimit: (r) => pick(r, [4, 10]),
  strokeWeight: (r) => pick(r, [1, 2, 0]),
  strokeAlign: (r) => pick(r, ['INSIDE', 'CENTER', 'OUTSIDE']),
  dashPattern: (r) => pick(r, [[], [4, 2], [3]]),
  independentStrokeWeights: (r) => chance(r, 0.4),
  borderTopWeight: num,
  borderRightWeight: num,
  borderBottomWeight: num,
  borderLeftWeight: num,
  isMask: (r) => chance(r, 0.3),
  maskType: (r) => pick(r, ['ALPHA', 'VECTOR', 'LUMINANCE']),
  maskIsOutline: (r) => chance(r, 0.4),
  arcData: (r) => pick(r, [null, { startingAngle: 0, endingAngle: 3.14, innerRadius: 0.5 }]),
  pointCount: (r) => pick(r, [3, 5, 8]),
  starInnerRadius: (r) => pick(r, [0.38, 0.5]),
  vectorNetwork: (r) => pick(r, [null, vectorNetwork(r)]),
  handleMirroring: (r) => pick(r, ['NONE', 'ANGLE', 'ANGLE_AND_LENGTH']),
  booleanOperation: (r) => pick(r, ['UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE']),
  flipX: (r) => chance(r, 0.3),
  flipY: (r) => chance(r, 0.3),
  expanded: (r) => chance(r, 0.5),
  autoRename: (r) => chance(r, 0.5),
  internalOnly: (r) => chance(r, 0.1),
  text: (r) => pick(r, ['Hello', 'Hello\nWorld', '', 'a b c d e f g', '日本語 text']),
  fontSize: (r) => pick(r, [12, 14, 16, 24]),
  fontFamily: (r) => pick(r, ['Inter', 'Roboto', 'Georgia']),
  fontWeight: (r) => pick(r, [400, 500, 700, 100]),
  italic: (r) => chance(r, 0.3),
  fontStyle: (r) => pick(r, [null, 'Bold', 'Light Italic']),
  textAlignHorizontal: (r) => pick(r, ['LEFT', 'CENTER', 'RIGHT', 'JUSTIFIED']),
  textAlignVertical: (r) => pick(r, ['TOP', 'CENTER', 'BOTTOM']),
  textAutoResize: (r) => pick(r, ['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT', 'TRUNCATE']),
  textDirection: (r) => pick(r, ['AUTO', 'LTR', 'RTL']),
  textLanguage: (r) => pick(r, [null, 'en', 'ar']),
  textCase: (r) => pick(r, ['ORIGINAL', 'UPPER', 'LOWER', 'TITLE']),
  textDecoration: (r) => pick(r, ['NONE', 'UNDERLINE', 'STRIKETHROUGH']),
  textDecorationStyle: (r) => pick(r, ['SOLID', 'DOTTED', 'WAVY']),
  textDecorationThickness: (r) => pick(r, [null, 2]),
  textDecorationSkipInk: (r) => chance(r, 0.5),
  textDecorationFills: (r) => pick(r, [[], [paint(r)]]),
  textUnderlineOffset: (r) => pick(r, [null, 3]),
  leadingTrim: (r) => pick(r, ['NONE', 'CAP_HEIGHT']),
  lineHeight: (r) => pick(r, [null, { value: 150, unit: 'PERCENT' }, { value: 20, unit: 'PIXELS' }]),
  letterSpacing: (r) => pick(r, [{ value: 0, unit: 'PERCENT' }, { value: 5, unit: 'PERCENT' }, { value: 1, unit: 'PIXELS' }]),
  maxLines: (r) => pick(r, [null, 2]),
  textTruncation: (r) => pick(r, ['DISABLED', 'ENDING']),
  listSpacing: num,
  paragraphSpacing: num,
  paragraphIndent: num,
  hangingList: (r) => chance(r, 0.4),
  opticalSizeFromFontSize: (r) => chance(r, 0.4),
  textParagraphs: (r) =>
    pick(r, [
      [{ listType: 'NONE', indentation: 0 }],
      [{ listType: 'ORDERED', indentation: 1, paragraphSpacing: 5 }, { listType: 'UNORDERED', indentation: 2 }],
      [{ listType: 'NONE', indentation: 0, listSpacing: 3, paragraphIndent: 6 }]
    ]),
  fontVariations: (r) => pick(r, [[], [{ axis: 'wght', value: 650 }], [{ axis: 'wdth', value: 90 }, { axis: 'opsz', value: 14 }]]),
  fontFeatures: (r) => pick(r, [[], [{ tag: 'LIGA', enabled: false }, { tag: 'SMCP', enabled: true }, { tag: 'SS02', enabled: true }, { tag: 'ZERO', enabled: true }]]),
  styleRuns: (r) => [
    {
      start: 0,
      length: pick(r, [2, 5]),
      style: {
        ...(chance(r, 0.5) ? { fontWeight: 700 } : {}),
        ...(chance(r, 0.4) ? { italic: true } : {}),
        ...(chance(r, 0.4) ? { fontSize: pick(r, [18, 20]) } : {}),
        ...(chance(r, 0.3) ? { fontFamily: 'Georgia' } : {}),
        ...(chance(r, 0.3) ? { textDecoration: 'UNDERLINE' } : {}),
        ...(chance(r, 0.3) ? { textCase: 'UPPER' } : {}),
        ...(chance(r, 0.3) ? { letterSpacing: { value: 2, unit: 'PIXELS' } } : {}),
        ...(chance(r, 0.3) ? { lineHeight: { value: 130, unit: 'PERCENT' } } : {}),
        ...(chance(r, 0.3) ? { fills: [paint(r)] } : {}),
        ...(chance(r, 0.3) ? { hyperlink: { type: pick(r, ['URL', 'NODE']), value: 'https://example.com' } } : {}),
        ...(chance(r, 0.3) ? { textStyleId: '1:88' } : {}),
        ...(chance(r, 0.2) ? { fillStyleId: null } : {}),
        ...(chance(r, 0.3) ? { fontVariations: [{ axis: 'wght', value: 600 }] } : {}),
        ...(chance(r, 0.3) ? { fontFeatures: [{ tag: 'LIGA', enabled: false }] } : {}),
        ...(chance(r, 0.3) ? { boundVariables: { fontSize: '10:3' }, variableBindingScales: { fontSize: 0.5 } } : {})
      }
    }
  ],
  shapeWithTextType: (r) => pick(r, ['ROUNDED_RECTANGLE', 'ELLIPSE', 'DIAMOND', 'TRIANGLE_UP', 'SQUARE']),
  shapeUserHeight: num,
  shapeTruncates: (r) => chance(r, 0.5),
  connectorStart: (r) => pick(r, [null, { nodeId: '0:3', magnet: 'AUTO', position: { x: 0, y: 0 } }, { nodeId: null, magnet: 'NONE', position: vec(r) }]),
  connectorEnd: (r) => pick(r, [null, { nodeId: '0:4', magnet: 'TOP', position: { x: 5, y: 5 } }, { nodeId: null, magnet: 'ABSOLUTE', position: vec(r) }]),
  connectorLineType: (r) => pick(r, ['ELBOWED', 'STRAIGHT', 'CURVED']),
  connectorStartCap: (r) => pick(r, ['NONE', 'ROUND', 'ARROW_LINES', 'TRIANGLE_FILLED']),
  connectorEndCap: (r) => pick(r, ['NONE', 'ROUND', 'ARROW_LINES', 'DIAMOND_FILLED']),
  connectorControlPoints: (r) => pick(r, [[], [{ position: vec(r), direction: 'HORIZONTAL' }, { position: vec(r), direction: 'VERTICAL' }]]),
  connectorCurveHandles: (r) => pick(r, [null, [vec(r), vec(r)]]),
  connectorLabelPosition: (r) => pick(r, [null, { section: pick(r, ['MIDDLE_TO_START', 'MIDDLE_TO_END']), offset: 4, offAxis: pick(r, ['NONE', 'ABOVE', 'BELOW']) }]),
  componentKey: (r) => pick(r, [null, 'ck-1']),
  sourceLibraryKey: (r) => pick(r, [null, 'lk']),
  publishId: (r) => pick(r, [null, 'pid']),
  overrideKey: (r) => pick(r, [null, '5:6']),
  sharedSymbolVersion: (r) => pick(r, [null, 'v9']),
  publishedVersion: (r) => pick(r, [null, 'pv']),
  isPublishable: (r) => chance(r, 0.4),
  isSymbolPublishable: (r) => chance(r, 0.4),
  isExposedInstance: (r) => chance(r, 0.3),
  symbolDescription: (r) => pick(r, ['', 'A button']),
  symbolLinks: (r) => pick(r, [[], [{ uri: 'https://docs.example.com' }]]),
  annotations: (r) => pick(r, [[], [{ label: 'Note', labelMarkdown: '**Note**', properties: ['fills', 'width'], categoryId: null }]]),
  status: (r) => pick(r, [null, 'ready-for-dev', 'completed', 'in-progress']),
  exportSettings: (r) => pick(r, [[], [{ scale: 2, format: 'png' }, { scale: 1, format: 'jpg', quality: 80 }], [{ scale: 1, format: 'svg' }]]),
  pluginData: (r) => pick(r, [[], [{ pluginId: 'other', key: 'k', value: 'v' }]]),
  pluginRelaunchData: (r) => pick(r, [[], [{ pluginId: 'p1', command: 'open', message: 'Edit', isDeleted: false }]]),
  componentScale: (r) => pick(r, [1, 2]),
  variableModes: (r) => pick(r, [{}, { '10:1': '10:2' }]),
  boundVariables: (r) =>
    pick(r, [
      {},
      { width: '10:3' },
      { opacity: '10:3', cornerRadius: '10:3' },
      { visible: '10:5' },
      { text: '10:4' },
      { itemSpacing: '10:3', paddingTop: '10:3' },
      { 'fills/0/color': '10:6' },
      { 'effects/0/radius': '10:3' },
      { fontSize: '10:3' }
    ]),
  variableBindingScales: (r) => pick(r, [{}, { opacity: 0.01 }, { width: 2 }]),
  variableAssignmentScales: (r) => pick(r, [{}, { width: 2 }]),
  prototypeReactions: (r) => Array.from({ length: int(r, 0, 3) }, (_, i) => reaction(r, i)),
  derivedLayout: (r) => pick(r, [null, { x: 1, y: 2, width: 30, height: 40 }]),
  textPathBox: (r) => pick(r, [null, { x: 0, y: 0, width: 50, height: 20 }]),
  textPathData: (r) => pick(r, [null])
}
const POOL_NAMES = Object.keys(FIELD_POOLS)
const FUZZ_TYPES = [
  'FRAME',
  'FRAME',
  'FRAME',
  'RECTANGLE',
  'ROUNDED_RECTANGLE',
  'ELLIPSE',
  'TEXT',
  'TEXT',
  'LINE',
  'STAR',
  'POLYGON',
  'VECTOR',
  'BOOLEAN_OPERATION',
  'GROUP',
  'SECTION',
  'SHAPE_WITH_TEXT',
  'STICKY',
  'CONNECTOR',
  'SLICE',
  'SCRIPT',
  'COMPONENT'
]

function fuzzOverrides(r: Rng, count: number): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (let i = 0; i < count; i++) {
    const name = pick(r, POOL_NAMES)
    out[name] = FIELD_POOLS[name](r)
  }
  // A bound paint colour makes the TS graph write undefined-valued keys into style runs, which the
  // Rust graph does not (a graph difference, not the serializer's); leave that mix out.
  const bound = out.boundVariables as Record<string, string> | undefined
  if (out.styleRuns && bound && 'fills/0/color' in bound) delete out.styleRuns
  return out
}

function fuzzScript(seed: number): unknown[] {
  const r = mulberry32(seed)
  const ops: unknown[] = [
    {
      op: 'addCollection',
      collection: {
        id: '10:1',
        name: 'Vars',
        modes: [
          { modeId: '10:2', name: 'Default' },
          { modeId: '10:9', name: 'Alt' }
        ],
        defaultModeId: '10:2',
        variableIds: ['10:3', '10:4', '10:5', '10:6']
      }
    }
  ]
  const variable = (id: string, name: string, type: string, a: unknown, b: unknown) =>
    ops.push({
      op: 'addVariable',
      variable: { id, name, type, collectionId: '10:1', valuesByMode: { '10:2': a, '10:9': b }, description: '', hiddenFromPublishing: false, ...(chance(r, 0.5) ? { key: `key-${name}`, version: 'v2' } : {}) }
    })
  variable('10:3', 'size', 'FLOAT', 20, 40)
  variable('10:4', 'label', 'STRING', 'Hi', 'Yo')
  variable('10:5', 'show', 'BOOLEAN', true, false)
  variable('10:6', 'brand', 'COLOR', { r: 1, g: 0, b: 0, a: 1 }, { r: 0, g: 1, b: 0, a: 1 })
  // Created ids count up from 0:3.
  let next = 3
  const created: { id: string; type: string }[] = []
  const topIds: string[] = []
  const create = (type: string, parent: string, count: number) => {
    const id = `0:${next++}`
    ops.push({ op: 'createNode', type, parent, overrides: fuzzOverrides(r, count) })
    created.push({ id, type })
    return id
  }
  const containers = int(r, 2, 4)
  for (let i = 0; i < containers; i++) {
    const type = pick(r, FUZZ_TYPES)
    const top = create(type, '0:1', int(r, 3, 14))
    topIds.push(top)
    const kids = type === 'SLICE' ? 0 : int(r, 0, 4)
    for (let k = 0; k < kids; k++) {
      const kidType = pick(r, FUZZ_TYPES)
      const kid = create(kidType, top, int(r, 2, 10))
      if (kidType !== 'SLICE' && chance(r, 0.3)) create(pick(r, FUZZ_TYPES), kid, int(r, 1, 6))
    }
  }
  // An instance of the first component made, with a few overrides.
  const component = created.find((c) => c.type === 'COMPONENT')
  if (component) {
    const instanceId = `0:${next++}`
    ops.push({ op: 'createInstance', componentId: component.id, parent: '0:1' })
    created.push({ id: instanceId, type: 'INSTANCE' })
    topIds.push(instanceId)
    if (chance(r, 0.6)) ops.push({ op: 'updateNode', id: instanceId, changes: fuzzOverrides(r, int(r, 1, 4)) })
  }
  const guidMap = (prefix: string) =>
    Object.fromEntries(['0:3', '0:4', '0:5', '0:6', '10:1', '10:3', '10:4', '10:5', '10:6', '10:2', '10:9'].map((id, i) => [id, { sessionID: 1, localID: 7000 + i + prefix.length }]))
  for (const id of topIds) {
    const opts: Record<string, unknown> = {}
    if (chance(r, 0.5)) opts.varIdToGuid = guidMap('v')
    if (chance(r, 0.4)) opts.modeIdToGuid = guidMap('m')
    if (chance(r, 0.3)) opts.nodeIdToGuid = guidMap('n')
    if (chance(r, 0.25)) opts.propertyIdToGuid = { 'prop:label': { sessionID: 1, localID: 9100 } }
    if (chance(r, 0.2)) opts.collectSlotContent = true
    if (chance(r, 0.15)) opts.writeChildren = false
    if (chance(r, 0.2)) opts.fontDigestMap = { 'Inter|500|0|': { $bytes: [1, 2, 3, 4] } }
    if (chance(r, 0.2)) opts.recordOwners = { [id]: id }
    if (chance(r, 0.2)) opts.orderKeys = { [id]: 'm' }
    if (chance(r, 0.3)) opts.childIndex = int(r, 0, 120)
    ops.push({ op: 'sceneNodeToKiwi', id, ...opts })
  }
  // A second pass: every created node alone.
  for (const c of created) ops.push({ op: 'sceneNodeToKiwi', id: c.id, writeChildren: false, localIdStart: 300 })
  return ops
}

for (let seed = 1; seed <= 150; seed++) scripts.push(fuzzScript(seed * 7919))

// =========================================================================
// 21. `materializeVariableResources`: Kiwi VARIABLE_SET and VARIABLE records read into the graph,
//     by hand (every branch) and by seed (random collections, variables and expressions).
// =========================================================================
type Rec = Record<string, unknown>
const vguid = (n: number, session = 1): Rec => ({ sessionID: session, localID: n })
const pd = (key: string, value: unknown, pluginID = 'pairdraw'): Rec => ({
  pluginID,
  key,
  value: typeof value === 'string' ? value : JSON.stringify(value)
})
const kdata = (type: string, value: Rec, extra: Rec = {}): Rec => ({
  dataType: type,
  resolvedDataType: type,
  value,
  ...extra
})
const kfloat = (n: number): Rec => kdata('FLOAT', { floatValue: n })
const kbool = (b: boolean): Rec => kdata('BOOLEAN', { boolValue: b })
const ktext = (t: string): Rec => kdata('STRING', { textValue: t })
const kcolor = (c: Rec): Rec => kdata('COLOR', { colorValue: c })
const kalias = (type: string, ref: Rec): Rec => kdata('ALIAS', { alias: ref }, { resolvedDataType: type })
const kexpr = (type: string, fn: string, args: Rec[]): Rec =>
  kdata('EXPRESSION', { expressionValue: { expressionFunction: fn, expressionArguments: args } }, { resolvedDataType: type })
const kset = (id: number, modes: Array<[number, string, string?]>, extra: Rec = {}): Rec => ({
  type: 'VARIABLE_SET',
  guid: vguid(id),
  name: `Set ${id}`,
  variableSetModes: modes.map(([m, name, sortPosition]) => ({
    id: vguid(m),
    name,
    ...(sortPosition ? { sortPosition } : {})
  })),
  ...extra
})
const kvar = (id: number, type: string, set: number | Rec, values: Array<[number, Rec]>, extra: Rec = {}): Rec => ({
  type: 'VARIABLE',
  guid: vguid(id),
  name: `Var ${id}`,
  variableResolvedType: type,
  variableSetID: typeof set === 'number' ? { guid: vguid(set) } : set,
  variableDataValues: { entries: values.map(([m, variableData]) => ({ modeID: vguid(m), variableData })) },
  ...extra
})
const vrun = (resources: Rec[], flags: Rec = { onUnsupported: true, onUnsupportedExpression: true, onUnsupportedType: true }) => [
  { op: 'materializeVariableResources', resources, ...flags },
  { op: 'variablesState' },
  { op: 'getLiveVariables' },
  { op: 'getLiveCollections' }
]
const ALL_ON = { onUnsupported: true, onUnsupportedExpression: true, onUnsupportedType: true }
const RED = { r: 1, g: 0, b: 0, a: 1 }
const OPS_BY_FN: Array<[string, number]> = [
  ['ADDITION', 2], ['SUBTRACTION', 2], ['MULTIPLY', 2], ['DIVIDE', 2], ['NEGATE', 1],
  ['EQUALS', 2], ['NOT_EQUAL', 2], ['LESS_THAN', 2], ['LESS_THAN_OR_EQUAL', 2],
  ['GREATER_THAN', 2], ['GREATER_THAN_OR_EQUAL', 2], ['AND', 2], ['OR', 2], ['NOT', 1],
  ['STRINGIFY', 1], ['IS_TRUTHY', 1], ['TERNARY', 3]
]

scripts.push(
  // a plain collection and the four modeled types
  vrun([
    kset(10, [[11, 'Light'], [12, 'Dark']]),
    kvar(20, 'FLOAT', 10, [[11, kfloat(4)], [12, kfloat(8)]], { description: 'spacing' }),
    kvar(21, 'COLOR', 10, [[11, kcolor(RED)], [12, kcolor({ r: 0, g: 0, b: 1, a: 0.5 })]]),
    kvar(22, 'STRING', 10, [[11, ktext('hi')], [12, ktext('')]], { symbolDescription: 'legacy text' }),
    kvar(23, 'BOOLEAN', 10, [[11, kbool(true)], [12, kbool(false)]], { isPublishable: false })
  ]),
  // sortPosition decides the default mode; modes without one follow
  vrun([
    kset(10, [[11, 'B', 'b'], [12, 'A', 'a'], [13, 'None']], { key: 'lib-key', version: 'v1' }),
    kvar(20, 'FLOAT', 10, [[11, kfloat(1)], [12, kfloat(2)], [13, kfloat(3)]])
  ]),
  vrun([kset(10, [[11, 'First'], [12, 'Second', 'a']])]),
  vrun([kset(10, [[11, 'Only']], { isSoftDeleted: true }), kvar(20, 'FLOAT', 10, [[11, kfloat(1)]])]),
  vrun([kset(10, [[11, 'Only']]), kvar(20, 'FLOAT', 10, [[11, kfloat(1)]], { isSoftDeleted: true })]),
  // reported records: no identity, no modes, PAINT, missing collection, unknown mode, no values
  vrun([
    { type: 'VARIABLE_SET', name: 'No guid', variableSetModes: [{ id: vguid(1), name: 'm' }] },
    { type: 'VARIABLE_SET', guid: vguid(2), name: 'No modes' },
    { type: 'VARIABLE_SET', guid: vguid(3), name: 'Empty modes', variableSetModes: [] },
    kset(10, [[11, 'M']]),
    kvar(20, 'PAINT', 10, [[11, kfloat(1)]]),
    kvar(21, 'FLOAT', 99, [[11, kfloat(1)]]),
    kvar(22, 'FLOAT', 10, [[99, kfloat(1)]]),
    kvar(23, 'FLOAT', 10, []),
    { type: 'VARIABLE', name: 'No guid', variableResolvedType: 'FLOAT', variableSetID: { guid: vguid(10) }, variableDataValues: { entries: [{ modeID: vguid(11), variableData: kfloat(1) }] } },
    { type: 'VARIABLE', guid: vguid(24), name: 'No type', variableSetID: { guid: vguid(10) } }
  ]),
  vrun([
    kset(10, [[11, 'M']]),
    kvar(20, 'PAINT', 10, [[11, kfloat(1)]]),
    kvar(21, 'FLOAT', 99, [[11, kfloat(1)]])
  ], { onUnsupported: true }),
  vrun([kset(10, [[11, 'M']]), kvar(20, 'PAINT', 10, [[11, kfloat(1)]])], { onUnsupportedType: true }),
  // the same records with no reporter: the first one throws
  vrun([kset(10, [[11, 'M']]), kvar(20, 'PAINT', 10, [[11, kfloat(1)]])], {}),
  vrun([kset(10, [[11, 'M']]), kvar(21, 'FLOAT', 99, [[11, kfloat(1)]])], {}),
  vrun([{ type: 'VARIABLE_SET', name: 'No guid', variableSetModes: [{ id: vguid(1), name: 'm' }] }], {}),
  // the collection by parentIndex, by key and by key with a version
  vrun([
    kset(10, [[11, 'M']], { key: 'k1', version: 'v1' }),
    kset(30, [[31, 'M']], { key: 'k1', version: 'v2' }),
    kset(40, [[41, 'M']], { key: 'k2' }),
    kset(50, [[51, 'M']], { key: 'k3', version: 'v1' }),
    { ...kvar(20, 'FLOAT', 10, [[11, kfloat(1)]]), variableSetID: undefined, parentIndex: { guid: vguid(10), position: 'a' } },
    kvar(21, 'FLOAT', { assetRef: { key: 'k1', version: 'v2' } }, [[31, kfloat(2)]]),
    kvar(22, 'FLOAT', { assetRef: { key: 'k2' } }, [[41, kfloat(3)]]),
    kvar(23, 'FLOAT', { assetRef: { key: 'k3' } }, [[51, kfloat(4)]]),
    kvar(24, 'FLOAT', { assetRef: { key: 'k1' } }, [[11, kfloat(5)]]),
    kvar(25, 'FLOAT', { assetRef: { key: 'nope', version: 'v1' } }, [[11, kfloat(6)]])
  ]),
  // an ambiguous key and version
  vrun([
    kset(10, [[11, 'M']], { key: 'dup', version: 'v1' }),
    kset(30, [[31, 'M']], { key: 'dup', version: 'v1' }),
    kvar(20, 'FLOAT', 10, [[11, kfloat(1)]])
  ]),
  // aliases by guid and by asset reference; an unresolved one
  vrun([
    kset(10, [[11, 'M']], { key: 'ck' }),
    kvar(20, 'FLOAT', 10, [[11, kfloat(1)]], { key: 'vk', version: 'v1' }),
    kvar(21, 'FLOAT', 10, [[11, kalias('FLOAT', { guid: vguid(20) })]]),
    kvar(22, 'FLOAT', 10, [[11, kalias('FLOAT', { assetRef: { key: 'vk', version: 'v1' } })]]),
    kvar(23, 'FLOAT', 10, [[11, kalias('FLOAT', { assetRef: { key: 'missing' } })]]),
    kvar(24, 'FLOAT', 10, [[11, kalias('FLOAT', {})]])
  ]),
  // formulas: every operator, with literal and alias operands, written and inferred result types
  vrun([
    kset(10, [[11, 'M']]),
    kvar(20, 'FLOAT', 10, [[11, kfloat(2)]]),
    kvar(21, 'BOOLEAN', 10, [[11, kbool(true)]]),
    kvar(22, 'STRING', 10, [[11, ktext('s')]]),
    kvar(23, 'COLOR', 10, [[11, kcolor(RED)]]),
    kvar(30, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), kalias('FLOAT', { guid: vguid(20) })])]]),
    kvar(31, 'FLOAT', 10, [[11, kexpr('FLOAT', 'MULTIPLY', [kalias('FLOAT', { guid: vguid(20) }), kfloat(3)])]]),
    kvar(32, 'BOOLEAN', 10, [[11, kexpr('BOOLEAN', 'GREATER_THAN', [kalias('FLOAT', { guid: vguid(20) }), kfloat(1)])]]),
    kvar(33, 'STRING', 10, [[11, kexpr('STRING', 'STRINGIFY', [kalias('FLOAT', { guid: vguid(20) })])]]),
    kvar(34, 'FLOAT', 10, [[11, kexpr('FLOAT', 'TERNARY', [kalias('BOOLEAN', { guid: vguid(21) }), kfloat(1), kfloat(2)])]]),
    kvar(35, 'FLOAT', 10, [[11, kexpr('FLOAT', 'NEGATE', [kfloat(4)])]]),
    kvar(36, 'BOOLEAN', 10, [[11, kexpr('BOOLEAN', 'IS_TRUTHY', [kalias('STRING', { guid: vguid(22) })])]]),
    kvar(37, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kexpr('FLOAT', 'MULTIPLY', [kfloat(2), kfloat(3)]), kfloat(1)])]]),
    kvar(38, 'COLOR', 10, [[11, kexpr('COLOR', 'TERNARY', [kbool(true), kcolor(RED), kalias('COLOR', { guid: vguid(23) })])]]),
    // a formula of references alone leaves the type to the written one
    kvar(39, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kalias('FLOAT', { guid: vguid(20) }), kalias('FLOAT', { guid: vguid(20) })])]]),
    // result type mismatch, wrong operand types, wrong operand counts, unresolved alias operand
    kvar(40, 'STRING', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), kfloat(2)])]]),
    kvar(41, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), ktext('x')])]]),
    kvar(42, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1)])]]),
    kvar(43, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), kalias('FLOAT', { guid: vguid(999) })])]]),
    kvar(44, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), kfloat(2), kfloat(3)])]]),
    kvar(45, 'FLOAT', 10, [[11, kexpr('FLOAT', 'ADDITION', [])]])
  ]),
  // every operator by itself
  ...OPS_BY_FN.map(([fn, n]) =>
    vrun([
      kset(10, [[11, 'M']]),
      kvar(20, 'FLOAT', 10, [[11, kfloat(2)]]),
      kvar(21, 'BOOLEAN', 10, [[11, kbool(true)]]),
      kvar(30, 'FLOAT', 10, [[11, kexpr('FLOAT', fn, Array.from({ length: n }, (_, i) => (fn === 'TERNARY' ? [kalias('BOOLEAN', { guid: vguid(21) }), kfloat(1), kfloat(2)][i] : fn === 'AND' || fn === 'OR' || fn === 'NOT' ? kalias('BOOLEAN', { guid: vguid(21) }) : kalias('FLOAT', { guid: vguid(20) }))))]])
    ])
  ),
  // COMPOSE_COLOR: literal and alias operands, wrong counts, nested expressions, wrong types
  vrun([
    kset(10, [[11, 'M']]),
    kvar(20, 'COLOR', 10, [[11, kcolor(RED)]]),
    kvar(21, 'FLOAT', 10, [[11, kfloat(50)]]),
    kvar(30, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), kfloat(50)])]]),
    kvar(31, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kalias('COLOR', { guid: vguid(20) }), kalias('FLOAT', { guid: vguid(21) })])]]),
    kvar(32, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED)])]]),
    kvar(33, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), kexpr('FLOAT', 'ADDITION', [kfloat(1), kfloat(2)])])]]),
    kvar(34, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kfloat(1), kfloat(50)])]]),
    kvar(35, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), ktext('x')])]]),
    kvar(36, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), kalias('FLOAT', { guid: vguid(999) })])]]),
    kvar(37, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), kfloat(Number.MAX_VALUE * 10)])]]),
    // a color expression inside a formula cannot be one of its operands
    kvar(38, 'COLOR', 10, [[11, kexpr('COLOR', 'TERNARY', [kbool(true), kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), kfloat(50)]), kcolor(RED)])]])
  ]),
  vrun([
    kset(10, [[11, 'M']]),
    kvar(34, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kfloat(1), kfloat(50)])]])
  ], {}),
  vrun([
    kset(10, [[11, 'M']]),
    kvar(35, 'COLOR', 10, [[11, kexpr('COLOR', 'COMPOSE_COLOR', [kcolor(RED), ktext('x')])]])
  ], {}),
  // unsupported expressions are kept with their aliases and mode keys, or reported when there is no reporter
  vrun([
    kset(10, [[11, 'M']]),
    kvar(20, 'FLOAT', 10, [[11, kfloat(1)]], { key: 'ref', version: '' }),
    kvar(30, 'FLOAT', 10, [[11, kexpr('FLOAT', 'MIN', [kalias('FLOAT', { guid: vguid(20) }), kfloat(2)])]]),
    kvar(31, 'FLOAT', 10, [[11, kexpr('FLOAT', 'MAX', [kalias('FLOAT', { assetRef: { key: 'ref' } }), kalias('FLOAT', { assetRef: { key: 'gone' } })])]]),
    kvar(32, 'STRING', 10, [[11, kdata('EXPRESSION', {
      mapValue: { values: [{ guidKey: vguid(11), value: kalias('STRING', { guid: vguid(20) }) }, { key: 'k', value: ktext('x') }] },
      expressionValue: { expressionFunction: 'UNKNOWN', expressionArguments: [kalias('FLOAT', { guid: vguid(20) })] },
      colorArrayValue: { colors: [kalias('COLOR', { guid: vguid(20) })] },
      fontStyleValue: { asString: kalias('STRING', { guid: vguid(20) }), asFloat: kfloat(1) }
    }, { resolvedDataType: 'STRING' })]]),
    kvar(33, 'FLOAT', 10, [[11, kdata('EXPRESSION', { expressionValue: { expressionFunction: '' } }, { resolvedDataType: 'FLOAT' })]]),
    kvar(34, 'FLOAT', 10, [[11, kdata('EXPRESSION', {}, { resolvedDataType: 'FLOAT' })]])
  ]),
  vrun([kset(10, [[11, 'M']]), kvar(30, 'FLOAT', 10, [[11, kexpr('FLOAT', 'MIN', [kfloat(1)])]])], { onUnsupported: true }),
  vrun([kset(10, [[11, 'M']]), kvar(30, 'FLOAT', 10, [[11, kexpr('FLOAT', 'MIN', [kfloat(1)])]])], {}),
  // value errors: missing, unsupported type, bad data, missing mode id, duplicate modes
  vrun([
    kset(10, [[11, 'M'], [12, 'N']]),
    kvar(20, 'FLOAT', 10, [[11, { dataType: 'FLOAT', resolvedDataType: 'FLOAT' }]]),
    kvar(21, 'FLOAT', 10, [[11, kdata('FLOAT', { textValue: 'x' })]]),
    kvar(22, 'COLOR', 10, [[11, kdata('COLOR', {})]]),
    kvar(23, 'FLOAT', 10, [[11, kdata('FONT_STYLE', {})]]),
    { ...kvar(24, 'FLOAT', 10, []), variableDataValues: { entries: [{ variableData: kfloat(1) }] } },
    kvar(25, 'FLOAT', 10, [[11, kfloat(1)], [11, kfloat(2)]]),
    kvar(26, 'FLOAT', 10, [[11, kfloat(1)], [12, { dataType: 'FLOAT', resolvedDataType: 'FLOAT' }]]),
    { ...kvar(27, 'FLOAT', 10, []), variableDataValues: { entries: [{ modeID: vguid(11) }] } },
    { ...kvar(28, 'FLOAT', 10, []), variableDataValues: {} },
    { ...kvar(29, 'FLOAT', 10, []), variableDataValues: undefined },
    kvar(30, 'FLOAT', 10, [[11, { dataType: 'FLOAT', resolvedDataType: 'FLOAT', value: { floatValue: 1 } }]], { variableResolvedType: 'INT' })
  ]),
  vrun([kset(10, [[11, 'M']]), kvar(20, 'FLOAT', 10, [[11, kdata('FLOAT', { textValue: 'x' })]])], {}),
  vrun([kset(10, [[11, 'M']]), { ...kvar(24, 'FLOAT', 10, []), variableDataValues: { entries: [{ variableData: kfloat(1) }] } }], {}),
  vrun([kset(10, [[11, 'M']]), kvar(23, 'FLOAT', 10, [[11, kdata('FONT_STYLE', {})]])], {}),
  vrun([kset(10, [[11, 'M']]), kvar(40, 'STRING', 10, [[11, kexpr('FLOAT', 'ADDITION', [kfloat(1), kfloat(2)])]])], {}),
  // a mode record without an id throws outright
  vrun([{ type: 'VARIABLE_SET', guid: vguid(10), name: 'x', variableSetModes: [{ name: 'no id' }] }]),
  // plugin data: tokens, mode conditions and attributes, other plugins' entries, bad values
  vrun([
    kset(10, [[11, 'Light'], [12, 'Dark']], {
      pluginData: [
        pd('modeConditions', { '1:11': ' [data-theme="light"] ', '1:12': '@media (prefers-color-scheme: dark)' }),
        pd('modeAttribute', ' data-mode '.trim().replace('-', '_')),
        pd('other', 'kept'),
        pd('token', { unit: 'px' }),
        pd('modeAttribute', 'nope', 'open-pencil'),
        pd('modeConditions', { '1:11': 'x' }, 'someone-else')
      ]
    }),
    kset(30, [[31, 'M']], { pluginData: [pd('modeConditions', { '1:31': '' }), pd('modeAttribute', '9bad')] }),
    kset(40, [[41, 'M']], { pluginData: [pd('modeConditions', 'not json'), pd('modeAttribute', JSON.stringify('x'.repeat(101)))] }),
    kset(50, [[51, 'M']], { pluginData: [pd('modeAttribute', '"theme-mode"')] }),
    kvar(20, 'FLOAT', 10, [[11, kfloat(16)], [12, kfloat(18)]], {
      variableScopes: ['ALL_SCOPES', 'NOT_A_SCOPE', 'GAP'],
      codeSyntax: { entries: [{ platform: 'WEB', value: 'var(--x)' }, { platform: 'NOPE', value: 'a' }, { platform: 'iOS', value: '' }, { platform: 'ANDROID', value: 'x' }, { platform: 'WEB', value: 'var(--y)' }] },
      pluginData: [
        pd('token', { unit: 'rem', expressions: { '1:11': { css: ' 1rem ', resolved: 16 }, '1:12': { css: '1.125rem', resolved: 99 }, '1:99': { css: '3rem' } } }),
        pd('other', 'kept'),
        pd('modeConditions', { a: 'b' })
      ]
    }),
    kvar(21, 'FLOAT', 10, [[11, kfloat(0.1)]], { pluginData: [pd('token', { expressions: { '1:11': { css: '0.1px', resolved: 0.1 } } })] }),
    kvar(22, 'FLOAT', 10, [[11, kalias('FLOAT', { guid: vguid(20) })]], { pluginData: [pd('token', { unit: 'ms', expressions: { '1:11': { css: 'calc(1ms)' } } })] }),
    kvar(23, 'FLOAT', 10, [[11, kfloat(1)]], { pluginData: [pd('token', { unit: 'bogus' })] }),
    kvar(24, 'FLOAT', 10, [[11, kfloat(1)]], { pluginData: [pd('token', { expressions: { '1:11': { css: '' } } })] }),
    kvar(25, 'FLOAT', 10, [[11, kfloat(1)]], { pluginData: [pd('token', 'not json')] }),
    kvar(26, 'FLOAT', 10, [[11, kfloat(1)]], { variableScopes: [], codeSyntax: { entries: [] }, description: '', isPublishable: true }),
    kvar(27, 'FLOAT', 10, [[11, kfloat(1)]], { key: 5, version: null, description: 'd', symbolDescription: 's', isPublishable: false })
  ])
)

// Seeded: random sets, variables, aliases, formulas and plugin data.
function kfuzzData(r: Rng, type: string, ids: { vars: Rec[]; sets: Rec[] }, depth = 0): Rec {
  const aliasable = ids.vars.filter((v) => v.variableResolvedType === type)
  const roll = r()
  if (roll < 0.12 && aliasable.length > 0) {
    const target = pick(r, aliasable)
    return kalias(type, chance(r, 0.7) ? { guid: target.guid } : { assetRef: { key: target.key ?? 'none', ...(target.version ? { version: target.version } : {}) } })
  }
  if (roll < 0.35 && depth < 3) {
    if (type === 'COLOR' && chance(r, 0.4))
      return kexpr('COLOR', 'COMPOSE_COLOR', [kfuzzData(r, 'COLOR', ids, depth + 1), kfuzzData(r, 'FLOAT', ids, depth + 1)].slice(0, chance(r, 0.9) ? 2 : 1))
    const [fn, n] = pick(r, OPS_BY_FN)
    const argType = (i: number): string => {
      if (fn === 'AND' || fn === 'OR' || fn === 'NOT') return 'BOOLEAN'
      if (fn === 'TERNARY') return i === 0 ? 'BOOLEAN' : type
      if (fn === 'STRINGIFY' || fn === 'IS_TRUTHY') return pick(r, ['FLOAT', 'STRING', 'BOOLEAN'])
      if (fn === 'EQUALS' || fn === 'NOT_EQUAL') return type === 'BOOLEAN' ? 'FLOAT' : type
      return 'FLOAT'
    }
    const resultType = chance(r, 0.15) ? pick(r, ['FLOAT', 'STRING', 'BOOLEAN', 'COLOR']) : type
    const count = chance(r, 0.9) ? n : int(r, 0, 4)
    return kexpr(resultType, fn, Array.from({ length: count }, (_, i) => kfuzzData(r, argType(i), ids, depth + 1)))
  }
  if (roll < 0.4) return kexpr(type, pick(r, ['MIN', 'MAX', 'ROUND', '']), [kfuzzData(r, 'FLOAT', ids, depth + 1)])
  switch (type) {
    case 'FLOAT':
      return kfloat(pick(r, [0, 1, 4, 16, 0.1, 100, -3]))
    case 'BOOLEAN':
      return kbool(chance(r, 0.5))
    case 'STRING':
      return ktext(pick(r, ['', 'a', 'héllo', '😀']))
    default:
      return kcolor(col(r))
  }
}

function varFuzzScript(seed: number): unknown[] {
  const r = mulberry32(seed)
  const resources: Rec[] = []
  const ids = { vars: [] as Rec[], sets: [] as Rec[] }
  let next = 100
  const setCount = int(r, 1, 3)
  for (let s = 0; s < setCount; s++) {
    const id = next++
    const modeCount = int(r, 1, 3)
    const modes: Array<[number, string, string?]> = []
    for (let m = 0; m < modeCount; m++) modes.push([next++, `Mode ${m}`, chance(r, 0.4) ? pick(r, ['a', 'b', 'c', '']) : undefined])
    const extra: Rec = {}
    if (chance(r, 0.3)) extra.key = `set-${s}`
    if (chance(r, 0.2)) extra.version = pick(r, ['v1', 'v2'])
    if (chance(r, 0.15)) extra.isSoftDeleted = true
    if (chance(r, 0.4)) {
      const entries: Rec[] = []
      if (chance(r, 0.6)) entries.push(pd('modeConditions', Object.fromEntries(modes.slice(0, int(r, 1, modeCount)).map(([m]) => [`1:${m}`, pick(r, ['[data-x]', ' @media print ', '', 'a'.repeat(chance(r, 0.1) ? 1001 : 5)])]))))
      if (chance(r, 0.5)) entries.push(pd('modeAttribute', pick(r, ['theme', ' mode ', '1x', 'a-b', 'a b', '_ok'])))
      if (chance(r, 0.3)) entries.push(pd('misc', 'x', pick(r, ['pairdraw', 'other'])))
      extra.pluginData = entries
    }
    const set = kset(id, modes, extra)
    if (chance(r, 0.04)) delete set.guid
    if (chance(r, 0.04)) set.variableSetModes = []
    resources.push(set)
    ids.sets.push({ ...set, guid: vguid(id), modes })
  }
  const varCount = int(r, 2, 9)
  for (let v = 0; v < varCount; v++) {
    const set = pick(r, ids.sets)
    const modes = set.modes as Array<[number, string]>
    const type = chance(r, 0.06) ? 'PAINT' : pick(r, ['FLOAT', 'COLOR', 'STRING', 'BOOLEAN'])
    const values: Array<[number, Rec]> = modes
      .filter(() => chance(r, 0.92))
      .map(([m]) => [m, kfuzzData(r, type, ids)])
    if (chance(r, 0.05)) values.push([9999, kfloat(1)])
    const extra: Rec = {}
    if (chance(r, 0.3)) extra.key = `var-${v}`
    if (chance(r, 0.2)) extra.version = pick(r, ['v1', 'v2'])
    if (chance(r, 0.3)) extra.description = pick(r, ['desc', ''])
    if (chance(r, 0.2)) extra.symbolDescription = 'sym'
    if (chance(r, 0.2)) extra.isPublishable = chance(r, 0.5)
    if (chance(r, 0.2)) extra.isSoftDeleted = true
    if (chance(r, 0.3)) extra.variableScopes = Array.from({ length: int(r, 0, 3) }, () => pick(r, ['ALL_SCOPES', 'GAP', 'BOGUS', 'OPACITY']))
    if (chance(r, 0.25)) extra.codeSyntax = { entries: Array.from({ length: int(r, 0, 3) }, () => ({ platform: pick(r, ['WEB', 'ANDROID', 'iOS', 'X']), value: pick(r, ['v', '', 'w']) })) }
    if (chance(r, 0.35)) {
      const token: Rec = {}
      if (chance(r, 0.7)) token.unit = pick(r, ['px', 'rem', '%', 'none', 'zz'])
      if (chance(r, 0.6)) token.expressions = Object.fromEntries(modes.map(([m]) => [`1:${m}`, { css: pick(r, ['1px', ' 2rem ', '']), ...(chance(r, 0.6) ? { resolved: pick(r, [0, 1, 4, 16, 0.1, 100, -3]) } : {}) }]))
      extra.pluginData = [pd('token', chance(r, 0.95) ? token : 'oops'), ...(chance(r, 0.3) ? [pd('other', 'y')] : [])]
    }
    const how = r()
    const setRef: number | Rec = how < 0.7 ? (set.guid as Rec).localID as number : how < 0.85 ? { assetRef: { key: set.key ?? 'none', ...(set.version ? { version: set.version } : {}) } } : { guid: vguid(999) }
    const variable = kvar(next++, type, setRef, values, extra)
    if (chance(r, 0.15)) { variable.parentIndex = { guid: set.guid, position: 'a' }; if (chance(r, 0.5)) delete variable.variableSetID }
    if (chance(r, 0.03)) delete variable.guid
    resources.push(variable)
    ids.vars.push(variable)
  }
  const flags = { onUnsupported: chance(r, 0.85), onUnsupportedExpression: chance(r, 0.7), onUnsupportedType: chance(r, 0.5) }
  return vrun(resources, flags)
}

for (let seed = 1; seed <= 200; seed++) scripts.push(varFuzzScript(seed * 6151))

// =========================================================================
// 22. `reconcileOccurrenceStructure`, `checkpointComponent` and `restoreComponentCheckpoint`:
//     component layers in the graph, occurrence trees beside them, and live edits between.
// =========================================================================
interface Spec {
  sourceId: string
  mainComponentId: string | null
  slotContentId?: string
  children: Spec[]
}

const specFigSource = (id: string | null) => ({
  format: 'fig',
  id,
  orderKey: null,
  editedFields: [],
  fig: {
    rawSize: null,
    rawTransform: null,
    rawNodeFields: {},
    layout: null,
    symbolOverrides: [],
    componentPropAssignments: [],
    derivedSymbolData: [],
    derivedSymbolDataLayoutVersion: null,
    uniformScaleFactor: null
  },
  drawio: null
})

const preorder = (spec: Spec, out: Spec[] = []): Spec[] => {
  out.push(spec)
  for (const child of spec.children) preorder(child, out)
  return out
}

function occFuzzScript(seed: number): unknown[] {
  const r = mulberry32(seed)
  const ops: unknown[] = []
  let nextSource = 10
  let nextNode = 3
  const compIds: string[] = []
  const comps: Spec[] = []
  const grow = (depth: number): Spec => {
    const spec: Spec = { sourceId: `1:${nextSource++}`, mainComponentId: null, children: [] }
    if (depth > 0 && comps.length > 0 && chance(r, 0.2)) {
      const at = int(r, 0, comps.length - 1)
      spec.mainComponentId = compIds[at]
      spec.children = comps[at].children.map((child) => structuredClone(child))
      return spec
    }
    const count = depth >= 2 ? 0 : int(r, depth === 0 ? 1 : 0, 3)
    for (let i = 0; i < count; i++) spec.children.push(grow(depth + 1))
    return spec
  }
  const compCount = int(r, 1, 3)
  for (let c = 0; c < compCount; c++) {
    const tree = grow(0)
    compIds.push(`comp${c}`)
    comps.push(tree)
  }
  // Graph layers, one per occurrence, in pre-order; the layer ids by occurrence position.
  const layerIds: string[][] = []
  const graphParents: string[][] = []
  for (const comp of comps) {
    const ids: string[] = []
    const parents: string[] = []
    const make = (spec: Spec, parent: string, isRoot: boolean) => {
      const id = `0:${nextNode++}`
      ids.push(id)
      parents.push(parent)
      ops.push({ op: 'createNode', type: 'FRAME', parent })
      if (!(chance(r, 0.1) && !isRoot)) ops.push({ op: 'updateNode', id, changes: { source: specFigSource(spec.sourceId) } })
      for (const child of spec.children) make(child, id, false)
    }
    make(comp, '0:1', true)
    layerIds.push(ids)
    graphParents.push(parents)
  }
  // Live edits: move layers among their siblings, delete some.
  const gone = new Set<string>()
  const editCount = int(r, 0, 4)
  for (let e = 0; e < editCount; e++) {
    const k = int(r, 0, compCount - 1)
    const ids = layerIds[k]
    const target = pick(r, ids.slice(1))
    if (!target || gone.has(target)) continue
    if (chance(r, 0.65)) {
      const parent = graphParents[k][ids.indexOf(target)]
      ops.push({ op: 'insertChildAt', id: target, parent, index: int(r, 0, 3) })
    } else {
      ops.push({ op: 'deleteNode', id: target })
      const specs = preorder(comps[k])
      const at = ids.indexOf(target)
      const below = new Set(preorder(specs[at]))
      specs.forEach((spec, i) => {
        if (below.has(spec)) gone.add(ids[i])
      })
    }
  }
  const nodesOf = (k: number, drop = 0): Array<[number, string]> =>
    layerIds[k].flatMap((id, i): Array<[number, string]> => (gone.has(id) || (i > 0 && chance(r, drop)) ? [] : [[i, id]]))
  const components = (drop = 0) =>
    Object.fromEntries(compIds.map((id, k) => [id, { tree: comps[k], nodes: nodesOf(k, drop) }]))
  // A target occurrence tree for a component: children shuffled, some missing, some extra.
  const derive = (spec: Spec): Spec => {
    let kids = spec.children.map(derive)
    if (chance(r, 0.4)) kids = kids.toSorted(() => r() - 0.5)
    if (chance(r, 0.25) && kids.length > 0) kids.splice(int(r, 0, kids.length - 1), 1)
    if (chance(r, 0.2)) kids.splice(int(r, 0, kids.length), 0, { sourceId: `x:${int(r, 0, 99)}`, mainComponentId: null, children: [] })
    const out: Spec = { sourceId: spec.sourceId, mainComponentId: spec.mainComponentId, children: kids }
    if (kids.length > 0 && chance(r, 0.1)) out.slotContentId = `1:${int(r, 1, 50)}`
    return out
  }
  for (let t = 0; t < 3; t++) {
    const k = int(r, 0, compCount - 1)
    const target = derive(comps[k])
    target.mainComponentId = chance(r, 0.9) ? compIds[k] : null
    if (chance(r, 0.05)) target.mainComponentId = 'nope'
    ops.push({ op: 'reconcileOccurrenceStructure', target, components: components(chance(r, 0.3) ? 0.2 : 0) })
  }
  // Checkpoints, as the TS builds them, then restored through the same graph, damaged or not.
  for (let t = 0; t < 3; t++) {
    const k = int(r, 0, compCount - 1)
    const specs = preorder(comps[k])
    const nodes = nodesOf(k, chance(r, 0.3) ? 0.3 : 0)
    const byIndex = new Map(nodes.map(([i, id]) => [i, id]))
    ops.push({ op: 'checkpointComponent', tree: comps[k], nodes })
    const entries: Array<{ path: string[]; nodeId: string; mainComponentId: string | null }> = []
    const visit = (spec: Spec, path: string[]) => {
      const id = byIndex.get(specs.indexOf(spec))
      if (id === undefined) return
      entries.push({ path, nodeId: id, mainComponentId: spec.mainComponentId })
      for (const child of spec.children) visit(child, [...path, child.sourceId])
    }
    visit(comps[k], [])
    const checkpoint = { rootId: layerIds[k][0], nodes: entries.map((entry) => ({ ...entry })) }
    const flaw = pick(r, ['none', 'none', 'none', 'main', 'root', 'rootGone', 'dup', 'path', 'stale', 'swapRoot', 'noMain', 'dropRoot'])
    const pickEntry = () => checkpoint.nodes[int(r, 0, checkpoint.nodes.length - 1)]
    if (flaw === 'main') pickEntry().mainComponentId = 'other'
    if (flaw === 'root') checkpoint.rootId = layerIds[(k + 1) % compCount][0]
    if (flaw === 'rootGone') checkpoint.rootId = '9:99'
    if (flaw === 'dup') checkpoint.nodes.push({ ...pickEntry() })
    if (flaw === 'path') pickEntry().path = ['nope']
    if (flaw === 'stale') pickEntry().nodeId = '9:98'
    if (flaw === 'swapRoot' && checkpoint.nodes.length > 1) checkpoint.nodes[0].nodeId = checkpoint.nodes[1].nodeId
    if (flaw === 'noMain') delete (pickEntry() as { mainComponentId?: string | null }).mainComponentId
    if (flaw === 'dropRoot') checkpoint.nodes.shift()
    const tree = structuredClone(comps[k])
    if (chance(r, 0.1) && tree.children.length > 0) tree.children.push({ ...tree.children[0] })
    if (chance(r, 0.1) && tree.children.length > 0) tree.children.shift()
    ops.push({ op: 'restoreComponentCheckpoint', tree, checkpoint })
  }
  // Lane F3c: the source-child maps and links, on targets derived from the components.
  const f3 = mulberry32(seed * 31 + 7)
  for (let t = 0; t < 4; t++) {
    const k = int(f3, 0, compCount - 1)
    const target = derive(comps[k])
    target.mainComponentId = chance(f3, 0.9) ? compIds[k] : null
    const drop = chance(f3, 0.3) ? 0.25 : 0
    const comps2 = components(drop)
    ops.push({ op: 'mapInstanceSourceChildren', tree: target, components: comps2 })
    ops.push({ op: 'mapMaterializedComponentNodes', tree: target, component: { tree: comps[k], nodes: nodesOf(k, drop) } })
    const occs = preorder(target)
    const made: Array<[number, string]> = []
    occs.forEach((occ, i) => {
      if (chance(f3, 0.08)) return
      const id = `0:${nextNode++}`
      ops.push({ op: 'createNode', type: occ.mainComponentId === null ? 'FRAME' : 'INSTANCE', parent: '0:1' })
      if (occ.mainComponentId !== null && chance(f3, 0.6)) {
        ops.push({ op: 'updateNode', id, changes: { componentId: chance(f3, 0.5) ? layerIds[k][0] : pick(f3, layerIds)[0] } })
      }
      made.push([i, id])
    })
    ops.push({ op: 'linkInstanceSourceChildren', tree: target, nodes: made, components: comps2 })
    for (const [, id] of made.slice(0, 4)) ops.push({ op: 'getNode', id })
  }
  return ops
}

for (let seed = 1; seed <= 150; seed++) scripts.push(occFuzzScript(seed * 4421))

// A checkpoint whose parts are not what the type says: the restore fails or goes on as JavaScript does.
{
  const single = [
    { op: 'createNode', type: 'FRAME', parent: '0:1' },
    { op: 'updateNode', id: '0:3', changes: { source: specFigSource('1:10') } }
  ]
  const tree: Spec = { sourceId: '1:10', mainComponentId: null, children: [] }
  const entry = (more: Record<string, unknown>) => ({ path: [], nodeId: '0:3', mainComponentId: null, ...more })
  const checkpoints: unknown[] = [
    { rootId: '0:3' },
    { rootId: '0:3', nodes: 'ab' },
    { rootId: '0:3', nodes: '' },
    { rootId: '0:3', nodes: 5 },
    { rootId: '0:3', nodes: null },
    { rootId: '0:3', nodes: {} },
    { rootId: '0:3', nodes: [{ nodeId: '0:3', mainComponentId: null }] },
    { rootId: '0:3', nodes: [entry({ path: 'ab' })] },
    { rootId: '0:3', nodes: [entry({ path: 5 })] },
    { rootId: '0:3', nodes: [entry({ path: [5] })] },
    { rootId: '0:3', nodes: [entry({ path: [null] })] },
    { rootId: '0:3', nodes: [null] },
    { rootId: '0:3', nodes: [5] },
    { nodes: [] },
    { rootId: 5, nodes: [] },
    { rootId: '0:3', nodes: [entry({ nodeId: 5 })] },
    { rootId: '0:3', nodes: [entry({ nodeId: null })] },
    { rootId: '0:3', nodes: [{ path: [], mainComponentId: null }] },
    { rootId: '0:3', nodes: [entry({ mainComponentId: 5 })] },
    { rootId: '0:3', nodes: [entry({ mainComponentId: 'x' })] },
    { rootId: '0:3', nodes: [entry({}), entry({})] },
    { rootId: '0:3', nodes: [entry({}), entry({ nodeId: '9:9' })] }
  ]
  scripts.push([...single, ...checkpoints.map((checkpoint) => ({ op: 'restoreComponentCheckpoint', tree, checkpoint }))])
}


// =============================================================================================
// 23. nodeChangeToProps (lane F3c): real records from the five fixtures, then hand-built ones.
// =============================================================================================

const PROPS_FIXTURES = ['circle-text', 'design-system', 'gold-preview', 'slots', 'variable-override-precedence']

type Marked = Record<string, unknown>

/** The blobs a record names, as a compact list with the record's indexes pointing into it. */
function compactBlobs(record: Marked, blobs: Uint8Array[]): { record: Marked; blobs: Marked[] } {
  const kept: Uint8Array[] = []
  const slot = new Map<number, number>()
  const walk = (value: unknown): unknown => {
    if (value instanceof Uint8Array) return value
    if (Array.isArray(value)) return value.map(walk)
    if (value && typeof value === 'object') {
      const out: Record<string, unknown> = {}
      for (const [key, child] of Object.entries(value)) {
        if ((key === 'commandsBlob' || key === 'vectorNetworkBlob') && typeof child === 'number') {
          if (!slot.has(child)) {
            slot.set(child, kept.length)
            kept.push(blobs[child])
          }
          out[key] = slot.get(child)
        } else out[key] = walk(child)
      }
      return out
    }
    return value
  }
  const mapped = walk(record) as Marked
  return {
    record: JSON.parse(encode(mapped)) as Marked,
    blobs: kept.map((blob) => JSON.parse(encode(blob)) as Marked)
  }
}

const fixtureRecordOps: Array<Marked> = []
const fixtureByName = new Map<string, { record: Marked; blobs: Marked[] }>()
for (const name of PROPS_FIXTURES) {
  const file = readFileSync(resolve(ROOT, `rust/parity/fixtures/${name}.fig`))
  const parsed = parseFigBuffer(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength))
  parsed.nodeChanges.forEach((nc, i) => {
    const { record, blobs } = compactBlobs(nc as unknown as Marked, parsed.blobs)
    fixtureByName.set(`${name}:${i}`, { record, blobs })
    // Every fourth record: the recording must stay under what `diff` can read as one string.
    if (i % 4 === 0) fixtureRecordOps.push({ op: 'nodeChangeToProps', record, blobs, metadata: i % 5 === 4 ? 'occurrence' : 'source' })
  })
}
{
  let batch: Marked[] = []
  let size = 0
  for (const op of fixtureRecordOps) {
    const bytes = JSON.stringify(op).length
    if (batch.length > 0 && (batch.length >= 12 || size + bytes > 600_000)) {
      scripts.push(batch)
      batch = []
      size = 0
    }
    batch.push(op)
    size += bytes
  }
  if (batch.length > 0) scripts.push(batch)
}

// =============================================================================================
// 24. nodeChangeToProps: hand-built records. Every case is one op; scripts hold 40 of them.
// =============================================================================================

const g = (sessionID: number, localID: number) => ({ sessionID, localID })
const NAN = { $num: 'NaN' }
const INF = { $num: 'Infinity' }
const NEG0 = { $num: '-0' }
const UNDEF = { $undefined: true }
const UNSET = g(4294967295, 4294967295)

const baseFrame = (): Marked => ({
  guid: g(1, 9),
  parentIndex: { guid: g(0, 1), position: 'a' },
  type: 'FRAME',
  name: 'F',
  size: { x: 100, y: 50 },
  transform: { m00: 1, m01: 0, m02: 10, m10: 0, m11: 1, m12: 20 },
  visible: true
})
const baseText = (): Marked => ({
  ...baseFrame(),
  type: 'TEXT',
  name: 'T',
  fontSize: 16,
  fontName: { family: 'Inter', style: 'Bold Italic', postscript: 'Inter-BoldItalic' },
  textData: { characters: 'Hello' },
  textAutoResize: 'WIDTH_AND_HEIGHT'
})

const handOps: Marked[] = []
const push = (record: Marked, extra: Marked = {}) => handOps.push({ op: 'nodeChangeToProps', record, ...extra })
const patchOf = (base: Marked, patch: Marked): Marked => {
  const out = { ...base }
  for (const [k, v] of Object.entries(patch)) {
    if (v === DELETE) delete out[k]
    else out[k] = v
  }
  return out
}
const DELETE = Symbol('delete') as unknown as never

// -- node types, plugin-data type overrides -------------------------------------------------
for (const type of [undefined, 'DOCUMENT', 'VARIABLE', 'CANVAS', 'FRAME', 'RECTANGLE', 'ROUNDED_RECTANGLE', 'ELLIPSE', 'TEXT', 'LINE', 'STAR', 'REGULAR_POLYGON', 'VECTOR', 'BOOLEAN_OPERATION', 'GROUP', 'SECTION', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE', 'SYMBOL', 'CONNECTOR', 'SHAPE_WITH_TEXT', 'STICKY', 'SLICE', 'TEXT_PATH', 'VARIABLE_SET', 'WHATEVER', '']) {
  push(patchOf(baseFrame(), { type: type === undefined ? DELETE : type }))
}
const plug = (key: string, value: string, pluginID = 'pairdraw') => ({ pluginID, key, value })
for (const [type, extra] of [
  ['FRAME', { componentPropDefs: [{ id: g(1, 2), name: 'v', type: 'VARIANT' }] }],
  ['FRAME', { componentPropDefs: [{ id: g(1, 2), name: 'v', type: 'TEXT' }] }],
  ['FRAME', { pluginData: [plug('nodeType', 'COMPONENT_SET')] }],
  ['FRAME', { pluginData: [plug('nodeType', 'SCRIPT')] }],
  ['FRAME', { pluginData: [plug('nodeType', 'OTHER')] }],
  ['FRAME', { pluginData: [plug('nodeType', 'COMPONENT_SET', 'open-pencil')] }],
  ['RECTANGLE', { pluginData: [plug('nodeType', 'SCRIPT')] }],
  ['FRAME', { pluginData: [plug('nodeType', 'SCRIPT'), plug('nodeType', 'COMPONENT_SET')] }],
  ['FRAME', { resizeToFit: true }],
  ['FRAME', { resizeToFit: true, stackMode: 'NONE' }],
  ['FRAME', { resizeToFit: true, stackMode: 'HORIZONTAL' }],
  ['FRAME', { resizeToFit: false }],
  ['FRAME', { resizeToFit: true, componentPropDefs: [{ id: g(1, 2), name: 'v', type: 'VARIANT' }] }],
  ['RECTANGLE', { resizeToFit: true }],
  ['COMPONENT_SET', {}],
  ['SYMBOL', { componentPropDefs: [{ id: g(1, 2), name: 'v', type: 'VARIANT' }] }]
] as Array<[string, Marked]>) {
  push(patchOf(baseFrame(), { type, ...extra }))
}
for (const operation of [undefined, 'UNION', 'SUBTRACT', 'INTERSECT', 'EXCLUDE', 'XOR', 'WEIRD', null]) {
  push(patchOf(baseFrame(), { type: 'BOOLEAN_OPERATION', booleanOperation: operation === undefined ? DELETE : operation }))
  push(patchOf(baseFrame(), { type: 'RECTANGLE', booleanOperation: operation === undefined ? DELETE : operation }))
}

// -- transforms -----------------------------------------------------------------------------
const rot = (deg: number, tx = 10, ty = 20, flip = 1) => {
  const r = (deg * Math.PI) / 180
  return { m00: flip * Math.cos(r), m01: -Math.sin(r), m02: tx, m10: flip * Math.sin(r), m11: Math.cos(r), m12: ty }
}
const transforms: Array<Marked | null | undefined> = [
  undefined, null, {}, { m00: 1, m01: 0, m02: 5, m10: 0, m11: 1, m12: 6 }, rot(30), rot(90), rot(-45), rot(180), rot(0, 10, 20, -1), rot(30, 10, 20, -1),
  { m00: -1, m01: 0, m02: 100, m10: 0, m11: 1, m12: 0 }, { m00: 1, m01: 0, m02: 0, m10: 0, m11: -1, m12: 50 }, { m00: 0, m01: 0, m02: 1, m10: 0, m11: 0, m12: 2 },
  { m00: NAN, m01: 0, m02: 1, m10: 0, m11: 1, m12: 2 }, { m00: 1, m01: 0, m02: NAN, m10: 0, m11: 1, m12: INF }, { m00: 2, m01: 1, m02: 3, m10: 1, m11: 2, m12: 4 },
  { m02: 7, m12: 8 }, { m00: 1, m01: 0, m02: NEG0, m10: 0, m11: 1, m12: NEG0 }
]
for (const type of ['FRAME', 'LINE', 'DOCUMENT', 'VARIABLE', 'TEXT', 'VECTOR']) {
  for (const transform of transforms) {
    push(patchOf(baseFrame(), { type, transform: transform === undefined ? DELETE : transform }))
  }
}
for (const size of [undefined, null, {}, { x: 0, y: 0 }, { x: -5, y: 10 }, { x: NAN, y: 3 }, { x: 1e9, y: 1e-9 }, { x: 5 }, { y: 5 }]) {
  push(patchOf(baseFrame(), { size: size === undefined ? DELETE : size, transform: rot(30) }))
  push(patchOf(baseFrame(), { type: 'LINE', size: size === undefined ? DELETE : size, transform: rot(30, 3, 4, -1) }))
  push(patchOf(baseFrame(), { size: size === undefined ? DELETE : size }))
}

// -- scalar sweeps: each value alone on a frame, a few on text too --------------------------
const sweeps: Record<string, unknown[]> = {
  opacity: [0, 0.5, null, NAN, NEG0],
  visible: [false, null, 0],
  locked: [true, null],
  internalOnly: [true, false, null],
  blendMode: ['MULTIPLY', null],
  name: ['', null, 'Name', 'Ünï'],
  styleType: ['FILL', 'TEXT', 'EFFECT', 'GRID', 'NONE', null, 5],
  strokeWeight: [0, 3.5, null, NAN],
  strokeAlign: ['INSIDE', 'OUTSIDE', 'CENTER', 'weird', null],
  strokeCap: ['ROUND', 'NONE', 'ARROW_LINES', null],
  strokeJoin: ['BEVEL', 'ROUND', null],
  dashPattern: [[2, 3], [], null],
  miterLimit: [2, null],
  borderTopWeight: [2], borderRightWeight: [3], borderBottomWeight: [4], borderLeftWeight: [5],
  borderStrokeWeightsIndependent: [true, null],
  mask: [true, null], maskType: ['OUTLINE', 'ALPHA', 'LUMINANCE', 'FOO', null], maskIsOutline: [true],
  autoRename: [false, null],
  frameMaskDisabled: [false, true], resizeToFit: [true, false, null],
  scrollDirection: ['HORIZONTAL', 'VERTICAL', 'BOTH', 'NONE', 'x', null],
  scrollBehavior: ['FIXED_WHEN_CHILD_OF_SCROLLING_FRAME', 'STICKY_SCROLLS', 'SCROLLS', 'x', null],
  horizontalConstraint: ['CENTER', 'MAX', 'STRETCH', 'SCALE', 'MIN', 'x', null],
  verticalConstraint: ['CENTER', 'MAX', 'STRETCH', 'SCALE', 'MIN', 'x', null],
  cornerRadius: [0, 8, null, NAN],
  rectangleTopLeftCornerRadius: [4, null], rectangleTopRightCornerRadius: [5], rectangleBottomRightCornerRadius: [6], rectangleBottomLeftCornerRadius: [7],
  rectangleCornerRadiiIndependent: [true, null], cornerSmoothing: [0.6, null],
  count: [2, 3, 5, 60, 100, NAN, null, -4], starInnerScale: [0, 0.5, 1, 2, -1, NAN, INF, null],
  minSize: [{ value: { x: 10, y: 20 } }, { value: { x: 0, y: -1 } }, { value: { x: NAN } }, {}, null, { value: null }],
  maxSize: [{ value: { x: 10, y: 20 } }, { value: { x: 0, y: -1 } }, { value: { x: INF, y: 5 } }, {}, null],
  targetAspectRatio: [{ value: { x: 16, y: 9 } }, { value: { x: 1 } }, { value: null }, {}, null, { value: { x: 0, y: 0 } }],
  styleIdForFill: [{ guid: g(1, 2) }, { guid: UNSET }, null, 5, {}, { guid: null }],
  styleIdForStrokeFill: [{ guid: g(1, 3) }], styleIdForText: [{ guid: g(1, 4) }], styleIdForEffect: [{ guid: g(1, 5) }], styleIdForGrid: [{ guid: g(1, 6) }],
  layoutGrids: [[{ type: 'GRID', pattern: 'GRID', visible: true, sectionSize: 10 }], [], null, {}, 'x'],
  guides: [[{ axis: 'X', offset: 10, guid: g(2, 3) }, { axis: 'Y', offset: 20 }, { axis: 'Z', offset: 5 }, { axis: 'X', offset: NAN }, { axis: 'X', offset: 'a' }, null, 5, { axis: 'X', offset: 3, guid: { sessionID: 'a', localID: 1 } }, { axis: 'Y', offset: INF }], [], null, {}],
  shapeWithTextType: ['ELLIPSE', 'SQUARE', 'WEIRD', null], shapeUserHeight: [40, -3, NAN, 0, null], shapeTruncates: [true, false],
  componentKey: ['k1', null, 5], sourceLibraryKey: ['lib', 5], publishID: [g(2, 3), UNSET, null, { sessionID: 1 }, 'x'], overrideKey: [g(3, 4), UNSET],
  sharedSymbolVersion: ['v1', 3], publishedVersion: ['p'], isPublishable: [true, 'yes'], isSymbolPublishable: [true], propsAreBubbled: [true], symbolDescription: ['desc', 5],
  symbolLinks: [[{ uri: 'a', displayName: 'b', displayText: 'c' }, { uri: 5 }, { displayName: 'x' }], null, []],
  version: ['1'], key: ['k'], description: ['d'], styleDescription: ['sd'], sortPosition: ['s'], derivedSymbolDataLayoutVersion: [3, 'x', null],
  hyperlink: [{ url: 'https://x.y' }], lockMode: ['x'], documentColorProfile: ['SRGB'], backgroundColor: [{ r: 1, g: 0, b: 0, a: 1 }]
}
for (const [key, values] of Object.entries(sweeps)) {
  for (const value of values) {
    push(patchOf(baseFrame(), { [key]: value }))
    if (['opacity', 'blendMode', 'strokeWeight', 'cornerRadius', 'count', 'starInnerScale', 'shapeWithTextType', 'shapeUserHeight', 'shapeTruncates'].includes(key)) {
      push(patchOf(baseFrame(), { type: key.startsWith('shape') ? 'SHAPE_WITH_TEXT' : key === 'count' || key === 'starInnerScale' ? 'STAR' : 'RECTANGLE', [key]: value }))
    }
  }
}
for (const value of ['ELLIPSE', 'SQUARE', 'WEIRD', null, 5, 'DIAMOND']) {
  for (const extra of [{}, { shapeUserHeight: 30 }, { shapeTruncates: true }]) {
    push(patchOf(baseFrame(), { type: 'SHAPE_WITH_TEXT', shapeWithTextType: value, ...extra }))
  }
}

// -- text -----------------------------------------------------------------------------------
const textSweeps: Record<string, unknown[]> = {
  fontSize: [12, null, 0],
  fontName: [{ family: 'Roboto', style: 'Regular' }, { family: 'Roboto', style: '' }, { family: 'Roboto' }, null, { style: 'Light' }, { family: 'Inter', style: 'Black Italic' }, { family: 'Inter', style: 'Weird Style' }],
  textData: [{ characters: 'abc' }, { characters: '' }, {}, null, { characters: 'a\nb', lines: [{ lineType: 'ORDERED_LIST', indentationLevel: 1 }, { lineType: 'PLAIN' }] }, { characters: 'ab', styleOverrideTable: [{ styleID: 1, lineHeight: { value: 20, units: 'PIXELS' } }], characterStyleIDs: [0, 1] }],
  textAlignHorizontal: ['CENTER', 'RIGHT', 'JUSTIFIED', null],
  textAlignVertical: ['CENTER', 'BOTTOM', null],
  textAutoResize: ['NONE', 'HEIGHT', 'WIDTH_AND_HEIGHT', 'TRUNCATE', null],
  textCase: ['UPPER', 'LOWER', 'TITLE', null],
  textDecoration: ['UNDERLINE', 'STRIKETHROUGH', 'NONE', 'x', null],
  textDecorationStyle: ['DOTTED', 'WAVY', null], textDecorationThickness: [{ value: 2, units: 'PIXELS' }, null, {}], textDecorationSkipInk: [false, null],
  textUnderlineOffset: [{ value: 3, units: 'PIXELS' }, null], textDecorationFillPaints: [[{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], null, []],
  leadingTrim: ['CAP_HEIGHT', null], lineHeight: [{ value: 24, units: 'PIXELS' }, { value: 150, units: 'PERCENT' }, { value: 100, units: 'PERCENT' }, { value: 1.5, units: 'RAW' }, null, { value: 24, units: 'WHAT' }],
  letterSpacing: [{ value: 2, units: 'PIXELS' }, { value: 5, units: 'PERCENT' }, null, { value: 0, units: 'PERCENT' }],
  maxLines: [3, null], listSpacing: [4], paragraphSpacing: [8, null], paragraphIndent: [12], hangingList: [true],
  detachOpticalSizeFromFontSize: [true, false, null], textTruncation: ['ENDING', 'DISABLED', null],
  fontVariations: [[{ axisTag: 2003265652, value: 700 }], [], null], toggledOnOTFeatures: [['LIGA']], toggledOffOTFeatures: [['KERN']],
  pluginData: [[plug('textDirection', 'RTL')], [plug('textDirection', 'LTR')], [plug('textDirection', 'AUTO')], [plug('textDirection', 'weird')], [plug('textDirection', 'RTL', 'open-pencil')], []],
  textPathStart: [{ tValue: 0.5, forward: false }, null]
}
for (const [key, values] of Object.entries(textSweeps)) {
  for (const value of values) push(patchOf(baseText(), { [key]: value }))
}
// A first line shorter than the text's line height, and a range that sets its own.
const baselines = (lineHeight: number, first = 0, end = 5) => [{ position: { x: 0, y: 14 }, lineY: 0, lineHeight, lineAscent: 14, firstCharacter: first, endCharacter: end, width: 40 }]
for (const lineHeightSpec of [{ value: 30, units: 'PIXELS' }, { value: 12, units: 'PIXELS' }, { value: 100, units: 'PERCENT' }, { value: 30, units: 'RAW' }]) {
  for (const baseLine of [baselines(18), baselines(40), baselines(NAN), [], baselines(18, 0, 3)]) {
    for (const autoResize of ['NONE', 'HEIGHT']) {
      push(patchOf(baseText(), { textAutoResize: autoResize, lineHeight: lineHeightSpec, derivedTextData: { layoutSize: { x: 60, y: 40 }, baselines: baseLine } }))
    }
  }
}
for (const [ids, start, end, table] of [
  [[0, 1, 1, 0, 2], 0, 5, [{ styleID: 1, lineHeight: { value: 10, units: 'PIXELS' } }]],
  [[0, 0, 0, 0, 0], 0, 5, [{ styleID: 1, lineHeight: { value: 10, units: 'PIXELS' } }]],
  [[0, 1, 1, 0, 2], 3, 5, [{ styleID: 1, lineHeight: { value: 10, units: 'PIXELS' } }]],
  [[0, 1, 1, 0, 2], 0, 1, [{ styleID: 1, lineHeight: { value: 10, units: 'PIXELS' } }]],
  [[0, 2], 0, 5, [{ styleID: 2, fontSize: 9 }]],
  [[0, 2], 0, 5, [{ lineHeight: { value: 5, units: 'PIXELS' } }]],
  [[5], -1, 5, [{ styleID: 5, lineHeight: { value: 5, units: 'PIXELS' } }]],
  [[5, 0], 0, -1, [{ styleID: 5, lineHeight: { value: 5, units: 'PIXELS' } }]]
] as Array<[number[], number, number, Marked[]]>) {
  push(patchOf(baseText(), {
    lineHeight: { value: 30, units: 'PIXELS' },
    textData: { characters: 'Hello', characterStyleIDs: ids, styleOverrideTable: table },
    derivedTextData: { layoutSize: { x: 60, y: 40 }, baselines: baselines(18, start, end) }
  }))
}
// Fixed-size text with lines of its own: the saved height.
for (const lines of [
  [{ position: { x: 0, y: 14 }, lineY: -4, lineHeight: 20, lineAscent: 14, firstCharacter: 0, endCharacter: 3 }, { position: { x: 0, y: 34 }, lineHeight: 20, lineAscent: 14, firstCharacter: 3, endCharacter: 5 }],
  [{ position: { x: 0, y: 14 }, lineHeight: 20, lineAscent: 14 }],
  [{ position: { x: 0, y: 14 }, lineHeight: NAN, lineAscent: 14 }],
  [{ lineHeight: 20 }]
]) {
  push(patchOf(baseText(), { textAutoResize: 'NONE', derivedTextData: { layoutSize: { x: 60, y: 40 }, baselines: lines } }))
}
for (const derived of [null, {}, { layoutSize: null }, { layoutSize: { x: 1 } }, { layoutSize: { x: 60, y: 40 } }]) {
  push(patchOf(baseText(), { derivedTextData: derived }))
}

// -- layout ---------------------------------------------------------------------------------
const stackSweeps: Record<string, unknown[]> = {
  stackMode: ['HORIZONTAL', 'VERTICAL', 'GRID', 'NONE', null, 'x'],
  stackPrimarySizing: ['RESIZE_TO_FIT', 'RESIZE_TO_FIT_WITH_IMPLICIT_SIZE', 'FIXED', null],
  stackCounterSizing: ['RESIZE_TO_FIT', 'RESIZE_TO_FIT_WITH_IMPLICIT_SIZE', 'FIXED', null],
  stackPrimaryAlignItems: ['CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_EVENLY', 'MIN', 'x', null],
  stackJustify: ['CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_EVENLY'],
  stackCounterAlignItems: ['CENTER', 'MAX', 'STRETCH', 'BASELINE', 'MIN', 'x', null],
  stackCounterAlign: ['CENTER', 'MAX', 'STRETCH', 'BASELINE'],
  stackWrap: ['WRAP', 'NO_WRAP', null], stackPositioning: ['ABSOLUTE', 'AUTO', null],
  stackChildPrimaryGrow: [1, 0, null], stackChildAlignSelf: ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE', 'AUTO', 'x', null],
  stackCounterAlignContent: ['SPACE_BETWEEN', 'AUTO', 'x', null], stackReverseZIndex: [true, null], strokesIncludedInLayout: [true, null], bordersTakeSpace: [true],
  stackSpacing: [8, null], stackCounterSpacing: [4, null],
  stackPadding: [10, null], stackVerticalPadding: [1], stackHorizontalPadding: [2], stackPaddingBottom: [3], stackPaddingRight: [4],
  gridChildHorizontalAlign: [0, 1, 2, 3, 4, -1, 1.5, 'MIN', 'CENTER', 'MAX', 'AUTO', 'x', null, true],
  gridChildVerticalAlign: [0, 3, 'MAX', 'x', null],
  pluginData: [[plug('layoutDirection', 'RTL')], [plug('layoutDirection', 'LTR')], [plug('layoutDirection', 'x')], [plug('primaryAxisAlign', 'SPACE_AROUND')], [plug('primaryAxisAlign', 'x')]]
}
for (const [key, values] of Object.entries(stackSweeps)) {
  for (const value of values) {
    push(patchOf(baseFrame(), { [key]: value }))
    push(patchOf(baseFrame(), { stackMode: 'HORIZONTAL', [key]: value }))
    push(patchOf(baseFrame(), { stackMode: 'VERTICAL', stackPrimarySizing: 'RESIZE_TO_FIT', [key]: value }))
  }
}
for (const [mode, primary, counter, fills, strokes] of [
  ['HORIZONTAL', 'RESIZE_TO_FIT', 'FIXED', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], undefined],
  ['VERTICAL', 'FIXED', 'RESIZE_TO_FIT', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: false }], undefined],
  ['VERTICAL', 'FIXED', 'RESIZE_TO_FIT', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: false }], [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1 }]],
  ['HORIZONTAL', 'FIXED', 'FIXED', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], undefined],
  ['NONE', 'RESIZE_TO_FIT', 'FIXED', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], undefined],
  ['GRID', 'RESIZE_TO_FIT', 'FIXED', [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], undefined],
  ['HORIZONTAL', 'RESIZE_TO_FIT', 'FIXED', [], undefined],
  ['HORIZONTAL', 'RESIZE_TO_FIT', 'FIXED', undefined, undefined]
] as Array<[string, string, string, Marked[] | undefined, Marked[] | undefined]>) {
  for (const transform of [rot(0), rot(20, 5, 6, -1)]) {
    push(patchOf(baseFrame(), { stackMode: mode, stackPrimarySizing: primary, stackCounterSizing: counter, fillPaints: fills ?? DELETE, strokePaints: strokes ?? DELETE, transform }))
  }
}

// -- grids ----------------------------------------------------------------------------------
const track = (id: number, position: string) => ({ id: g(7, id), position })
const sizing = (entries: Marked[]) => ({ entries })
const gridBase = (): Marked => patchOf(baseFrame(), {
  stackMode: 'GRID',
  gridRows: { entries: [track(1, 'a'), track(2, 'b')] },
  gridColumns: { entries: [track(3, 'a'), track(4, 'b'), track(5, 'c')] },
  gridRowsSizing: sizing([{ id: g(7, 1), trackSize: { minSizing: { type: 'FIXED', value: 30 }, maxSizing: { type: 'FLEX', value: 2 } } }, { id: g(7, 2), trackSize: { maxSizing: { type: 'HUG' } } }]),
  gridColumnsSizing: sizing([{ id: g(7, 3), trackSize: { minSizing: { type: 'FIXED', value: 40 } } }, { id: g(7, 4), trackSize: { maxSizing: { type: 'FIXED', value: -3 } } }, { id: g(7, 5), trackSize: { maxSizing: { type: 'HUG', value: 5 } } }]),
  gridRowGap: 4, gridColumnGap: 6
})
push(gridBase())
for (const patch of [
  { gridRows: { entries: [track(2, 'b'), track(1, 'a')] } },
  { gridRows: { entries: [track(2, 'z'), { position: 'a' }, track(1, 'a')] } },
  { gridRows: { entries: [{ id: g(7, 1) }, { id: g(7, 2) }] } },
  { gridRows: { entries: [] } }, { gridRows: {} }, { gridRows: null }, { gridColumns: DELETE },
  { gridRowsSizing: DELETE }, { gridRowsSizing: null }, { gridColumnsSizing: sizing([]) },
  { gridRowsSizing: sizing([{ trackSize: { maxSizing: { type: 'FLEX' } } }, { id: g(7, 2) }, { id: g(7, 1), trackSize: {} }]) },
  { gridRowsSizing: sizing([{ id: g(7, 1), trackSize: { maxSizing: { type: 'FLEX', value: NAN } } }, { id: g(7, 2), trackSize: { maxSizing: { type: 'FLEX', value: -1 } } }]) },
  { gridRowsSizing: sizing([{ id: g(7, 1), trackSize: { maxSizing: { type: 'FIXED', value: NAN } } }, { id: g(7, 2), trackSize: { maxSizing: { type: 'HUG', value: 3 } } }]) },
  { gridRowsSizing: sizing([{ id: g(7, 1), trackSize: { maxSizing: { type: 'FIXED', value: INF } } }, { id: g(7, 2), trackSize: { maxSizing: { type: 'HUG', value: -1 } } }]) },
  { gridRowGap: -1 }, { gridRowGap: NAN }, { gridColumnGap: INF }, { gridRowGap: DELETE, gridColumnGap: DELETE }, { gridRowGap: null }, { gridRowGap: NEG0 },
  { stackMode: 'HORIZONTAL' }
] as Marked[]) {
  push(patchOf(gridBase(), patch))
}

// -- paints, effects, annotations, status, export, plugin data ------------------------------
const solid = (a = 1, visible?: boolean) => ({ type: 'SOLID', color: { r: 1, g: 0.5, b: 0.25, a }, opacity: 1, ...(visible === undefined ? {} : { visible }) })
for (const [fillPaints, strokePaints] of [
  [[solid()], [solid()]], [[], []], [null, null], [undefined, undefined], [[solid(), solid(0.5, false)], [solid(1, false)]], [[solid(1, false)], undefined], [undefined, [solid()]]
] as Array<[Marked[] | null | undefined, Marked[] | null | undefined]>) {
  for (const extra of [{}, { strokeWeight: 2, strokeAlign: 'INSIDE', dashPattern: [1, 2], strokeCap: 'ROUND', strokeJoin: 'BEVEL' }]) {
    push(patchOf(baseFrame(), { fillPaints: fillPaints === undefined ? DELETE : fillPaints, strokePaints: strokePaints === undefined ? DELETE : strokePaints, ...extra }))
  }
}
const shadow = (extra: Marked = {}) => ({ type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 1, y: 2 }, radius: 4, spread: 1, visible: true, blendMode: 'NORMAL', showShadowBehindNode: false, ...extra })
for (const effects of [
  [shadow()], [shadow({ type: 'INNER_SHADOW' })], [shadow({ type: 'LAYER_BLUR' })], [shadow({ type: 'BACKGROUND_BLUR' })], [shadow({ type: 'FOREGROUND_BLUR' })],
  [shadow({ type: 'REPEAT' }), shadow({ radius: 9 })], [shadow({ offset: DELETE, radius: DELETE, spread: DELETE, visible: DELETE, blendMode: DELETE, showShadowBehindNode: DELETE, color: DELETE })],
  [shadow({ offset: null, radius: null, spread: null, visible: null, blendMode: null, showShadowBehindNode: null })],
  [{ type: 'NOISE' }], [{ type: 'NOISE', noiseType: 'DUOTONE', color: { r: 1, g: 0, b: 0, a: 1 }, secondaryColor: { r: 0, g: 1, b: 0, a: 1 } }], [{ type: 'NOISE', noiseType: 'DUOTONE', color: { r: 1, g: 0, b: 0, a: 1 } }],
  [{ type: 'NOISE', noiseType: 'MULTITONE', opacity: 0.5, noiseSize: { x: 2, y: 500 }, density: 0.3, seed: 4 }], [{ type: 'NOISE', noiseType: 'MULTITONE', opacity: NAN, noiseSize: { x: NAN, y: -3 }, density: 4, seed: NAN }],
  [{ type: 'NOISE', noiseType: 'MONOTONE', noiseSize: {}, density: null }], [{ type: 'NOISE', seed: 5 }], [{ type: 'GRAIN' }], [{ type: 'GRAIN', radius: 3, noiseSize: { x: 3, y: 4 }, clipToShape: false, seed: 2, blendMode: 'MULTIPLY' }], [{ type: 'GRAIN', noiseSize: { x: INF }, seed: INF }],
  [], null, {}, [{}], [null], [{ type: 5 }], [{ type: 'constructor' }], [shadow({ type: '__proto__' })]
] as unknown[]) {
  push(patchOf(baseFrame(), { effects }))
}
for (const annotations of [
  [{ label: 'a', labelV2: 'b', properties: [{ type: 'FILL' }, { type: 'WIDTH' }, { type: 'NOPE' }, {}], categoryId: g(2, 3) }], [{}], [{ label: '', labelV2: 'only' }], [{ label: 'only' }], [{ properties: null, categoryId: null }], [], null, [{ properties: [null] }], [null]
] as unknown[]) {
  push(patchOf(baseFrame(), { annotations }))
}
for (const measurements of [
  [{ id: g(1, 1), fromNode: g(1, 2), toNode: g(1, 3), fromNodeSide: 'LEFT', toSameSide: true, innerOffsetRelative: 0.5, outerOffsetFixed: 3, freeText: 'hi' }], [{}], [], null, [null]
] as unknown[]) {
  push(patchOf(baseFrame(), { measurements }))
}
for (const sectionStatusInfo of [{ status: 'BUILD' }, { status: 'COMPLETED' }, { status: 'NONE' }, { status: 'x' }, {}, null, 'x', []]) {
  push(patchOf(baseFrame(), { sectionStatusInfo }))
  for (const stored of ['"ready-for-dev"', '"completed"', '"review"', '""', '5', 'nope']) {
    push(patchOf(baseFrame(), { sectionStatusInfo, pluginData: [plug('status', stored)] }))
  }
}
const exportEntry = (extra: Marked) => ({ scale: 2, format: 'png', ...extra })
for (const stored of [
  [exportEntry({})], [exportEntry({ scale: 5000 }), exportEntry({ scale: 0.001, format: 'webp', quality: 50.6 })], [exportEntry({ quality: 500 }), exportEntry({ quality: -5, format: 'jpg' })], [exportEntry({ format: 'gif' })],
  [exportEntry({ scale: NAN })], [exportEntry({ scale: '2' })], [exportEntry({ quality: null })], [], {}, 'x', [exportEntry({}), null], [exportEntry({ format: 'drawio' }), exportEntry({ format: 'pptx' }), exportEntry({ format: 'html' }), exportEntry({ format: 'pdf' }), exportEntry({ format: 'svg' })]
] as unknown[]) {
  push(patchOf(baseFrame(), { pluginData: [plug('exportSettings', JSON.stringify(stored))] }))
  push(patchOf(baseFrame(), { pluginData: [plug('exportSettings', JSON.stringify(stored))], exportSettings: [{ imageType: 'JPEG' }] }))
}
push(patchOf(baseFrame(), { pluginData: [plug('exportSettings', 'not json')], exportSettings: [{ imageType: 'PNG' }] }))
for (const native of [
  [{ imageType: 'PNG', constraint: { type: 'CONTENT_SCALE', value: 3 } }], [{ imageType: 'JPEG', constraint: { type: 'CONTENT_SCALE', value: 9999 } }], [{ imageType: 'SVG' }, { imageType: 'PDF', constraint: { type: 'CONTENT_WIDTH', value: 3 } }],
  [{ imageType: 0 }, { imageType: 1 }, { imageType: 2 }, { imageType: 3 }, { imageType: 4 }, { imageType: 'WEBP' }], [{ imageType: 'PNG', constraint: { type: 0, value: 2 } }], [{ imageType: 'PNG', constraint: { type: 0, value: NAN } }],
  [{ imageType: 'PNG', constraint: [] }], [{ imageType: 'PNG', constraint: 5 }], [null, 5, [], {}], [], null
] as unknown[]) {
  push(patchOf(baseFrame(), { exportSettings: native }))
}
const lib = (extra: Marked) => ({ identity: { libraryId: 'l', assetKey: 'a', revisionId: 'r' }, sourceNodeId: '1:2', readOnly: true, ...extra })
for (const stored of [lib({}), lib({ sourceNodeId: 5, readOnly: 'x' }), lib({ sourceNodeId: DELETE, readOnly: DELETE }), { identity: { libraryId: 'l', assetKey: 'a' } }, { identity: { libraryId: 'l', assetKey: 'a', revisionId: 5 } }, {}, null, [], 'x', lib({ extra: 1 })] as unknown[]) {
  push(patchOf(baseFrame(), { pluginData: [plug('librarySource', JSON.stringify(stored))] }))
}
push(patchOf(baseFrame(), { pluginData: [plug('librarySource', 'nope')] }))
const mesh = (extra: Marked = {}) => ({ kind: 'fill', index: 0, columns: 1, rows: 1, points: Array.from({ length: 4 }, (_, i) => ({ position: { x: i % 2, y: i >> 1 }, color: { r: 1, g: 0, b: 0, a: 1 } })), ...extra })
for (const stored of [
  [mesh()], [mesh({ kind: 'stroke' })], [mesh({ index: 3 })], [mesh({ columns: 2 })], [mesh({ columns: 0 })], [mesh({ columns: 1.5 })], [mesh({ index: -1 })], [mesh({ kind: 'x' })], [mesh({ points: [] })], [mesh({ points: [null, null, null, null] })], [mesh({ points: DELETE })],
  [mesh(), mesh({ kind: 'stroke', index: 0 }), { bad: 1 }], [], {}, 'x', [mesh({ columns: 2, rows: 1, points: Array.from({ length: 6 }, () => ({ position: { x: 0, y: 0 }, color: { r: 0, g: 0, b: 0, a: 1 } })) })]
] as unknown[]) {
  for (const [fills, strokes] of [[[solid()], [solid()]], [[solid()], undefined], [undefined, undefined]] as Array<[Marked[] | undefined, Marked[] | undefined]>) {
    push(patchOf(baseFrame(), { pluginData: [plug('meshFills', JSON.stringify(stored))], fillPaints: fills ?? DELETE, strokePaints: strokes ?? DELETE }))
  }
}
for (const stored of [{ x: 1, y: 2, width: 30, height: 40 }, { x: 1, y: 2, width: 0, height: 40 }, { x: NaN, y: 2, width: 3, height: 4 }, { x: 1, y: 2, width: 3 }, null, [], 'x', { x: 1e308, y: 1e308, width: 1e308, height: 1e308 }] as unknown[]) {
  push(patchOf(baseFrame(), { type: 'TEXT_PATH', pluginData: [plug('textPathBox', JSON.stringify(stored))] }))
}
// A null where a number goes reads as 0 in arithmetic: transform entries, glyph positions and sizes.
for (const key of ['m00', 'm01', 'm02', 'm10', 'm11', 'm12']) {
  for (const bad of [null, DELETE, '5', true]) {
    const transform: Marked = { m00: 1, m01: 0, m02: 10, m10: 0, m11: 1, m12: 20 }
    if (bad === DELETE) delete transform[key]
    else transform[key] = bad
    push(patchOf(baseFrame(), { transform }))
    push(patchOf(baseFrame(), { type: 'LINE', transform: { ...transform, m10: 0.5 } }))
  }
}
for (const bad of [null, DELETE, '7', true]) {
  const glyph = (i: number, position: Marked): Marked => ({ commandsBlob: i, position, fontSize: 40, firstCharacter: i, advance: 0.5, rotation: 0.3 })
  const position: Marked = { x: -30, y: 20 }
  if (bad === DELETE) delete position.x
  else position.x = bad
  const record = patchOf(baseText(), {
    type: 'TEXT_PATH',
    derivedTextData: { layoutSize: { x: 60, y: 40 }, glyphs: [glyph(0, { x: 5, y: 6 }), glyph(0, position)] }
  })
  push(record, { blobs: [{ $bytes: [1, 0, 0, 128, 63, 0, 0, 0, 64] }] })
  push(patchOf(record, { derivedTextData: { layoutSize: { x: 60, y: 40 }, glyphs: [glyph(0, { x: 5, y: bad === DELETE ? undefined : bad })] } }), { blobs: [{ $bytes: [1, 0, 0, 128, 63, 0, 0, 0, 64] }] })
}
for (const stored of [
  { url: 'https://example.com/', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'http://localhost:3000/a?b=c#d', width: 8192, height: 1, preset: 'p', refreshedAt: '2024-12-31T23:59:59.999Z' },
  { url: 'file:///x', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 0, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 8193, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800.5, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: '', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: 'x'.repeat(41), refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: 'desktop', refreshedAt: '2023-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T24:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00Z' },
  { url: 'https://EXAMPLE.com/', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/' + 'a'.repeat(2000), width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: '', width: 800, height: 600, preset: 'desktop', refreshedAt: '2024-02-29T10:00:00.000Z' },
  { url: 'https://example.com/', width: 800, height: 600, preset: 'desktop' }, [], null, 'x', {}
] as unknown[]) {
  push(patchOf(baseFrame(), { pluginData: [plug('browserNode', JSON.stringify(stored)), plug('other', 'keep'), { pluginID: 'someone', key: 'browserNode', value: 'x' }] }))
  push(patchOf(baseFrame(), { pluginData: [{ pluginID: 'open-pencil', key: 'browserNode', value: JSON.stringify(stored) }, plug('browserNode', 'nope')] }))
}
push(patchOf(baseFrame(), { pluginData: [plug('browserNode', 'not json')] }))
push(patchOf(baseFrame(), { pluginData: [{ pluginID: 'pairdraw', key: 'browserNode' }] }))
push(patchOf(baseFrame(), { pluginData: [{ pluginID: 'x', key: 'k', value: 'v' }, { pluginID: 'y' }, {}], pluginRelaunchData: [{ pluginID: 'p', command: 'c', message: 'm', isDeleted: true }, {}] }))
push(patchOf(baseFrame(), { pluginData: null, pluginRelaunchData: null }))

// -- variables ------------------------------------------------------------------------------
const alias = (s: number, l: number) => ({ value: { alias: { guid: g(s, l) } }, dataType: 'ALIAS', resolvedDataType: 'FLOAT' })
const consume = (field: unknown, data: unknown) => ({ variableField: field, variableData: data })
const expr = (fn: unknown, args: unknown[]) => ({ value: { expressionValue: { expressionFunction: fn, expressionArguments: args } }, dataType: 'EXPRESSION', resolvedDataType: 'FLOAT' })
const lit = (n: number) => ({ value: { floatValue: n }, dataType: 'FLOAT', resolvedDataType: 'FLOAT' })
const mulExpr = (n: number) => expr('MULTIPLY', [alias(1, 5), lit(n)])
for (const entries of [
  [consume('OPACITY', alias(1, 5))], [consume('CORNER_RADIUS', alias(1, 5)), consume('STACK_SPACING', alias(1, 6))], [consume('OPACITY', mulExpr(2))], [consume('WIDTH', mulExpr(0.5)), consume('FONT_SIZE', expr('ADDITION', [alias(1, 5), lit(1)]))],
  [consume('OPACITY', lit(1))], [consume('OPACITY', { value: { floatValue: 1 }, dataType: 'FLOAT' }), consume('NO_SUCH_FIELD', alias(1, 5))], [consume(null, alias(1, 5)), consume('', alias(1, 5)), consume(5, alias(1, 5))],
  [consume('OPACITY', expr('DIVIDE', [alias(1, 5), lit(4)]))], [consume('OPACITY', expr('SUBTRACTION', [alias(1, 5), lit(4)]))], [consume('OPACITY', expr('WHATEVER', [alias(1, 5)]))], [consume('OPACITY', expr('MULTIPLY', []))],
  [consume('OPACITY', expr('MULTIPLY', [alias(1, 5), alias(1, 6)]))], [consume('OPACITY', expr('MULTIPLY', [lit(2), lit(3)]))], [consume('OPACITY', expr('NEGATE', [alias(1, 5)]))],
  [consume('TEXT_DATA', { value: { alias: { guid: g(1, 9) } }, dataType: 'ALIAS', resolvedDataType: 'STRING' })], [consume('VISIBLE', { value: { alias: { guid: g(1, 9) } }, dataType: 'ALIAS', resolvedDataType: 'BOOLEAN' })],
  [consume('OPACITY', null)], [consume('OPACITY', {})], [consume('OPACITY', { value: { alias: {} }, dataType: 'ALIAS' })], [consume('OPACITY', { value: { alias: { guid: UNSET } }, dataType: 'ALIAS' })], [consume('LINE_HEIGHT', alias(1, 5)), consume('LETTER_SPACING', alias(1, 6)), consume('PARAGRAPH_SPACING', alias(1, 7))],
  [consume('STACK_PADDING_LEFT', alias(1, 5)), consume('STACK_PADDING_TOP', alias(1, 6)), consume('STACK_PADDING_RIGHT', alias(1, 7)), consume('STACK_PADDING_BOTTOM', alias(1, 8))],
  [consume('STROKE_WEIGHT', alias(1, 5)), consume('BORDER_TOP_WEIGHT', alias(1, 6)), consume('BORDER_BOTTOM_WEIGHT', alias(1, 6)), consume('BORDER_LEFT_WEIGHT', alias(1, 6)), consume('BORDER_RIGHT_WEIGHT', alias(1, 6))],
  [consume('GRID_ROW_GAP', alias(1, 5)), consume('GRID_COLUMN_GAP', alias(1, 5)), consume('STACK_COUNTER_SPACING', alias(1, 5)), consume('MIN_WIDTH', alias(1, 5)), consume('MAX_HEIGHT', alias(1, 5))],
  [], null, {}
] as unknown[]) {
  const wrap = Array.isArray(entries) ? { entries } : entries
  push(patchOf(baseFrame(), { variableConsumptionMap: wrap }))
  push(patchOf(baseFrame(), { parameterConsumptionMap: wrap }))
  push(patchOf(baseFrame(), { variableConsumptionMap: wrap, parameterConsumptionMap: wrap, pluginData: [plug('boundVariables', JSON.stringify({ 'fills/0/color': '1:1', opacity: '9:9', 'effects/0/radius': '3:3', cornerRadius: 5, '7': 'x' }))] }))
  push(patchOf(baseText(), { variableConsumptionMap: wrap }))
}
const bound = (value: unknown) => ({ pluginData: [plug('boundVariables', typeof value === 'string' ? value : JSON.stringify(value))] })
for (const value of [
  { opacity: '1:1', 'fills/0/color': '1:2', 'fills/1/color': '1:3', 'strokes/0/color': '1:4', 'effects/0/color': '1:5', 'effects/1/radius': '1:6', 'effects/9/spread': '1:7', 'layoutGrids/0/count': '1:8', '3': '1:9', '1': 'a' },
  { opacity: 5 }, {}, [], null, 'x', { 'effects/0/a\nb': '1:1' }
] as unknown[]) {
  for (const extra of [
    {}, { fillPaints: [solid()] }, { strokePaints: [solid()] }, { fillPaints: [{ ...solid(), colorVar: { value: { alias: { guid: g(5, 5) } } } }], strokePaints: [{ ...solid(), colorVar: { value: { alias: { guid: g(5, 6) } } } }, solid()] },
    { effects: [shadow({ type: 'REPEAT' }), shadow(), shadow({ radiusVar: { value: { alias: { guid: g(6, 1) } } }, spreadVar: { value: { alias: { guid: g(6, 2) } } }, xVar: { value: { alias: { guid: g(6, 3) } } }, yVar: { value: { alias: { guid: g(6, 4) } } }, colorVar: { value: { alias: { guid: g(6, 5) } } } })] },
    { effects: [null, {}, 5] }, { effects: null }, { effects: [shadow({ type: 'GRAIN' }), shadow({ type: 'NOISE' }), shadow({ radiusVar: null })] },
    { layoutGrids: [{ numSectionsVar: { value: { alias: { guid: g(7, 1) } } }, offsetVar: { value: { alias: { guid: g(7, 2) } } }, sectionSizeVar: { value: { alias: { guid: g(7, 3) } } }, gutterSizeVar: { value: { alias: { guid: g(7, 4) } } } }, null, {}] },
    { layoutGrids: [{ numSectionsVar: null, offsetVar: {}, sectionSizeVar: { value: {} } }] }
  ] as Marked[]) {
    push(patchOf(baseFrame(), { ...bound(value), ...extra }))
  }
}
push(patchOf(baseFrame(), { pluginData: [plug('boundVariables', 'nope')] }))
for (const entries of [
  [{ variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 7) }, { variableSetID: { guid: g(1, 8) }, variableModeID: g(1, 9) }],
  [{ variableSetID: { guid: g(1, 6) } }, { variableModeID: g(1, 7) }, { variableSetID: {}, variableModeID: g(1, 7) }, {}], [{ variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 7) }, { variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 10) }],
  [], null
] as unknown[]) {
  push(patchOf(baseFrame(), { variableModeBySetMap: { entries } }))
}
push(patchOf(baseFrame(), { variableModeBySetMap: null }))
push(patchOf(baseFrame(), { variableModeBySetMap: {} }))

// -- components -----------------------------------------------------------------------------
const def = (extra: Marked) => ({ id: g(0, 4), name: 'Variant', initialValue: { textValue: { characters: 'Primary' } }, type: 'VARIANT', preferredValues: { stringValues: ['Primary', 'Secondary'] }, ...extra })
for (const defs of [
  [def({})], [def({ type: 'TEXT' })], [def({ type: 'BOOL', initialValue: { boolValue: true } })], [def({ type: 'BOOLEAN', initialValue: { boolValue: false } })],
  [def({ type: 'INSTANCE_SWAP', initialValue: { guidValue: g(3, 4) }, preferredValues: { instanceSwapValues: [{ key: 'k1' }, {}, { key: 'k2' }] } })],
  [def({ type: 'SLOT', preferredValues: { instanceSwapValues: [] }, slotPropConfig: { stretchChildOnInsert: true, displayByDefault: true, minChildren: 1, maxChildren: 4, allowPreferredValuesOnly: true } })],
  [def({ type: 'SLOT', slotPropConfig: {} }), def({ type: 'SLOT', slotPropConfig: { minChildren: 0 } }), def({ type: 'SLOT' })],
  [def({ type: 'OTHER' }), def({ type: DELETE }), def({ type: null })], [def({ id: DELETE }), def({ name: DELETE }), def({ name: '' }), def({ id: null })],
  [def({ description: 'desc' }), def({ description: '' })], [def({ initialValue: DELETE }), def({ initialValue: null }), def({ initialValue: 5 }), def({ initialValue: { boolValue: true } }), def({ initialValue: { textValue: 'plain' } }), def({ initialValue: { textValue: {} } }), def({ initialValue: { textValue: null, guidValue: g(1, 1) } }), def({ initialValue: {} })],
  [def({ preferredValues: DELETE }), def({ preferredValues: null }), def({ preferredValues: {} })], [], null
] as unknown[]) {
  for (const type of ['COMPONENT', 'INSTANCE', 'FRAME', 'SYMBOL']) {
    push(patchOf(baseFrame(), { type, componentPropDefs: defs }))
  }
}
for (const refs of [
  [{ defID: g(0, 4), componentPropNodeField: 'VISIBLE' }, { defID: g(0, 5), componentPropNodeField: 'TEXT_DATA' }, { defID: g(0, 6), componentPropNodeField: 'OVERRIDDEN_SYMBOL_ID' }, { defID: g(0, 7), componentPropNodeField: 'SLOT_CONTENT_ID' }],
  [{ defID: g(0, 4), componentPropNodeField: 0 }, { defID: g(0, 5), componentPropNodeField: 1 }, { defID: g(0, 6), componentPropNodeField: 2 }, { defID: g(0, 7), componentPropNodeField: 4 }, { defID: g(0, 8), componentPropNodeField: 3 }],
  [{ defID: g(0, 4), componentPropNodeField: 'VISIBLE', isDeleted: true }, { componentPropNodeField: 'VISIBLE' }, { defID: g(0, 4) }, { defID: g(0, 4), componentPropNodeField: 'OTHER' }, { defID: g(0, 4), componentPropNodeField: NAN }],
  [], null
] as unknown[]) {
  push(patchOf(baseFrame(), { type: 'INSTANCE', componentPropRefs: refs }))
}
const assign = (extra: Marked) => ({ defID: g(0, 4), ...extra })
for (const assignments of [
  [assign({ value: { textValue: { characters: 'x' } } }), assign({ defID: g(0, 5), value: { boolValue: true } }), assign({ defID: g(0, 6), value: { guidValue: g(9, 9) } })],
  [assign({ varValue: { value: { textValue: 'Pro' } } }), assign({ defID: g(0, 5), varValue: { value: { boolValue: false } } }), assign({ defID: g(0, 6), varValue: { value: { symbolIdValue: { guid: g(5, 6) } } } }), assign({ defID: g(0, 7), varValue: { value: { textDataValue: { characters: 'td' } } } })],
  [assign({ value: {} , varValue: { value: { textValue: 'fallback' } } }), assign({ defID: g(0, 5), value: null }), assign({ defID: g(0, 6) }), assign({ defID: g(0, 7), varValue: {} }), assign({ defID: DELETE, value: { boolValue: true } })],
  [assign({ value: { boolValue: false } }), assign({ value: { boolValue: true } })], [], null
] as unknown[]) {
  for (const type of ['INSTANCE', 'FRAME']) push(patchOf(baseFrame(), { type, componentPropAssignments: assignments }))
}
for (const [specs, defs, name] of [
  [[{ propDefId: g(0, 4), value: 'Primary' }, { propDefId: g(0, 5), value: 'Large' }], [def({}), def({ id: g(0, 5), name: 'Size' })], 'x'],
  [[{ propDefId: g(0, 4), value: 'Primary' }, { propDefId: g(0, 9) }, { value: 'v' }], [def({})], 'a=b'],
  [[{ propDefId: g(0, 4), value: 'Primary' }], [], 'Type=Solid, Color=Dark'], [[{ propDefId: g(0, 4), value: 'Primary' }], DELETE, 'Type=Solid'], [DELETE, [def({})], 'Size = XS , Shape=Round=ed, , nokey, =v, 12=a, 3=b, k='],
  [DELETE, DELETE, 'noequals'], [DELETE, DELETE, '='], [DELETE, DELETE, DELETE], [[], [def({})], 'A=1'], [DELETE, DELETE, null], [[{ propDefId: g(0, 4), value: 'a' }, { propDefId: g(0, 4), value: 'b' }], [def({}), def({})], 'q'],
  [[{ propDefId: g(0, 4), value: 'Primary' }], [def({ name: '7' })], 'x']
] as Array<[unknown, unknown, unknown]>) {
  for (const type of ['COMPONENT', 'INSTANCE']) push(patchOf(baseFrame(), { type, variantPropSpecs: specs, componentPropDefs: defs, name }))
}
for (const symbolData of [{ symbolID: g(5, 6) }, { symbolID: g(5, 6), symbolOverrides: [{ guidPath: { guids: [g(1, 2)] }, fillGeometry: [{ commandsBlob: 0 }] }], uniformScaleFactor: 2 }, {}, null, { symbolID: UNSET }, { uniformScaleFactor: 'x' }, { symbolOverrides: null }]) {
  push(patchOf(baseFrame(), { type: 'INSTANCE', symbolData }, ), { blobs: [{ $bytes: [1, 2, 3] }] })
}
push(patchOf(baseFrame(), { type: 'INSTANCE', derivedSymbolData: [{ guidPath: { guids: [g(1, 2)] }, vectorData: { vectorNetworkBlob: 0 } }], derivedSymbolDataLayoutVersion: 2 }), { blobs: [{ $bytes: [9] }] })
push(patchOf(baseFrame(), { type: 'INSTANCE', derivedSymbolData: [{ vectorData: { vectorNetworkBlob: 5 } }, { commandsBlob: -1 }, { commandsBlob: 'x' }, { commandsBlob: 1.5 }, { commandsBlob: 0 }] }), { blobs: [{ $bytes: [9] }], metadata: 'source' })
push(patchOf(baseFrame(), { type: 'INSTANCE', symbolData: { symbolID: g(1, 2) } }), { metadata: 'occurrence' })
for (const metadata of ['occurrence', 'source', 'other', undefined]) push(patchOf(baseFrame(), { stackMode: 'HORIZONTAL', stackSpacing: 3, bordersTakeSpace: true }), metadata === undefined ? {} : { metadata })
push(patchOf(baseFrame(), { guid: DELETE, parentIndex: DELETE }))
push(patchOf(baseFrame(), { guid: null, parentIndex: { position: 'z' } }))
push(patchOf(baseFrame(), { parentIndex: null }))
push(baseFrame(), { blobs: DELETE })

// -- prototype ------------------------------------------------------------------------------
const act = (extra: Marked = {}): Marked => ({ connectionType: 'INTERNAL_NODE', navigationType: 'NAVIGATE', transitionNodeID: g(3, 4), transitionType: 'DISSOLVE', transitionDuration: 0.3, easingType: 'OUT_CUBIC', ...extra })
const inter = (extra: Marked = {}, actions: unknown = [act()]): Marked => ({ id: g(8, 1), event: { interactionType: 'ON_CLICK' }, actions, ...extra })
const protoCase = (interactions: unknown, extra: Marked = {}, op: Marked = {}) =>
  push(patchOf(baseFrame(), { prototypeInteractions: interactions, ...extra }), op)
for (const trigger of ['ON_CLICK', 'ON_HOVER', 'ON_PRESS', 'MOUSE_ENTER', 'MOUSE_LEAVE', 'AFTER_TIMEOUT', 'ON_DRAG', 'ON_KEY_DOWN', 'MOUSE_DOWN', '', null, 5]) {
  protoCase([inter({ event: { interactionType: trigger, transitionTimeout: 1.5 } })])
}
for (const interaction of [
  inter({ event: DELETE }), inter({ event: {} }), inter({ event: { interactionType: 'ON_CLICK', interactionMaintained: true, interactionDuration: 2 } }), inter({ isDeleted: true }), inter({ isDeleted: false }), inter({ id: DELETE }), inter({ id: UNSET }),
  inter({}, []), inter({ actions: DELETE }), inter({}, [act(), act({ transitionNodeID: g(3, 5) })]), inter({ stateManagementVersion: 2 }), inter({ extraKey: { a: 1 } }), inter({ id: { sessionID: 'x', localID: 1 } }), inter({ id: { sessionID: NAN, localID: 1 } }),
  inter({ isDeleted: 'yes' }), inter({ event: 5 }), inter({ actions: 'x' }), inter({}, [5]), inter({}, [null])
] as Marked[]) {
  protoCase([interaction])
}
for (const action of [
  { connectionType: 'BACK' }, { connectionType: 'CLOSE' }, { connectionType: 'URL' }, { connectionType: 'NONE' }, { connectionType: DELETE }, { connectionType: null },
  { navigationType: 'OVERLAY' }, { navigationType: 'SWAP_STATE' }, { navigationType: 'SCROLL_TO' }, { navigationType: 'SWAP' }, { navigationType: '' }, { navigationType: DELETE }, { navigationType: 'toString' }, { navigationType: null },
  { transitionNodeID: DELETE }, { transitionNodeID: UNSET }, { transitionNodeID: null }, { transitionNodeID: { sessionID: 1 } },
  { transitionType: 'SMART_ANIMATE' }, { transitionType: 'DISSOLVE' }, { transitionType: 'SCROLL_ANIMATE' }, { transitionType: 'SLIDE_IN' }, { transitionType: DELETE }, { transitionDuration: DELETE }, { transitionDuration: NAN }, { transitionDuration: 'x' },
  ...['LINEAR', 'IN_CUBIC', 'OUT_CUBIC', 'INOUT_CUBIC', 'IN_BACK_CUBIC', 'OUT_BACK_CUBIC', 'INOUT_BACK_CUBIC', 'SPRING', 'GENTLE_SPRING', 'SPRING_PRESET_ONE', 'SPRING_PRESET_TWO', 'SPRING_PRESET_THREE', 'CUSTOM_CUBIC', 'CUSTOM_SPRING', 'BOUNCY', 'hasOwnProperty', '', DELETE].map((easingType) => ({ easingType })),
  { easingType: 'CUSTOM_CUBIC', easingFunction: [0.1, 0.2, 0.3, 0.4] }, { easingType: 'CUSTOM_CUBIC', easingFunction: [0.1, 0.2, 0.3] }, { easingType: 'CUSTOM_CUBIC', easingFunction: [] }, { easingType: 'CUSTOM_CUBIC', easingFunction: [1, 2, 3, 4, 5] }, { easingType: 'CUSTOM_CUBIC', easingFunction: [0, 0, 0, 0] },
  { easingType: 'CUSTOM_SPRING', easingFunction: [1, 200, 20, 0.5] }, { easingType: 'CUSTOM_SPRING', easingFunction: [1, 200, 20] }, { easingType: 'CUSTOM_SPRING', easingFunction: [1, 200] }, { easingType: 'CUSTOM_SPRING', easingFunction: DELETE }, { easingType: 'LINEAR', easingFunction: [1, 2, 3, 4] },
  { easingType: 'CUSTOM_CUBIC', easingFunction: ['a'] }, { easingType: 'CUSTOM_CUBIC', easingFunction: 'abcd' }, { overlayRelativePosition: { x: 1, y: 2 } }, { overlayRelativePosition: { x: 1 } }, { extra: 1 }
] as Marked[]) {
  protoCase([inter({}, [act(action)])])
}
for (const [position, extra] of [['TOP_LEFT', {}], ['BOTTOM_CENTER', {}], ['CENTER', {}], ['SOMEWHERE', {}], ['TOP_RIGHT', { transitionNodeID: g(9, 9) }]] as Array<[string, Marked]>) {
  protoCase([inter({}, [act({ navigationType: 'OVERLAY', ...extra })])], {}, { placements: { '3:4': position, '5:5': 'TOP_CENTER' } })
}
protoCase([inter({}, [act({ navigationType: 'OVERLAY' })])], {}, { placements: {} })
protoCase([inter({}, [act({ navigationType: 'OVERLAY' })])], {}, { placements: null })
const variableValue = (extra: Marked) => ({ value: extra, dataType: 'FLOAT', resolvedDataType: 'FLOAT' })
for (const action of [
  { connectionType: 'SET_VARIABLE', targetVariableID: g(4, 4), targetVariableValue: { boolValue: true } },
  { connectionType: 'SET_VARIABLE', targetVariableID: g(4, 4), targetVariableValue: { floatValue: 3 } },
  { connectionType: 'SET_VARIABLE', targetVariableID: g(4, 4), targetVariableValue: { textValue: 'hi' } },
  { connectionType: 'SET_VARIABLE', targetVariableID: g(4, 4), targetVariableValue: { colorValue: { r: 1, g: 0, b: 0, a: 1 } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { alias: { guid: g(4, 5) } } }, { connectionType: 'SET_VARIABLE', targetVariableValue: { alias: g(4, 6) } }, { connectionType: 'SET_VARIABLE', targetVariableValue: { floatValue: 1 } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { alias: {} } }, { connectionType: 'SET_VARIABLE', targetVariableValue: {} }, { connectionType: 'SET_VARIABLE', targetVariableValue: null }, { connectionType: 'SET_VARIABLE' }, { connectionType: 'SET_VARIABLE', targetVariableValue: 5 },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { floatValue: NAN } }, { connectionType: 'SET_VARIABLE', targetVariableID: UNSET, targetVariableValue: { floatValue: 1 } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'ADDITION', expressionArguments: [variableValue({ floatValue: 1 }), variableValue({ alias: { guid: g(4, 7) } })] } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'WHATEVER', expressionArguments: [] } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'KEYFRAME', expressionArguments: [variableValue({}), variableValue({ floatValue: 1 })] } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'KEYFRAME', expressionArguments: [5] } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'NOT' } } }, { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 'NOT', expressionArguments: [null] } } },
  { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: { expressionFunction: 5 } } }, { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: {} } }, { connectionType: 'SET_VARIABLE', targetVariableValue: { expressionValue: null, floatValue: 3 } },
  { connectionType: 'SET_VARIABLE_MODE', targetVariableSetID: { guid: g(4, 8) }, targetVariableModeID: g(4, 9) }, { connectionType: 'SET_VARIABLE_MODE' }, { connectionType: 'SET_VARIABLE_MODE', targetVariableSetID: {}, targetVariableModeID: DELETE }, { connectionType: 'SET_VARIABLE_MODE', targetVariableSetID: 5 },
  { connectionType: 'CONDITIONAL', conditionalActions: [{ condition: variableValue({ boolValue: true }), actions: [act(), { connectionType: 'BACK' }] }, { actions: [{ connectionType: 'CLOSE' }] }] },
  { connectionType: 'CONDITIONAL', conditionalActions: [{ condition: null, actions: [] }] }, { connectionType: 'CONDITIONAL', conditionalActions: [{ condition: 5 }] }, { connectionType: 'CONDITIONAL', conditionalActions: [{ condition: {}, actions: [] }] },
  { connectionType: 'CONDITIONAL', conditionalActions: [{ actions: [{ connectionType: 'URL' }] }] }, { connectionType: 'CONDITIONAL', conditionalActions: [{ actions: [null] }] }, { connectionType: 'CONDITIONAL', conditionalActions: [{ actions: 'x' }] }, { connectionType: 'CONDITIONAL', conditionalActions: [null] }, { connectionType: 'CONDITIONAL', conditionalActions: [] }, { connectionType: 'CONDITIONAL' },
  { connectionType: 'CONDITIONAL', conditionalActions: [{ actions: [{ connectionType: 'CONDITIONAL', conditionalActions: [{ actions: [act({ transitionNodeID: g(3, 4), navigationType: 'OVERLAY' })] }] }] }] },
  { connectionType: 'CONDITIONAL', conditionalActions: [{ condition: variableValue({ expressionValue: { expressionFunction: 'EQUALS', expressionArguments: [variableValue({ floatValue: 1 }), variableValue({ floatValue: 1 })] } }) }] }
] as Marked[]) {
  protoCase([inter({}, [action])], {}, { placements: { '3:4': 'TOP_LEFT' } })
}
protoCase(DELETE), protoCase(null), protoCase([]), protoCase({}), protoCase('x'), protoCase([null]), protoCase([5]), protoCase([inter(), inter({ id: g(8, 2) }, [act({ connectionType: 'URL' })]), inter({ id: g(8, 3) })])

// -- text on a path -------------------------------------------------------------------------
// Real records are derived from circle-text; their blobs ride along.
const textPathBase = fixtureByName.get('circle-text:7')
const vectorBase = fixtureByName.get('circle-text:6')
const geomBase = fixtureByName.get('circle-text:3')
function bytesOf(commands: Array<[number, ...number[]]>): number[] {
  const out: number[] = []
  for (const [command, ...coords] of commands) {
    out.push(command)
    const view = new DataView(new ArrayBuffer(4))
    for (const c of coords) {
      view.setFloat32(0, c, true)
      for (let i = 0; i < 4; i++) out.push(view.getUint8(i))
    }
  }
  return out
}
if (textPathBase && geomBase && vectorBase) {
  const withBlobs = (base: { record: Marked; blobs: Marked[] }, patch: Marked, more: number[][] = []) => {
    const blobs = [...base.blobs, ...more.map((b) => ({ $bytes: b }))]
    return push(patchOf(base.record, patch), { blobs })
  }
  const extraAt = (base: { blobs: Marked[] }) => base.blobs.length
  const n0 = extraAt(textPathBase)
  push(textPathBase.record, { blobs: textPathBase.blobs })
  for (const [x, y] of [[-50, -30], [500, 500], [-5, 10], [10, -5], [300, 10], [10, 300], [0, 0], [20, 20]]) {
    const geometry = bytesOf([[1, x, y], [2, x + 40, y + 10], [3, x + 5, y + 5, x + 9, y + 9], [4, 1, 2, 3, 4, 5, 6], [0]])
    for (const keys of [['fillGeometry'], ['strokeGeometry'], ['fillGeometry', 'strokeGeometry']]) {
      const patch: Marked = {}
      for (const k of keys) patch[k] = [{ windingRule: 'NONZERO', commandsBlob: n0 }]
      withBlobs(textPathBase, patch, [geometry])
    }
  }
  const bad = bytesOf([[1, -20, -20], [9, 1, 2]])
  withBlobs(textPathBase, { fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: n0 }] }, [bad])
  withBlobs(textPathBase, { fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: n0 }] }, [[1, 0, 0, 0, 0, 0, 0, 0]])
  withBlobs(textPathBase, { fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: n0 }] }, [[2, 0, 0, 0, 0, 0, 0, 0, 0, 3]])
  withBlobs(textPathBase, { fillGeometry: [{ windingRule: 'EVENODD', commandsBlob: n0 }, { windingRule: 'NONZERO', commandsBlob: n0 + 1 }] }, [bytesOf([[1, -9, -9]]), bytesOf([[2, 99, 99]])])
  withBlobs(textPathBase, { fillGeometry: [], strokeGeometry: [] })
  // Glyphs that lie outside the box.
  for (const [dx, dy] of [[-300, 0], [0, -300], [900, 0], [0, 900], [-30, -30], [3, 3]]) {
    const record = structuredClone(textPathBase.record) as Marked
    const derived = record.derivedTextData as { glyphs?: Array<{ position?: { x: number; y: number } }> } | undefined
    for (const glyph of derived?.glyphs ?? []) if (glyph.position) { glyph.position.x += dx; glyph.position.y += dy }
    push(record, { blobs: textPathBase.blobs })
    for (const box of [{ x: 3, y: 4, width: 50, height: 60 }, { x: -3, y: -4, width: 5, height: 6 }]) {
      push({ ...record, pluginData: [plug('textPathBox', JSON.stringify(box))] }, { blobs: textPathBase.blobs })
    }
  }
  for (const patch of [
    { vectorData: { ...(textPathBase.record.vectorData as Marked), normalizedSize: { x: 0, y: 5 } } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), normalizedSize: { x: 5, y: -1 } } },
    { vectorData: { ...(textPathBase.record.vectorData as Marked), normalizedSize: { x: NAN, y: 5 } } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), normalizedSize: DELETE } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), normalizedSize: { y: 5 } } },
    { vectorData: { ...(textPathBase.record.vectorData as Marked), vectorNetworkBlob: -1 } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), vectorNetworkBlob: 99 } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), vectorNetworkBlob: 'a' } }, { vectorData: { ...(textPathBase.record.vectorData as Marked), vectorNetworkBlob: DELETE } },
    { vectorData: { ...(textPathBase.record.vectorData as Marked), styleOverrideTable: DELETE } }, { vectorData: null }, { vectorData: DELETE }, { textPathStart: DELETE }, { textPathStart: { tValue: 0.3 } }, { textPathStart: { forward: false } }, { textPathStart: null },
    { type: 'TEXT' }, { type: 'VECTOR' }
  ] as Marked[]) {
    withBlobs(textPathBase, patch)
  }
  // Vector networks: stroke joins from vertices.
  push(vectorBase.record, { blobs: vectorBase.blobs })
  for (const patch of [{ strokeJoin: DELETE }, { strokeJoin: 'ROUND' }, { vectorData: DELETE }, { fillGeometry: DELETE }, { strokeGeometry: DELETE }, { arcData: { startingAngle: 1 } }, { arcData: {} }, { arcData: null }, { arcData: { startingAngle: 0, endingAngle: 3, innerRadius: 0.5 } }] as Marked[]) {
    withBlobs(vectorBase, patch)
    withBlobs(geomBase, patch)
  }
}

// -- real records with one field removed or nulled ------------------------------------------
const MUTATION_BASES: Array<[string, number]> = [
  ['circle-text', 3], ['circle-text', 6], ['circle-text', 7], ['design-system', 19], ['design-system', 20], ['design-system', 21], ['design-system', 29], ['design-system', 30],
  ['slots', 5], ['slots', 7], ['slots', 12], ['slots', 25], ['gold-preview', 37], ['gold-preview', 38], ['gold-preview', 43], ['gold-preview', 78], ['gold-preview', 79],
  ['gold-preview', 186], ['gold-preview', 192], ['gold-preview', 193], ['gold-preview', 194], ['variable-override-precedence', 3], ['variable-override-precedence', 5],
  ['variable-override-precedence', 190], ['variable-override-precedence', 196], ['variable-override-precedence', 197], ['variable-override-precedence', 198]
]
for (const [name, index] of MUTATION_BASES) {
  const base = fixtureByName.get(`${name}:${index}`)
  if (!base) continue
  for (const [key, value] of Object.entries(base.record)) {
    if (key === 'type') continue
    push(patchOf(base.record, { [key]: DELETE }), { blobs: base.blobs })
    if (value !== null) push(patchOf(base.record, { [key]: null }), { blobs: base.blobs })
    if (value && typeof value === 'object' && !Array.isArray(value) && Object.keys(value).length <= 14) {
      for (const inner of Object.keys(value)) {
        push(patchOf(base.record, { [key]: patchOf(value as Marked, { [inner]: DELETE }) }), { blobs: base.blobs })
      }
    }
  }
}

// Bad op arguments.
handOps.push({ op: 'nodeChangeToProps' })
handOps.push({ op: 'nodeChangeToProps', record: 5 })
handOps.push({ op: 'nodeChangeToProps', record: [] })
handOps.push({ op: 'nodeChangeToProps', record: null })
handOps.push({ op: 'nodeChangeToProps', record: baseFrame(), placements: 5 })
handOps.push({ op: 'nodeChangeToProps', record: baseFrame(), placements: [] })
handOps.push({ op: 'nodeChangeToProps', record: baseFrame(), placements: { '3:4': 5 } })
handOps.push({ op: 'nodeChangeToProps', record: baseFrame(), blobs: [] })
for (const blobs of [5, null, 'x', {}, [5], [null], [{ $bytes: [300] }], [{ $bytes: [-1] }], [{ $bytes: [1.5] }], [{ $bytes: 'x' }], [{ $bytes: [1], extra: 1 }], [{ $buffer: [1, 2] }], [{ $bytes: [] }], [[1, 2]]]) {
  handOps.push({ op: 'nodeChangeToProps', record: baseFrame(), blobs })
  handOps.push({ op: 'nodeChangeToProps', record: patchOf(baseFrame(), { fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: 0 }] }), blobs })
}

// Scripts hold 12 cases each, and at most 600 kB.
{
  let batch: Marked[] = []
  let size = 0
  for (const op of handOps) {
    const bytes = JSON.stringify(op).length
    if (batch.length > 0 && (batch.length >= 12 || size + bytes > 600_000)) {
      scripts.push(batch)
      batch = []
      size = 0
    }
    batch.push(op)
    size += bytes
  }
  if (batch.length > 0) scripts.push(batch)
  console.log(`nodeChangeToProps: ${fixtureRecordOps.length} real records, ${handOps.length} hand-built cases`)
}

// =========================================================================
// 25. `materializeInstance` and the source-child functions: a component's layers in the graph,
//     an occurrence tree beside them, and the claims, scales and ids the materializer reads.
// =========================================================================
type Layer = { kiwi: string; scene: string; id: string; componentKey?: string; children: Layer[] }
type Built = { occurrence: Marked; layer?: Layer }

const LAYER_KINDS: Array<[string, string]> = [['FRAME', 'FRAME'], ['ELLIPSE', 'ELLIPSE'], ['TEXT', 'TEXT'], ['LINE', 'LINE'], ['ROUNDED_RECTANGLE', 'ROUNDED_RECTANGLE'], ['GROUP', 'GROUP']]

const CLAIM_FIELDS: Array<[string, (r: Rng) => unknown]> = [
  ['name', () => 'Renamed'], ['opacity', (r) => r()], ['fontSize', (r) => int(r, 8, 40)], ['visible', (r) => chance(r, 0.5)],
  ['variableModeBySetMap', () => ({ entries: [{ variableSetID: { guid: g(1, 6) }, variableModeID: g(1, 7) }] })],
  ['textData', () => ({ characters: 'Claimed' })], ['textData', () => ({ lines: [] })], ['styleIdForText', () => ({ guid: g(7, 7) })],
  ['fillPaints', () => [solid()]], ['strokePaints', () => [solid(0.5)]], ['fillPaints', () => [{ ...solid(), colorVar: { value: { alias: { guid: g(5, 5) } } } }, solid()]],
  ['size', () => ({ x: 33, y: 44 })], ['stackSpacing', () => 6], ['stackCounterSpacing', () => 2], ['stackHorizontalPadding', () => 3], ['stackVerticalPadding', () => 4],
  ['stackPaddingRight', () => 5], ['stackPaddingBottom', () => 6], ['textAutoResize', () => 'HEIGHT'], ['stackChildPrimaryGrow', () => 1], ['stackPrimarySizing', () => 'RESIZE_TO_FIT'],
  ['stackCounterSizing', () => 'FIXED'], ['stackChildAlignSelf', () => 'STRETCH'], ['cornerRadius', () => 4], ['rectangleTopLeftCornerRadius', () => 2], ['strokeWeight', () => 2],
  ['strokeAlign', () => 'INSIDE'], ['effects', () => [shadow()]], ['locked', () => true], ['layoutGrids', () => []], ['blendMode', () => 'MULTIPLY'], ['dashPattern', () => [1, 2]],
  ['fontName', () => ({ family: 'Inter', style: 'Bold', postscript: 'Inter-Bold' })], ['lineHeight', () => ({ value: 120, units: 'PERCENT' })], ['letterSpacing', () => ({ value: 1, units: 'PIXELS' })],
  ['textCase', () => 'UPPER'], ['textAlignHorizontal', () => 'CENTER'], ['maxLines', () => 3], ['styleIdForFill', () => ({ guid: g(7, 8) })], ['miterLimit', () => 4],
  ['variableConsumptionMap', () => ({ entries: [consume('OPACITY', alias(1, 5)), consume('STACK_SPACING', alias(1, 6)), consume('FONT_SIZE', alias(1, 7))] })],
  ['fillPaints', () => null], ['fillPaints', () => [null]], ['size', () => undefined]
]

function materializeScript(seed: number): unknown[] {
  const r = mulberry32(seed)
  const ops: unknown[] = []
  let nextNode = 3
  let nextSource = 20
  const newNode = (type: string, parent: string, extra: Marked = {}): string => {
    const id = `0:${nextNode++}`
    ops.push({ op: 'createNode', type, parent, ...extra })
    return id
  }
  // Components, each with a layer tree in the graph; later ones may hold instances of earlier ones.
  const componentCount = int(r, 1, 3)
  const components: Array<{ key: string; id: string; tree: Layer }> = []
  const growLayers = (parent: Layer, depth: number): void => {
    const count = depth >= 2 ? 0 : int(r, depth === 0 ? 1 : 0, 3)
    for (let i = 0; i < count; i++) {
      if (components.length > 0 && chance(r, 0.22)) {
        const used = pick(r, components)
        const id = newNode('INSTANCE', parent.id)
        ops.push({ op: 'updateNode', id, changes: { componentId: used.id } })
        parent.children.push({ kiwi: 'INSTANCE', scene: 'INSTANCE', id, componentKey: used.key, children: [] })
        continue
      }
      const [kiwi, scene] = pick(r, LAYER_KINDS)
      const id = newNode(scene, parent.id)
      const layer: Layer = { kiwi, scene, id, children: [] }
      parent.children.push(layer)
      if (scene === 'FRAME' || scene === 'GROUP') growLayers(layer, depth + 1)
    }
  }
  for (let c = 0; c < componentCount; c++) {
    const id = newNode('COMPONENT', '0:1')
    const tree: Layer = { kiwi: 'SYMBOL', scene: 'COMPONENT', id, children: [] }
    growLayers(tree, 0)
    components.push({ key: `comp${c}`, id, tree })
  }
  const keyOf = (key: string) => components.find((c) => c.key === key) as (typeof components)[number]

  // Occurrence tree for one use: the root, then a record per component layer.
  let guidLocal = 100
  const blobs: number[][] = []
  const record = (kiwi: string, source: Layer | undefined): Marked => {
    const local = guidLocal++
    const rec: Marked = {
      guid: g(1, local), parentIndex: { guid: g(0, 1), position: pick(r, ['a', 'b', '#', 'zz']) }, type: kiwi, name: `n${local}`,
      size: { x: int(r, 10, 200), y: int(r, 10, 100) }, transform: { m00: 1, m01: 0, m02: int(r, 0, 50), m10: 0, m11: 1, m12: int(r, 0, 50) }, visible: chance(r, 0.9)
    }
    if (kiwi === 'TEXT') Object.assign(rec, { fontSize: int(r, 8, 30), textData: { characters: pick(r, ['Hi', '', 'Longer text']) }, fontName: { family: 'Inter', style: 'Regular', postscript: 'Inter-Regular' } })
    if (chance(r, 0.25)) rec.fillPaints = [solid(r())]
    if (chance(r, 0.15)) rec.effects = [shadow()]
    if (chance(r, 0.15)) rec.opacity = r()
    if (chance(r, 0.12)) rec.stackMode = pick(r, ['HORIZONTAL', 'VERTICAL', 'GRID'])
    if (chance(r, 0.12)) rec.stackSpacing = int(r, 0, 12)
    if (chance(r, 0.15)) rec.variableConsumptionMap = { entries: [consume(pick(r, ['OPACITY', 'WIDTH', 'STACK_SPACING', 'CORNER_RADIUS', 'FONT_SIZE', 'ROTATION', 'VISIBLE']), alias(1, int(r, 1, 9)))] }
    if (chance(r, 0.1)) rec.boundVariablesJunk = 1
    if (chance(r, 0.1)) rec.gridChildHorizontalAlign = pick(r, ['MIN', 'CENTER', 'MAX', 'AUTO', 5, null, 'x'])
    if (chance(r, 0.1)) rec.gridChildVerticalAlign = pick(r, ['MIN', 'CENTER', 'MAX', 'AUTO', 5, null, 'x'])
    return rec
  }
  // `gridRows`/`gridColumns` so children can anchor into a grid parent.
  const gridTracks = (): Marked => ({ entries: [{ id: g(8, 1), position: 'a' }, { id: g(8, 2), position: 'b' }, { id: g(8, 3), position: 'c' }] })
  const sourceChildren: Array<[number, string]> = []
  const flat: Marked[] = []
  const build = (kiwi: string, layer: Layer | undefined, expand: Layer | undefined, depth: number, mainKey: string | null): Marked => {
    const occ: Marked = { sourceId: `1:${nextSource++}`, mainComponentId: mainKey, properties: record(kiwi, layer), children: [] }
    if (kiwi === 'INSTANCE') (occ.properties as Marked).symbolData = { symbolID: g(1, 50), ...(chance(r, 0.3) ? { uniformScaleFactor: r() * 2 + 0.5 } : {}) }
    if ((occ.properties as Marked).stackMode === 'GRID') Object.assign(occ.properties as Marked, { gridRows: gridTracks(), gridColumns: gridTracks() })
    if (chance(r, 0.2)) occ.layoutScale = pick(r, [1, 2, 0.5, 1.5, NAN])
    if (chance(r, 0.08)) occ.variableBindingScales = { opacity: 0.01, width: 2, cornerRadius: NAN }
    if (kiwi === 'TEXT' && chance(r, 0.3)) occ.derivedSize = { x: int(r, 5, 99), y: int(r, 5, 99) }
    if (chance(r, 0.08)) occ.inheritedOutlineScale = { fill: { x: pick(r, [1, 2, 0.5]), y: pick(r, [1, 3]) }, stroke: { x: 1, y: 1 } }
    if (chance(r, 0.1)) occ.overrideKey = g(2, int(r, 1, 9))
    if (chance(r, 0.08)) occ.slotContentId = `1:${int(r, 1, 50)}`
    flat.push(occ)
    const index = flat.length - 1
    if (layer) sourceChildren.push([index, layer.id])
    for (const child of expand?.children ?? []) {
      const nested = child.componentKey ? keyOf(child.componentKey) : undefined
      const childOcc = build(child.kiwi, child, nested?.tree ?? child, depth + 1, child.componentKey ?? null)
      ;(occ.children as Marked[]).push(childOcc)
      if (chance(r, 0.15) && (occ.properties as Marked).stackMode === 'GRID') Object.assign(childOcc.properties as Marked, { gridRowAnchor: g(8, int(r, 1, 4)), gridColumnAnchor: g(8, int(r, 1, 4)), gridRowSpan: pick(r, [1, 2, 0, NAN, null, '3']), gridColumnSpan: pick(r, [1, 2]) })
    }
    return occ
  }
  const used = pick(r, components)
  const rootKind = pick(r, ['INSTANCE', 'INSTANCE', 'INSTANCE', 'FRAME', 'SYMBOL'])
  let root: Marked
  if (rootKind === 'INSTANCE') root = build('INSTANCE', undefined, used.tree, 0, used.key)
  else {
    // A layer of its own holding instances and layers.
    root = build(rootKind, undefined, undefined, 0, null)
    for (let i = int(r, 1, 3); i > 0; i--) {
      const inner = pick(r, components)
      const occ = build('INSTANCE', undefined, inner.tree, 1, inner.key)
      ;(root.children as Marked[]).push(occ)
    }
  }
  // Source children of the root-level layers belong to the component expansion, not to the layers.
  const indexOf = new Map<Marked, number>(flat.map((o, i) => [o, i]))
  // Claims: an instance reaches a descendant by its source id.
  const descendants = (occ: Marked): Marked[] => (occ.children as Marked[]).flatMap((c) => (c.mainComponentId === null ? [c, ...descendants(c)] : [c]))
  for (const occ of flat) {
    if ((occ.properties as Marked).type !== 'INSTANCE' || !chance(r, 0.5)) continue
    const claims: Marked[] = []
    for (let k = int(r, 1, 3); k > 0; k--) {
      const targets = descendants(occ)
      const target = targets.length > 0 && chance(r, 0.85) ? pick(r, targets) : undefined
      const properties: Marked = {}
      for (let f = int(r, 1, 4); f > 0; f--) {
        const [key, make] = pick(r, CLAIM_FIELDS)
        properties[key] = make(r)
      }
      const [session, local] = target ? (target.sourceId as string).split(':').map(Number) : [9, 9]
      const path = target ? [{ sessionID: session, localID: local }] : [g(9, 9)]
      if (chance(r, 0.25)) path.unshift(g(1, 50))
      if (!target && chance(r, 0.5)) path.length = 0
      if (path.length > 0 && chance(r, 0.1)) path[path.length - 1] = pick(r, [{ localID: 3 }, { sessionID: 1 }, {}, null, '1:2', { sessionID: '1', localID: '2' }, { sessionID: 1, localID: NAN }]) as never
      claims.push({ declaredBy: '1:1', path, properties })
    }
    occ.propertyClaims = claims
  }
  for (const occ of flat) {
    if (chance(r, 0.12)) occ.bindingClaims = [{ definitionId: g(1, 1), field: 'visible', origin: pick(r, ['assignment', 'assignment', 'default']) }, ...(chance(r, 0.3) ? [{ definitionId: g(1, 1), field: 'textData', origin: 'assignment' }] : [])]
  }
  // Geometry for inherited outlines and blobs.
  const withGeometry = flat.filter((o) => o.inheritedOutlineScale)
  for (const occ of withGeometry) {
    blobs.push([1, 0, 0, 128, 63, 0, 0, 0, 64, 2, 0, 0, 160, 64, 0, 0, 192, 64])
    ;(occ.properties as Marked).fillGeometry = [{ windingRule: 'NONZERO', commandsBlob: blobs.length - 1 }]
    if (chance(r, 0.5)) (occ.properties as Marked).strokeGeometry = [{ windingRule: 'EVENODD', commandsBlob: blobs.length - 1 }]
  }
  // Pre-built layers, to update in place.
  const existing: Array<[number, string]> = []
  let parentId = '0:1'
  const preallocate = chance(r, 0.18)
  if (preallocate) {
    const rootScene = rootKind === 'SYMBOL' ? 'COMPONENT' : rootKind
    const id = newNode(rootScene, '0:1')
    existing.push([0, id])
    ;(root.children as Marked[]).forEach((child, at) => {
      if (!chance(r, 0.6)) return
      const scene = child.mainComponentId !== null ? 'INSTANCE' : ((child.properties as Marked).type === 'ELLIPSE' ? 'ELLIPSE' : (child.properties as Marked).type === 'TEXT' ? 'TEXT' : (child.properties as Marked).type === 'LINE' ? 'LINE' : (child.properties as Marked).type === 'GROUP' ? 'GROUP' : (child.properties as Marked).type === 'ROUNDED_RECTANGLE' ? 'ROUNDED_RECTANGLE' : 'FRAME')
      const childId = newNode(scene, id)
      existing.push([indexOf.get(child) as number, childId])
      void at
    })
  } else if (chance(r, 0.2)) {
    parentId = newNode('FRAME', '0:1')
  }
  const recordIds: Array<[number, string]> = chance(r, 0.25) ? [[0, 'rec-0'], ...(flat.length > 2 && chance(r, 0.5) ? [[2, 'rec-2'] as [number, string]] : [])] : []
  const compMap: Record<string, string> = Object.fromEntries(components.map((c) => [c.key, c.id]))
  const op: Marked = { op: 'materializeInstance', parentId, tree: root, components: compMap, blobs: blobs.map((b) => ({ $bytes: b })) }
  if (chance(r, 0.7)) op.sourceChildren = sourceChildren.filter(([idx]) => idx !== 0 || chance(r, 0.5))
  if (existing.length > 0) op.existingNodes = existing
  if (recordIds.length > 0) op.recordIds = recordIds
  // Errors.
  const fail = r()
  if (fail < 0.04) op.parentId = '9:9'
  else if (fail < 0.07) op.components = { ...compMap, [used.key]: '0:1' }
  else if (fail < 0.09) delete op.components[used.key]
  else if (fail < 0.12 && flat.length > 1) {
    const [, layerId] = (op.sourceChildren as Array<[number, string]> | undefined)?.[0] ?? [0, '0:1']
    op.sourceChildren = [[0, layerId === '0:1' ? '0:3' : '0:1']]
  } else if (fail < 0.14) (flat[flat.length - 1].properties as Marked).type = pick(r, ['DOCUMENT', 'VARIABLE'])
  else if (fail < 0.16) (flat[flat.length - 1].properties as Marked).opacity = 'x'
  else if (fail < 0.18) (flat[flat.length - 1].properties as Marked).fillPaints = 5
  void parentId
  const firstNew = nextNode
  ops.push(op)
  // The first few layers the materializer made, in full; the rest of the graph is too large to keep.
  for (let k = 0; k < 4; k++) ops.push({ op: 'getNode', id: `0:${firstNew + k}` })
  return ops
}
// Argument shapes the generator leaves out: scales of other types, markers with no number, bad lists.
{
  const record = (local: number): Marked => ({ guid: g(1, local), parentIndex: { guid: g(0, 1), position: 'a' }, type: 'FRAME', name: 'n', size: { x: 10, y: 10 }, transform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }, visible: true })
  const setup = [{ op: 'createNode', type: 'COMPONENT', parent: '0:1' }]
  const tree = (extra: Marked): Marked => ({ sourceId: '1:20', mainComponentId: null, properties: record(100), children: [], ...extra })
  const cases: Marked[] = []
  for (const layoutScale of [{ $num: 'padded' }, { $num: '5' }, '2', null, NAN, { $num: 'Infinity' }, { $num: '-0' }, 0, -1, true]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({ layoutScale }), components: {} })
  for (const derivedSize of [{ x: 1, y: 2 }, { x: NAN, y: 2 }, { x: 1 }, null, 5, { x: '1', y: '2' }]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({ derivedSize }), components: {} })
  for (const sourceChildren of [[[0, '0:3']], [[0, '9:9']], [[1, '0:3']], [['0', '0:3']], [[0]], 'x', [[0, 5]], [null]]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({}), components: {}, sourceChildren })
  for (const existingNodes of [[[0, '0:3']], [[0, '9:9']], [[0, '0:1']]]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({}), components: {}, existingNodes })
  for (const bindingClaims of [[5], [{ field: 'visible' }], [{ origin: 'assignment' }], [null], [{ field: 1, origin: 'assignment' }], [{ field: 'visible', origin: 2 }], 'x']) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({ bindingClaims }), components: {} })
  for (const recordIds of [[[0, 'x']], [[0, 5]], [[7, 'x']]]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({}), components: {}, recordIds })
  for (const blobs of [[], [{ $bytes: [1, 2] }], 5, [5]]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({}), components: {}, blobs })
  for (const components of [{ x: 5 }, { x: '9:9' }, { x: '0:3' }, 5, null, []]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: tree({ mainComponentId: 'x' }), components })
  for (const bad of [undefined, null, 5, 'x', [], { sourceId: 5 }, { sourceId: '1:1' }, { sourceId: '1:1', mainComponentId: 5, properties: {}, children: [] }, { sourceId: '1:1', mainComponentId: null, properties: [], children: [] }, { sourceId: '1:1', mainComponentId: null, properties: {}, children: 5 }]) cases.push({ op: 'materializeInstance', parentId: '0:1', tree: bad, components: {} })
  for (const parentId of ['9:9', '', 5, undefined, '0:3']) cases.push({ op: 'materializeInstance', parentId, tree: tree({}), components: {} })
  for (const c of cases) scripts.push([...setup, c, { op: 'getNode', id: '0:4' }])
  for (const op of ['linkInstanceSourceChildren', 'mapInstanceSourceChildren', 'mapMaterializedComponentNodes'])
    for (const extra of [{}, { tree: 5 }, { tree: tree({}) }, { tree: tree({}), components: 5 }, { tree: tree({}), components: {}, nodes: 5 }, { tree: tree({}), components: {}, nodes: [[0, '9:9']] }, { tree: tree({}), components: { c: 5 }, nodes: [] }, { tree: tree({}), component: 5 }, { tree: tree({}), component: { tree: tree({}), nodes: [[0, '0:3']] } }])
      scripts.push([...setup, { op, ...extra }])
}
for (let seed = 1; seed <= 260; seed++) scripts.push(materializeScript(seed * 104729))

scripts.push(...interpScripts())

// =========================================================================
// Small audit exports: figFontEntries, symbolDataOf, derivedSymbolDataOf,
// textStyleOverrides, variableMetadataNodeChange
// =========================================================================
scripts.push([
  {
    op: 'figFontEntries',
    fonts: [
      { family: 'Inter', style: 'Regular', data: { $bytes: [0x00, 0x01, 0x00, 0x00, 0xaa] } },
      { family: 'True', style: 'Italic', data: { $bytes: [0x74, 0x72, 0x75, 0x65] } },
      { family: 'BadShort', style: 'Regular', data: { $bytes: [1, 2, 3] } },
      { family: 'Open', style: 'Bold', data: { $bytes: [0x4f, 0x54, 0x54, 0x4f, 0x01] } },
      { family: 'Web1', style: 'Regular', data: { $bytes: [0x77, 0x4f, 0x46, 0x46] } },
      { family: 'Web2', style: 'Medium', data: { $bytes: [0x77, 0x4f, 0x46, 0x32, 0x09] } },
      { family: 'Unknown', style: 'Regular', data: { $bytes: [0xde, 0xad, 0xbe, 0xef] } }
    ]
  },
  { op: 'figFontEntries', fonts: [] },
  { op: 'figFontEntries', fonts: 'bad' },
  { op: 'figFontEntries', fonts: [{ family: 'A', style: 'B', data: 'notbytes' }] }
])
scripts.push([
  { op: 'symbolDataOf', record: { symbolData: { symbolID: { sessionID: 1, localID: 2 }, uniformScaleFactor: 2 } } },
  { op: 'symbolDataOf', record: { name: 'NoSymbol' } },
  { op: 'symbolDataOf', record: 5 },
  { op: 'derivedSymbolDataOf', record: { derivedSymbolData: [{ guidPath: { guids: [{ sessionID: 0, localID: 3 }] } }] } },
  { op: 'derivedSymbolDataOf', record: { name: 'Empty' } },
  { op: 'derivedSymbolDataOf', record: null }
])
scripts.push([
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:1',
    overrides: {
      text: 'Hello World!',
      styleRuns: [
        { start: 0, length: 5, style: { fontWeight: 700, italic: true } },
        { start: 6, length: 5, style: { fontWeight: 700, italic: true } },
        { start: 11, length: 1, style: { fontSize: 20 } }
      ]
    }
  },
  { op: 'createNode', type: 'TEXT', parent: '0:1', overrides: { text: 'Plain' } },
  { op: 'textStyleOverrides', id: '0:3' },
  { op: 'textStyleOverrides', id: '0:4' },
  { op: 'textStyleOverrides', id: '9:9' }
])
scripts.push([
  {
    op: 'addCollection',
    collection: {
      id: 'c:1',
      name: 'Tokens',
      modes: [{ modeId: 'm:1', name: 'Light' }],
      defaultModeId: 'm:1',
      variableIds: []
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: 'v:1',
      name: 'Brand',
      type: 'COLOR',
      collectionId: 'c:1',
      valuesByMode: { 'm:1': { r: 1, g: 0, b: 0, a: 1 } },
      description: 'Primary brand',
      hiddenFromPublishing: true,
      scopes: ['ALL_FILLS', 'STROKE_COLOR'],
      codeSyntax: { WEB: 'var(--brand)', ANDROID: '' },
      unit: 'px',
      expressions: { 'm:1': { raw: 'calc(1rem)', resolved: 16 } },
      pluginData: [
        { pluginId: 'other', key: 'k', value: 'v' },
        { pluginId: 'pairdraw', key: 'token', value: 'stale' }
      ]
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: 'v:2',
      name: 'Simple',
      type: 'FLOAT',
      collectionId: 'c:1',
      valuesByMode: { 'm:1': 4 },
      description: '',
      hiddenFromPublishing: false
    }
  },
  { op: 'variableMetadataNodeChange', id: 'v:1', modes: { 'm:1': '10:1' } },
  { op: 'variableMetadataNodeChange', id: 'v:2' },
  { op: 'variableMetadataNodeChange', id: 'v:missing' },
  { op: 'variableMetadataNodeChange', id: 'v:1', modes: 'bad' }
])

// The replaced layer's image fill is renamed to the image's SHA-1 name when the instance's
// records are written (`nameImagesForFigma`), from `graph.images` set by `setImage`.
scripts.push([
  // 0:3 = inner component, 0:4 = its box
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'ImgInner' } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Box', width: 20, height: 20 } },
  // 0:5 = middle component; 0:6 = instance of 0:3 in it (0:7 = box copy)
  { op: 'createNode', type: 'COMPONENT', parent: '0:1', overrides: { name: 'ImgMiddle' } },
  { op: 'createInstance', componentId: '0:3', parent: '0:5' },
  // 0:8 = replacement ellipse in 0:6, filled with an image
  {
    op: 'createNode',
    type: 'ELLIPSE',
    parent: '0:6',
    overrides: {
      name: 'ImageReplacement',
      width: 30,
      height: 30,
      fills: [
        {
          type: 'IMAGE',
          color: { r: 1, g: 1, b: 1, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: '0102030405060708'
        }
      ]
    }
  },
  { op: 'replaceInstanceLayer', id: '0:7', replacement: '0:8' },
  { op: 'setImage', hash: '0102030405060708', bytes: [1, 2, 3, 4, 5] },
  { op: 'sceneNodeToKiwi', id: '0:6' }
])

// Inputs recovered from held-out seed gates, kept in the repository so `record` reproduces the
// recording from the crate's inputs.jsonl alone.
const extraScripts: string[] = JSON.parse(
  readFileSync(resolve(import.meta.dirname, 'extra-scripts.json'), 'utf8')
)
for (const script of extraScripts) scripts.push(JSON.parse(script))

writeFileSync(OUT, `${scripts.map(line).join('\n')}\n`)
console.log(`Wrote ${scripts.length} scripts to ${OUT}`)
