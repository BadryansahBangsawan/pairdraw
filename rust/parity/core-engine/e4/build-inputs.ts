/**
 * Writes `e4/inputs.jsonl` for the E4 driver (`../e4.ts`): one
 * `{"fn":"runEditorE4Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, each listing the `file:line` of the editor code it reaches and the
 *    thrown errors it provokes;
 * 2. generated scripts (mulberry32, seed `SEED`): a document of frames, components and instances,
 *    then random component operations, undo and redo, each script ending with the editor state,
 *    the events and the layers involved.
 *
 * Avoided on purpose (Yoga against taffy, `rust/research/layout-diffs-e2.md`): no layer reaches an
 * auto-layout parent whose children are laid out, so no script sets `layoutMode`. The output is a
 * pure function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e4/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261215
const GENERATED = 500
const GENERATED_LENGTH = 24

type Op = Record<string, unknown>

const P = '0:2'
const LIB = { identity: { libraryId: 'lib', assetKey: 'k', revisionId: 'r1' }, sourceNodeId: null, readOnly: true }
const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const frame = (parent: string, x: number, y: number, w = 100, h = 60, extra: Op = {}): Op =>
  node('FRAME', parent, { x, y, width: w, height: h, ...extra })
const rect = (parent: string, x: number, y: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { x, y, width: 20, height: 10, ...extra })
const text = (parent: string, x: number, y: number, value: string, extra: Op = {}): Op =>
  node('TEXT', parent, { x, y, width: 60, height: 14, text: value, ...extra })
const select = (...ids: string[]): Op => ({ op: 'select', ids })
const get = (id: string): Op => ({ op: 'editorGetNode', id })
const END: Op[] = [{ op: 'editorState' }, { op: 'editorEventLog' }, { op: 'editorEvents' }]
const T = (...ops: Op[]): Op[] => [{ op: 'editorCreate' }, ...ops]

const HAND: Op[][] = []
const hand = (...ops: Op[]): void => {
  HAND.push(T(...ops, ...END))
}

// --- Components: createComponentFromSelection (components.ts:21) -------------------------------
// A frame becomes the component in place (:38-:52), with undo and redo.
hand(
  frame(P, 10, 20),
  select('0:3'),
  { op: 'editorCreateComponent' },
  get('0:3'),
  { op: 'undoAction' },
  get('0:3'),
  { op: 'redoAction' },
  get('0:3')
)
// A group becomes the component in place too.
hand(
  node('GROUP', P, { x: 0, y: 0, width: 50, height: 50 }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  get('0:3')
)
// A rectangle is wrapped (:58), the wrap named after it (create.ts:19) and white (create.ts:17).
hand(
  rect(P, 5, 5, { name: 'Box' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorGetChildren', id: P },
  get('0:4'),
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: P },
  { op: 'redoAction' },
  { op: 'editorGetChildren', id: P }
)
// Several layers: one numbered component around all of them (no single name).
hand(
  rect(P, 0, 0),
  rect(P, 40, 40),
  text(P, 10, 80, 'hi'),
  select('0:3', '0:4', '0:5'),
  { op: 'editorCreateComponent' },
  get('0:6'),
  { op: 'editorCreateComponent' }
)
// Nothing selected (:25), a component already (:30).
hand({ op: 'editorCreateComponent' }, frame(P, 0, 0), select('0:3'), { op: 'editorCreateComponent' }, { op: 'editorCreateComponent' })
// A layer inside an instance cannot become a component: the thrown error of component-scope.ts:30.
hand(
  frame(P, 0, 0),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  select('0:6'),
  { op: 'editorCreateComponent' },
  { op: 'editorState' }
)
// A selection spanning two parents wraps nothing (container-wrap.ts:29-:42).
hand(
  frame(P, 0, 0),
  rect('0:3', 1, 1),
  rect(P, 200, 0),
  select('0:4', '0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorGetChildren', id: P }
)

// --- Component sets: canCombineComponentsAsVariants, createComponentSetFromComponents ---------
// Slash names, then Property=Value names, then plain names (variant-properties.ts).
for (const names of [
  ['Button/Primary', 'Button/Secondary'],
  ['State=On, Size=Large', 'State=Off, Size=Small', 'State=On'],
  ['One', 'Two', 'One', ''],
  ['A/B/C', 'A/B'],
  ['Tab / Left ', 'Tab / Right']
]) {
  hand(
    ...names.map((name, i) => frame(P, i * 120, 0, 100, 60, { name })),
    ...names.flatMap((_, i) => [select(`0:${3 + i}`), { op: 'editorCreateComponent' }]),
    select(...names.map((_, i) => `0:${3 + i}`)),
    { op: 'editorCanCombineAsVariants', ids: names.map((_, i) => `0:${3 + i}`) },
    { op: 'editorCreateComponentSet' },
    get(`0:${3 + names.length}`),
    ...names.map((_, i) => get(`0:${3 + i}`)),
    { op: 'undoAction' },
    { op: 'editorGetChildren', id: P },
    { op: 'redoAction' },
    get(`0:${3 + names.length}`)
  )
}
// Cannot combine: one layer, a non-component, a missing id (InvalidOp), components in two parents.
hand(
  frame(P, 0, 0),
  frame(P, 200, 0),
  select('0:3', '0:4'),
  { op: 'editorCanCombineAsVariants', ids: ['0:3'] },
  { op: 'editorCanCombineAsVariants', ids: ['0:3', '0:4'] },
  { op: 'editorCanCombineAsVariants', ids: ['0:3', 'nope'] },
  { op: 'editorCreateComponentSet' }
)

// --- Instances: createInstanceFromComponent (instances.ts:106), detachInstance (:117) -----------
hand(
  frame(P, 0, 0),
  rect('0:3', 2, 2),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorCreateInstance', componentId: '0:3', x: 300, y: 40 },
  { op: 'editorCreateInstance', componentId: '0:3', x: 5 },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:3' },
  { op: 'editorCreateInstance', componentId: 'missing' },
  { op: 'editorCreateInstance', componentId: P },
  { op: 'editorState' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'editorState' },
  get('0:5')
)
hand(
  frame(P, 0, 0),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 400, 100),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:4' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorDetachInstance' },
  get('0:5'),
  { op: 'undoAction' },
  get('0:5'),
  { op: 'redoAction' },
  get('0:5'),
  select('0:3'),
  { op: 'editorDetachInstance' },
  { op: 'clearSelection' },
  { op: 'editorDetachInstance' }
)

// --- Slots (slots/index.ts, slots/authoring.ts) -------------------------------------------------
/**
 * `0:3` Card component with a Content frame `0:4` (rectangle `0:5`) and text `0:6`; `0:7` Chip
 * component; `0:4` made a slot (`prop:0000000000000001`); instance `0:8` of Card, its slot frame
 * `0:9` (content `0:10`), text `0:11`.
 */
const SLOT_DOC: Op[] = [
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  frame('0:3', 5, 5, 100, 50, { name: 'Content' }),
  rect('0:4', 1, 1),
  text('0:3', 1, 60, 'hi'),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 300, 0, 40, 20, { name: 'Chip' }),
  select('0:7'),
  { op: 'editorCreateComponent' },
  { op: 'editorConvertToSlot', frameId: '0:4' },
  { op: 'editorCreateInstance', componentId: '0:3' }
]
const SLOT = 'prop:0000000000000001'
// Add, undo, redo; claim (slots/index.ts:30-:50 via claimSlotContent); a component only (:84).
hand(
  ...SLOT_DOC,
  { op: 'editorAddInstanceToSlot', frameId: '0:9', componentId: '0:7' },
  { op: 'editorState' },
  { op: 'undoAction' },
  get('0:8'),
  { op: 'redoAction' },
  get('0:8'),
  { op: 'editorAddInstanceToSlot', frameId: '0:9', componentId: '0:6' },
  { op: 'editorAddInstanceToSlot', frameId: '0:9', componentId: 'missing' },
  { op: 'editorAddInstanceToSlot', frameId: '0:10', componentId: '0:7' },
  { op: 'editorAddInstanceToSlot', frameId: 'missing', componentId: '0:7' },
  { op: 'editorAddInstanceToSlot', frameId: '0:4', componentId: '0:7' }
)
// Clear, reset (slots/index.ts:62-:78) with undo and redo of each; a frame that is no slot.
hand(
  ...SLOT_DOC,
  { op: 'editorAddInstanceToSlot', frameId: '0:9', componentId: '0:7' },
  { op: 'editorClearSlot', frameId: '0:9' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'redoAction' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'editorResetSlot', frameId: '0:9' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'redoAction' },
  { op: 'editorGetChildren', id: '0:9' },
  { op: 'editorClearSlot', frameId: '0:8' },
  { op: 'editorResetSlot', frameId: '0:11' },
  { op: 'editorClearSlot', frameId: 'missing' },
  { op: 'editorResetSlot', frameId: 'missing' }
)
// Slot authoring: update (authoring.ts:104), remove (:112), with the instance owning content.
hand(
  ...SLOT_DOC,
  { op: 'editorAddInstanceToSlot', frameId: '0:9', componentId: '0:7' },
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: SLOT, patch: { name: 'Body', description: 'd', preferredValues: ['0:7'], slotSettings: { maxChildren: 3, minChildren: 1, allowPreferredValuesOnly: true, displayEmptyByDefault: true, stretchChildOnInsert: true } } },
  get('0:3'),
  { op: 'undoAction' },
  get('0:3'),
  { op: 'redoAction' },
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: 'nope', patch: {} },
  { op: 'editorUpdateSlot', ownerId: 'missing', propertyId: SLOT, patch: { name: 'x' } },
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: SLOT, patch: 5 },
  { op: 'editorRemoveSlot', ownerId: '0:3', propertyId: SLOT },
  get('0:3'),
  get('0:8'),
  { op: 'undoAction' },
  get('0:3'),
  get('0:8'),
  { op: 'redoAction' },
  { op: 'editorRemoveSlot', ownerId: 'missing', propertyId: SLOT },
  { op: 'editorRemoveSlot', ownerId: '0:3', propertyId: 'nope' }
)
// Remove with no instance owning content (authoring.ts:125-:138 filters all of them out).
hand(
  ...SLOT_DOC,
  { op: 'editorRemoveSlot', ownerId: '0:3', propertyId: SLOT },
  { op: 'editorState' }
)
// Convert and create a slot (authoring.ts:77, :89): frame in a component, frame outside one, a
// second slot named like the first, a selection that is no slot frame (the wrap is E2's, not here).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  frame('0:3', 5, 5, 50, 50, { name: 'Content' }),
  frame('0:3', 60, 5, 50, 50, { name: 'Content' }),
  frame(P, 400, 0),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorConvertToSlot', frameId: '0:4' },
  { op: 'editorConvertToSlot', frameId: '0:4' },
  { op: 'editorConvertToSlot', frameId: '0:3' },
  { op: 'editorConvertToSlot', frameId: '0:6' },
  { op: 'editorConvertToSlot', frameId: 'missing' },
  select('0:5'),
  { op: 'editorCreateSlot' },
  get('0:3'),
  { op: 'undoAction' },
  get('0:3'),
  { op: 'redoAction' },
  { op: 'clearSelection' },
  { op: 'editorCreateSlot' },
  select('0:6'),
  { op: 'editorCreateSlot' },
  { op: 'editorState' }
)

// --- Instance overrides (instances.ts:151-:230, figma-api/overrides.ts) ---------------------------
const rec = (id: string, ...fields: string[]): Op => ({ op: 'recordInstanceOverride', id, fields })
/** `0:3` Card component (rectangle `0:4`, text `0:5`); instance `0:6` with copies `0:7`, `0:8`. */
const OV_DOC: Op[] = [
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  rect('0:3', 1, 1),
  text('0:3', 1, 60, 'hi'),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' }
]
// Readers, then both resets with undo and redo (layerHasOverrides :195, overriddenFields :214).
hand(
  ...OV_DOC,
  { op: 'editorLayerHasOverrides', id: '0:7' },
  { op: 'editorOverriddenFields', id: '0:7' },
  rec('0:7', 'fills', 'opacity', 'visible', 'fillStyleId', 'text', 'styleRuns'),
  rec('0:6', 'opacity', 'name'),
  { op: 'editorLayerHasOverrides', id: '0:7' },
  { op: 'editorLayerHasOverrides', id: '0:6' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'editorOverriddenFields', id: '0:6' },
  { op: 'editorCanOverrideFields', id: '0:7' },
  { op: 'editorCanOverrideFields', id: '0:6' },
  { op: 'editorCanOverrideFields', id: '0:4' },
  { op: 'editorCanOverrideFields', id: 'missing' },
  { op: 'editorResetLayerOverrideFields', id: '0:7', fields: ['fills'] },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'undoAction' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'redoAction' },
  { op: 'editorResetLayerOverrideFields', id: '0:7', fields: ['text', 'bogus'] },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'editorResetLayerOverrideFields', id: '0:7', fields: [] },
  { op: 'editorResetLayerOverrideFields', id: '0:7', fields: ['appearance', 'opacity', 'size', 'corners', 'autoLayout', 'layoutGrids', 'clip', 'strokes', 'effects'] },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'editorResetLayerOverrides', id: '0:7' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'undoAction' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'redoAction' },
  { op: 'editorResetLayerOverrideFields', id: '0:6', fields: ['name'] },
  { op: 'editorResetLayerOverrides', id: '0:6' },
  { op: 'editorLayerHasOverrides', id: '0:6' },
  { op: 'editorResetLayerOverrides', id: '0:4' },
  { op: 'editorResetLayerOverrides', id: 'missing' },
  { op: 'editorResetLayerOverrideFields', id: 'missing', fields: ['fills'] },
  get('0:6'),
  get('0:7')
)
// instanceHasOverrides (instances.ts:151, figma-api/overrides.ts:197-:243): a layer that differs
// from its component, the instance resized, a field Figma lists not at all, a property-driven text.
const upd = (id: string, changes: Op): Op => ({ op: 'updateNode', id, changes })
hand(
  ...OV_DOC,
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  upd('0:8', { text: 'changed' }),
  rec('0:8', 'text'),
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  { op: 'editorResetInstanceOverrides', id: '0:6' },
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  upd('0:6', { width: 300 }),
  rec('0:6', 'width'),
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  { op: 'editorInstanceHasOverrides', id: '0:7' },
  { op: 'editorInstanceHasOverrides', id: 'missing' },
  upd('0:7', { fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 3, align: 'OUTSIDE' }] }),
  rec('0:7', 'fills', 'strokes', 'layoutMode'),
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  { op: 'editorOverriddenFields', id: '0:7' },
  rec('0:7', 'locked', 'x'),
  { op: 'editorResetLayerOverrideFields', id: '0:7', fields: ['fills', 'strokes'] },
  { op: 'editorInstanceHasOverrides', id: '0:6' }
)
// The strokes of an instance layer differ by paint alone, not by weight or alignment (:112-:117).
hand(
  frame(P, 0, 0, 100, 60, { name: 'S' }),
  rect('0:3', 1, 1, { strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 1, align: 'CENTER' }] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  upd('0:6', { strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 4, align: 'INSIDE' }] }),
  rec('0:6', 'strokes'),
  { op: 'editorInstanceHasOverrides', id: '0:5' },
  upd('0:6', { strokes: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 4, align: 'INSIDE' }] }),
  { op: 'editorInstanceHasOverrides', id: '0:5' }
)
// A text a property drives is the property's, not an override (:162-:168).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 60, 'hi', { componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  upd('0:6', { text: 'other' }),
  rec('0:6', 'text'),
  { op: 'editorInstanceHasOverrides', id: '0:5' },
  rec('0:6', 'name'),
  upd('0:6', { name: 'renamed' }),
  { op: 'editorInstanceHasOverrides', id: '0:5' }
)
// Reset all changes (instances.ts:170): keeps what a property drives (overrides.ts:204-:214).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 60, 'hi', { componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  rec('0:6', 'opacity'),
  rec('0:7', 'text', 'fills'),
  rec('0:8', 'fills', 'visible'),
  { op: 'editorInstanceHasOverrides', id: '0:6' },
  { op: 'editorResetInstanceOverrides', id: '0:6' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'editorOverriddenFields', id: '0:8' },
  { op: 'undoAction' },
  { op: 'editorOverriddenFields', id: '0:7' },
  { op: 'redoAction' },
  { op: 'editorResetInstanceOverrides', id: '0:7' },
  { op: 'editorResetInstanceOverrides', id: 'missing' },
  get('0:6')
)
// A nested instance: the outermost instance is the one that syncs (overrides.ts:262-:269).
hand(
  frame(P, 0, 0, 50, 50, { name: 'Inner' }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 100, 0, 150, 100, { name: 'Outer' }),
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 4, y: 4 },
  { op: 'editorCreateInstance', componentId: '0:5' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorGetChildren', id: '0:8' },
  rec('0:8', 'opacity'),
  rec('0:9', 'fills'),
  rec('0:10', 'visible'),
  { op: 'editorLayerHasOverrides', id: '0:8' },
  { op: 'editorOverriddenFields', id: '0:9' },
  { op: 'editorOverriddenFields', id: '0:10' },
  { op: 'editorResetLayerOverrides', id: '0:9' },
  { op: 'editorResetLayerOverrides', id: '0:10' },
  { op: 'editorOverriddenFields', id: '0:9' },
  { op: 'editorResetInstanceOverrides', id: '0:7' },
  { op: 'editorResetInstanceOverrides', id: '0:9' },
  { op: 'editorState' }
)
// Slot content is the instance's own: never an override (instances.ts:187-:243).
hand(
  ...SLOT_DOC,
  rec('0:10', 'fills'),
  rec('0:9', 'opacity'),
  { op: 'editorLayerHasOverrides', id: '0:10' },
  { op: 'editorOverriddenFields', id: '0:10' },
  { op: 'editorCanOverrideFields', id: '0:10' },
  { op: 'editorResetLayerOverrides', id: '0:10' },
  { op: 'editorResetLayerOverrideFields', id: '0:10', fields: ['fills'] },
  { op: 'editorLayerHasOverrides', id: '0:9' },
  { op: 'editorResetLayerOverrides', id: '0:9' },
  { op: 'editorLayerHasOverrides', id: '0:11' },
  { op: 'editorState' }
)

// --- Push changes to main component (instances.ts:249-:270, figma-api/overrides.ts:280-:395) -----
const red = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
/** `0:3` Card (rectangle `0:4`, text `0:5` driven by text property `p1`), instance `0:6` (`0:7`, `0:8`). */
const PUSH_DOC: Op[] = [
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  rect('0:3', 1, 1),
  text('0:3', 1, 60, 'hi', { componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  upd('0:3', { componentPropertyDefinitions: [{ id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'hi' }] }),
  { op: 'editorCreateInstance', componentId: '0:3' }
]
hand(
  ...PUSH_DOC,
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'editorPushInstanceOverrides', id: '0:6' },
  upd('0:7', { opacity: 0.5, fills: [red] }),
  rec('0:7', 'opacity', 'fills'),
  upd('0:8', { text: 'new' }),
  rec('0:8', 'text', 'sourceComponentId'),
  upd('0:6', { opacity: 0.3 }),
  rec('0:6', 'opacity'),
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'editorPushInstanceOverrides', id: '0:6' },
  get('0:3'),
  get('0:4'),
  get('0:5'),
  get('0:6'),
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'editorOverriddenFields', id: '0:8' },
  { op: 'redoAction' },
  get('0:3'),
  { op: 'editorState' },
  { op: 'editorEventLog' }
)
// A text with no property: the pushed text is no default (overrides.ts:297-:303, :340-:348).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 60, 'hi'),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  upd('0:6', { text: 'new' }),
  rec('0:6', 'text', 'componentPropertyAssignments/p9', 'replacedLayer', 'variableModes/c1', 'boundVariables/fills/0/color'),
  { op: 'editorPushInstanceOverrides', id: '0:5' },
  get('0:4'),
  { op: 'editorState' }
)
// Variable modes and bindings pushed or removed (:280-:302).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  rect('0:3', 1, 1, { variableModes: { c1: 'm1' }, boundVariables: { width: 'v1' } }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  upd('0:6', { variableModes: { c1: 'm2', c2: 'n1' }, boundVariables: { width: 'v2', height: 'v3' } }),
  rec('0:6', 'variableModes/c1', 'variableModes/c2', 'variableModes/c3', 'boundVariables/width', 'boundVariables/height', 'boundVariables/x'),
  { op: 'editorPushInstanceOverrides', id: '0:5' },
  get('0:4')
)
// Cannot push: no edits, a layer, a library main component (capabilities.ts), a missing id.
hand(
  ...PUSH_DOC,
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'editorPushInstanceOverrides', id: '0:6' },
  { op: 'editorCanPushInstanceOverrides', id: '0:7' },
  { op: 'editorPushInstanceOverrides', id: 'missing' },
  upd('0:7', { opacity: 0.5 }),
  rec('0:7', 'opacity'),
  upd('0:3', { librarySource: LIB }),
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'editorPushInstanceOverrides', id: '0:6' },
  upd('0:3', { librarySource: { ...LIB, readOnly: false } }),
  { op: 'editorCanPushInstanceOverrides', id: '0:6' },
  { op: 'editorPushInstanceOverrides', id: '0:6' },
  { op: 'editorState' }
)
// Nested instances push deepest first and the outer main follows by sync (:350-:395, :400-:430).
hand(
  frame(P, 0, 0, 50, 50, { name: 'Inner' }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 100, 0, 150, 100, { name: 'Outer' }),
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 4, y: 4 },
  { op: 'editorCreateInstance', componentId: '0:5' },
  { op: 'editorGetChildren', id: '0:7' },
  upd('0:8', { opacity: 0.5 }),
  rec('0:8', 'opacity'),
  upd('0:9', { fills: [red] }),
  rec('0:9', 'fills'),
  { op: 'editorCanPushInstanceOverrides', id: '0:7' },
  { op: 'editorPushInstanceOverrides', id: '0:7' },
  get('0:3'),
  get('0:4'),
  get('0:6'),
  get('0:8'),
  { op: 'editorState' }
)

// --- Swap, replace in instance, restore, component to frame (replace.ts, to-frame.ts) ----------
/** `0:3` A (`0:4`), `0:5` B (`0:6`), components both; instance of A `0:7` (layer `0:8`). */
const SWAP_DOC: Op[] = [
  frame(P, 0, 0, 100, 60, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  frame(P, 200, 0, 100, 60, { name: 'B' }),
  rect('0:5', 3, 3, { name: 'b1', width: 30 }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' }
]
// swapInstance (replace.ts:99-:116): changes, same component, not a component, missing.
hand(
  ...SWAP_DOC,
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:5' },
  get('0:7'),
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:5' },
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:4' },
  { op: 'editorSwapInstance', instanceId: 'missing', componentId: '0:3' },
  { op: 'editorSwapInstance', instanceId: '0:3', componentId: '0:5' },
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:3' },
  { op: 'undoAction' },
  get('0:7'),
  { op: 'redoAction' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorState' }
)
// A swap into a component the instance's parent holds is refused (canCreateInstance); one made
// of a nested instance and a renamed instance keeps its name (instances/index.ts:164-:200).
hand(
  ...SWAP_DOC,
  { op: 'editorCreateInstance', componentId: '0:5', parentId: '0:3', x: 2, y: 2 },
  { op: 'editorSwapInstance', instanceId: '0:9', componentId: '0:3' },
  upd('0:7', { name: 'mine' }),
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:5' },
  get('0:7'),
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:3' },
  get('0:7')
)
// An instance of a library's component cannot be swapped (assertNodeEditable throws).
hand(
  ...SWAP_DOC,
  upd('0:7', { librarySource: LIB }),
  { op: 'editorSwapInstance', instanceId: '0:7', componentId: '0:5' },
  get('0:7')
)
// replaceableInstanceLayers (replace.ts:20-:33): copies, locked, library, the instance itself.
hand(
  ...SWAP_DOC,
  { op: 'editorReplaceableInstanceLayers', ids: ['0:8', '0:7', '0:3', 'missing'] },
  upd('0:8', { locked: true }),
  { op: 'editorReplaceableInstanceLayers', ids: ['0:8'] },
  upd('0:8', { locked: false }),
  { op: 'editorReplaceableInstanceLayers', ids: ['0:8'] },
  upd('0:3', { librarySource: LIB }),
  { op: 'editorReplaceableInstanceLayers', ids: ['0:8'] },
  { op: 'editorReplaceableInstanceLayers', ids: [] }
)
// replaceInstanceLayersWith and restoreReplacedInstanceLayer (replace.ts:39-:94).
hand(
  ...SWAP_DOC,
  rect(P, 300, 300, { name: 'rep', width: 5, height: 5 }),
  { op: 'editorReplaceInstanceLayersWith', targetIds: [], layerIds: ['0:9'] },
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:8'], layerIds: [] },
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:7'], layerIds: ['0:9'] },
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:8'], layerIds: ['missing'] },
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:8'], layerIds: ['0:9'] },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorGetChildren', id: P },
  { op: 'editorState' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'redoAction' },
  { op: 'editorRestoreReplacedInstanceLayer', id: '0:9' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorRestoreReplacedInstanceLayer', id: '0:9' },
  { op: 'editorRestoreReplacedInstanceLayer', id: 'missing' },
  { op: 'editorState' }
)
// Several targets: the first takes the layer, the others a copy (replace.ts:62-:76).
hand(
  frame(P, 0, 0, 100, 60, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  rect('0:3', 30, 1, { name: 'a2' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  rect(P, 300, 300, { name: 'rep', width: 5, height: 5 }),
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:7', '0:8'], layerIds: ['0:9'] },
  { op: 'editorGetChildren', id: '0:6' },
  { op: 'editorState' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:6' },
  { op: 'redoAction' },
  { op: 'editorRestoreReplacedInstanceLayer', id: '0:9' },
  { op: 'editorGetChildren', id: '0:6' }
)
// A library's replaced layer cannot be restored (assertNodeEditable throws, :84).
hand(
  ...SWAP_DOC,
  rect(P, 300, 300, { name: 'rep', width: 5, height: 5 }),
  { op: 'editorReplaceInstanceLayersWith', targetIds: ['0:8'], layerIds: ['0:9'] },
  upd('0:7', { librarySource: LIB }),
  { op: 'editorRestoreReplacedInstanceLayer', id: '0:9' },
  get('0:9')
)
// To frame (to-frame.ts:13-:90): a plain component, a variant, a library's, a frame, missing.
hand(
  ...SWAP_DOC,
  { op: 'editorCanConvertToFrame', id: '0:3' },
  { op: 'editorCanConvertToFrame', id: '0:7' },
  { op: 'editorCanConvertToFrame', id: 'missing' },
  { op: 'editorComponentInstanceCount', id: '0:3' },
  { op: 'editorRequestComponentToFrame', id: '0:3' },
  { op: 'editorRequestComponentToFrame', id: '0:7' },
  { op: 'editorConvertComponentToFrame', id: '0:7' },
  { op: 'editorConvertComponentToFrame', id: 'missing' },
  { op: 'editorEventLog' },
  { op: 'editorConvertComponentToFrame', id: '0:3' },
  get('0:3'),
  get('0:7'),
  { op: 'editorState' },
  { op: 'undoAction' },
  get('0:3'),
  get('0:7'),
  { op: 'redoAction' },
  { op: 'editorState' }
)
// Nested copies are detached too, and properties go with the component (to-frame.ts:24-:40,:76).
hand(
  frame(P, 0, 0, 50, 50, { name: 'Inner' }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 100, 0, 150, 100, { name: 'Outer' }),
  text('0:5', 1, 60, 'hi', { componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  upd('0:5', { componentPropertyDefinitions: [{ id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'hi' }] }),
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 4, y: 4 },
  { op: 'editorCreateInstance', componentId: '0:5' },
  { op: 'editorComponentInstanceCount', id: '0:3' },
  { op: 'editorConvertComponentToFrame', id: '0:3' },
  get('0:5'),
  { op: 'editorComponentInstanceCount', id: '0:5' },
  { op: 'editorConvertComponentToFrame', id: '0:5' },
  get('0:5'),
  { op: 'editorState' },
  { op: 'undoAction' },
  { op: 'editorState' }
)
// A variant and a library's component cannot go back to a frame.
hand(
  frame(P, 0, 0, 50, 50, { name: 'Button' }),
  frame(P, 100, 0, 50, 50, { name: 'Button2' }),
  select('0:3', '0:4'),
  { op: 'editorCreateComponentSet' },
  { op: 'editorCanConvertToFrame', id: '0:3' },
  { op: 'editorConvertComponentToFrame', id: '0:3' },
  upd('0:4', { librarySource: LIB }),
  { op: 'editorCanConvertToFrame', id: '0:4' },
  { op: 'editorState' }
)

// --- Statuses (statuses.ts) --------------------------------------------------------------------
const COLOR = { r: 0.5, g: 0.25, b: 1, a: 1 }
const SIMPLE = {
  preset: 'simple',
  states: [
    { id: 'draft', name: 'Draft', color: COLOR },
    { id: 'completed', name: 'Done', color: { r: 0, g: 1, b: 0, a: 1 } }
  ]
}
/** `0:3` frame (rectangle `0:4`), `0:5` frame, `0:6` text on the page. */
const STATUS_DOC: Op[] = [
  frame(P, 0, 0, 100, 60, { name: 'One' }),
  rect('0:3', 1, 1),
  frame(P, 200, 0, 100, 60, { name: 'Two' }),
  text(P, 400, 0, 'hi')
]
// setStatus and getShownStatus (statuses.ts:25-:56): placement refusals, no-ops, clearing.
hand(
  ...STATUS_DOC,
  { op: 'editorStatusWorkflow' },
  { op: 'editorGetShownStatus', id: '0:3' },
  { op: 'editorGetShownStatus', id: 'missing' },
  { op: 'editorSetStatus', ids: ['0:3', '0:4', '0:5', '0:6', 'missing', '0:3'], stateId: 'ready-for-dev' },
  { op: 'editorGetShownStatus', id: '0:3' },
  { op: 'editorGetShownStatus', id: '0:4' },
  { op: 'editorSetStatus', ids: ['0:3'], stateId: 'ready-for-dev' },
  { op: 'editorSetStatus', ids: ['0:3', '0:5'], stateId: 'completed' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'redoAction' },
  get('0:5'),
  { op: 'editorSetStatus', ids: ['0:3', '0:4', '0:5', '0:6'], stateId: null },
  { op: 'editorSetStatus', ids: ['0:3'], stateId: null },
  { op: 'undoAction' },
  { op: 'editorGetShownStatus', id: '0:5' },
  { op: 'editorSetStatus', ids: [], stateId: 'draft' },
  { op: 'editorState' }
)
// A layer inside one that shows a status cannot take its own (statusPlacement 'ancestor').
hand(
  ...STATUS_DOC,
  upd('0:4', { status: 'draft' }),
  { op: 'editorSetStatus', ids: ['0:4'], stateId: 'completed' },
  { op: 'editorSetStatus', ids: ['0:3'], stateId: 'completed' },
  { op: 'editorSetStatus', ids: ['0:4'], stateId: 'completed' },
  { op: 'editorSetStatus', ids: ['0:4'], stateId: null },
  { op: 'editorGetShownStatus', id: '0:4' },
  { op: 'editorGetShownStatus', id: '0:3' }
)
// setStatusWorkflow with moves (statuses.ts:66-:98): layers in a dropped state move or clear.
hand(
  ...STATUS_DOC,
  { op: 'editorSetStatus', ids: ['0:3', '0:5'], stateId: 'ready-for-dev' },
  { op: 'editorSetStatusWorkflow', workflow: SIMPLE, moves: { 'ready-for-dev': 'draft' } },
  { op: 'editorStatusWorkflow' },
  { op: 'editorGetShownStatus', id: '0:3' },
  { op: 'undoAction' },
  { op: 'editorStatusWorkflow' },
  { op: 'editorGetShownStatus', id: '0:3' },
  { op: 'redoAction' },
  { op: 'editorSetStatusWorkflow', workflow: SIMPLE, moves: { draft: null } },
  { op: 'editorGetShownStatus', id: '0:3' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'editorStatusWorkflow' },
  { op: 'editorSetStatusWorkflow', workflow: SIMPLE },
  { op: 'editorSetStatusWorkflow', workflow: SIMPLE, moves: null },
  { op: 'editorSetStatusWorkflow', workflow: SIMPLE, moves: { other: 'draft' } },
  { op: 'editorState' }
)
hand(...STATUS_DOC, { op: 'editorSetStatusWorkflow', workflow: 5 })
hand(...STATUS_DOC, { op: 'editorSetStatusWorkflow', workflow: SIMPLE, moves: 5 })

// --- Behaviours and play (behaviours/index.ts, play/islands.ts) --------------------------------
const TOGGLE = { kind: 'toggle', booleans: { value: { propertyId: 'p1' } }, numbers: {}, parts: {} }
/** `0:3` Switch component, `0:4` Page frame holding instance `0:6` ... see the ids in each script. */
hand(
  frame(P, 0, 0, 50, 50, { name: 'Switch' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: TOGGLE },
  get('0:3'),
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: { ...TOGGLE, kind: 'checkbox' } },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: null },
  { op: 'editorSetBehaviour', ownerId: '0:3' },
  { op: 'editorSetBehaviour', ownerId: 'missing', behaviour: TOGGLE },
  { op: 'editorSetBehaviour', ownerId: '0:2', behaviour: TOGGLE },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: 5 },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: { kind: 'nope' } },
  get('0:3'),
  { op: 'editorState' }
)
// playIslandRoots: top-level layers holding an instance with a behaviour, visible, not components.
hand(
  frame(P, 0, 0, 50, 50, { name: 'Switch' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: TOGGLE },
  frame(P, 100, 0, 100, 100, { name: 'Screen' }),
  frame('0:4', 5, 5, 60, 60, { name: 'Inner' }),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 1, y: 1 },
  frame(P, 300, 0, 100, 100, { name: 'Plain' }),
  frame(P, 500, 0, 100, 100, { name: 'Hidden', visible: false }),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:7', x: 1, y: 1 },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:8', x: 1, y: 1 },
  { op: 'playIslandRoots', pageId: P },
  { op: 'playIslandRoots', pageId: 'missing' },
  { op: 'playIslandRoots', pageId: '0:3' },
  upd('0:7', { visible: false }),
  { op: 'playIslandRoots', pageId: P },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: null },
  { op: 'playIslandRoots', pageId: P }
)
hand(
  frame(P, 0, 0, 50, 50, { name: 'A' }),
  frame(P, 100, 0, 50, 50, { name: 'B' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:4'),
  { op: 'editorCreateComponent' },
  select('0:3', '0:4'),
  { op: 'editorCreateComponentSet' },
  { op: 'editorSetBehaviour', ownerId: '0:5', behaviour: TOGGLE },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: TOGGLE },
  frame(P, 300, 0, 100, 100, { name: 'Screen' }),
  { op: 'editorCreateInstance', componentId: '0:4', parentId: '0:6', x: 1, y: 1 },
  { op: 'playIslandRoots', pageId: P },
  { op: 'editorState' }
)

// --- Component sync (component-sync.ts, graph-events.ts:100-:176) ------------------------------
// An edit of a component's layer is synced into its instances only at flushComponentSync (the TS
// editor flushes in a microtask after the script), so each script flushes where it looks.
hand(
  ...SWAP_DOC,
  { op: 'flushComponentSync' },
  upd('0:4', { width: 77 }),
  get('0:8'),
  { op: 'flushComponentSync' },
  get('0:8'),
  { op: 'flushComponentSync' },
  { op: 'editorEvents' },
  { op: 'undoAction' },
  { op: 'flushComponentSync' },
  get('0:8'),
  { op: 'editorState' }
)
// Created, deleted, reparented and reordered layers schedule the component that holds them.
hand(
  ...SWAP_DOC,
  rect('0:3', 40, 1, { name: 'a2' }),
  { op: 'flushComponentSync' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'deleteNode', id: '0:4' },
  { op: 'flushComponentSync' },
  { op: 'editorGetChildren', id: '0:7' },
  frame('0:3', 2, 2, 20, 20, { name: 'g' }),
  { op: 'reparentNode', id: '0:9', parent: '0:10' },
  { op: 'flushComponentSync' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'reparentNode', id: '0:9', parent: P },
  { op: 'flushComponentSync' },
  { op: 'editorGetChildren', id: '0:7' },
  rect('0:3', 50, 1, { name: 'a3' }),
  { op: 'insertChildAt', id: '0:12', parent: '0:3', index: 0 },
  { op: 'flushComponentSync' },
  { op: 'editorGetChildren', id: '0:7' },
  { op: 'editorState' }
)
// Nested components sync inner first, whichever layer was edited (componentSyncOrder).
hand(
  frame(P, 0, 0, 50, 50, { name: 'Inner' }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  frame(P, 100, 0, 150, 100, { name: 'Outer' }),
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 4, y: 4 },
  { op: 'editorCreateInstance', componentId: '0:5' },
  { op: 'flushComponentSync' },
  upd('0:4', { width: 33, fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] }),
  { op: 'flushComponentSync' },
  get('0:6'),
  { op: 'editorGetChildren', id: '0:7' },
  upd('0:5', { width: 222 }),
  { op: 'flushComponentSync' },
  get('0:7'),
  upd('0:6', { opacity: 0.5 }),
  upd('0:4', { height: 9 }),
  { op: 'flushComponentSync' },
  get('0:7'),
  { op: 'editorState' }
)
// Edits outside a component, in layout, or in imported state schedule nothing it syncs.
hand(
  ...SWAP_DOC,
  frame(P, 400, 0, 50, 50, { name: 'Plain' }),
  upd('0:9', { width: 60 }),
  { op: 'flushComponentSync' },
  { op: 'withLayoutMutations', ops: [upd('0:4', { width: 11 })] },
  { op: 'flushComponentSync' },
  get('0:8'),
  { op: 'applyImportedStateDuring', ops: [upd('0:4', { width: 12 })] },
  { op: 'flushComponentSync' },
  get('0:8'),
  upd('0:4', { width: 13 }),
  { op: 'flushComponentSync' },
  get('0:8'),
  { op: 'deleteNode', id: '0:7' },
  upd('0:4', { width: 14 }),
  { op: 'flushComponentSync' },
  { op: 'editorState' }
)
// An edit of a component whose instance is on another page (affectedPageIds).
hand(
  frame(P, 0, 0, 100, 60, { name: 'A' }),
  rect('0:3', 1, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'addPage', name: 'Two' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 4, y: 4 },
  upd('0:4', { width: 40 }),
  { op: 'flushComponentSync' },
  get('0:7'),
  { op: 'editorState' }
)

// Not recorded: a cycle of components throws 'Cyclic component synchronization dependency' at the
// flush (component-sync.ts:24), and the TS editor's microtask flush after the script throws it
// again as an uncaught error that ends the recorder, so no script can reach it.

// --- Bound visibility (visibility-edit.ts, layers.rs apply_node_visibility) --------------------
const BOUND = { propertyId: 'p1', field: 'VISIBLE' }
const SHOW = { id: 'p1', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }
/** `0:3` Card (rectangles `0:4` and `0:5` driven by `p1`, `0:6` plain), instance `0:7` (`0:8`, `0:9`, `0:10`). */
const BOUND_DOC: Op[] = [
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  rect('0:3', 1, 1, { componentPropertyReferences: [BOUND] }),
  rect('0:3', 30, 1, { componentPropertyReferences: [BOUND] }),
  rect('0:3', 60, 1),
  select('0:3'),
  { op: 'editorCreateComponent' },
  upd('0:3', { componentPropertyDefinitions: [SHOW] }),
  { op: 'editorCreateInstance', componentId: '0:3' }
]
// Hiding and showing a driven layer of an instance sets the property (:30-:87); a layer no
// property drives keeps a visibility override.
hand(
  ...BOUND_DOC,
  { op: 'setNodeVisibility', id: '0:9', visible: false },
  get('0:7'),
  get('0:9'),
  get('0:10'),
  { op: 'setNodeVisibility', id: '0:9', visible: false },
  { op: 'undoAction' },
  get('0:9'),
  get('0:7'),
  { op: 'redoAction' },
  { op: 'toggleNodeVisibility', id: '0:8' },
  get('0:8'),
  get('0:9'),
  { op: 'toggleNodeVisibility', id: '0:10' },
  get('0:7'),
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  get('0:7'),
  { op: 'editorState' }
)
// The property is not a boolean, is not defined by any instance, or is the layer's own on the
// definition (returns false, so the plain visibility edit runs).
hand(
  ...BOUND_DOC,
  upd('0:3', { componentPropertyDefinitions: [{ ...SHOW, type: 'TEXT', defaultValue: 'x' }] }),
  { op: 'setNodeVisibility', id: '0:9', visible: false },
  get('0:7'),
  { op: 'setNodeVisibility', id: '0:4', visible: false },
  get('0:4')
)
// An instance inside an instance records an override on the one above (takeAssignmentOverrideState).
hand(
  ...BOUND_DOC,
  frame(P, 300, 0, 200, 100, { name: 'Outer' }),
  select('0:11'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:11', x: 2, y: 2 },
  { op: 'editorCreateInstance', componentId: '0:11' },
  { op: 'editorGetChildren', id: '0:16' },
  { op: 'setNodeVisibility', id: '0:19', visible: false },
  get('0:16'),
  get('0:17'),
  get('0:19'),
  { op: 'setNodeVisibility', id: '0:14', visible: false },
  get('0:12'),
  { op: 'undoAction' },
  get('0:16'),
  get('0:19'),
  { op: 'redoAction' },
  get('0:16'),
  { op: 'editorState' }
)

// --- Variants (variants/{model,history,definitions,options,index}.ts) --------------------------
const SIZE = 'prop:0000000000000001'
const STATE = 'prop:0000000000000002'
const NEW1 = 'prop:0000000000000003'
/** Variants `0:3` Small/Rest, `0:4` Large/Rest, `0:5` Large/Hover of set `0:6`; properties Size and State. */
const VAR_DOC: Op[] = [
  frame(P, 0, 0, 50, 50, { name: 'Size=Small, State=Rest' }),
  frame(P, 100, 0, 60, 50, { name: 'Size=Large, State=Rest' }),
  frame(P, 200, 0, 60, 50, { name: 'Size=Large, State=Hover' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:4'),
  { op: 'editorCreateComponent' },
  select('0:5'),
  { op: 'editorCreateComponent' },
  select('0:3', '0:4', '0:5'),
  { op: 'editorCreateComponentSet' }
]
// addPropertyDefinition (definitions.ts:106-:150), removePropertyDefinition (:152-:190).
hand(
  ...VAR_DOC,
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: ' Color ', defaultValue: 'Red' },
  get('0:3'),
  get('0:6'),
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'Color' },
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: '   ' },
  { op: 'editorAddPropertyDefinition', setId: 'missing', name: 'x' },
  { op: 'editorAddPropertyDefinition', setId: '0:3', name: 'x' },
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'Label', type: 'TEXT', defaultValue: 'hi' },
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'Shown', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'Bad', type: 'NOPE' },
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'Empty', type: 'VARIANT' },
  get('0:6'),
  { op: 'undoAction' },
  { op: 'undoAction' },
  get('0:6'),
  { op: 'redoAction' },
  { op: 'editorRemovePropertyDefinition', setId: '0:6', propertyId: NEW1 },
  get('0:3'),
  { op: 'editorRemovePropertyDefinition', setId: '0:6', propertyId: NEW1 },
  { op: 'editorRemovePropertyDefinition', setId: '0:6', propertyId: 'prop:0000000000000004' },
  { op: 'editorRemovePropertyDefinition', setId: '0:3', propertyId: SIZE },
  { op: 'undoAction' },
  get('0:6'),
  { op: 'redoAction' },
  { op: 'editorState' }
)
// renamePropertyDefinition (:192-:250), reorderPropertyDefinitions (:25-:62).
hand(
  ...VAR_DOC,
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: SIZE, newName: ' Scale ' },
  get('0:3'),
  get('0:6'),
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: SIZE, newName: 'Scale' },
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: SIZE, newName: 'State' },
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: SIZE, newName: '  ' },
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: 'missing', newName: 'Z' },
  { op: 'editorRenamePropertyDefinition', setId: 'missing', propertyId: SIZE, newName: 'Z' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [STATE, SIZE] },
  get('0:4'),
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [STATE, SIZE] },
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [SIZE] },
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [SIZE, SIZE] },
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [SIZE, 'nope'] },
  { op: 'editorReorderPropertyDefinitions', setId: 'missing', propertyIds: [] },
  { op: 'undoAction' },
  get('0:4'),
  { op: 'redoAction' },
  { op: 'editorState' }
)
// Variant values: add, rename, reorder, remove (options.ts, definitions.ts:70-:104, :252-:300).
hand(
  ...VAR_DOC,
  { op: 'editorGetVariantOptions', setId: '0:6', propertyId: SIZE },
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: ' Medium ' },
  { op: 'editorGetVariantOptions', setId: '0:6', propertyId: SIZE },
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: 'Medium' },
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: ' ' },
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: 'missing', value: 'x' },
  { op: 'editorAddVariantValue', setId: '0:3', propertyId: SIZE, value: 'x' },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: ['Medium', 'Small', 'Large'] },
  get('0:6'),
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: ['Medium', 'Small', 'Large'] },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: ['Medium'] },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: ['Medium', 'Medium', 'Large'] },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: ['Medium', 'Small', 'X'] },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: 'missing', values: [] },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'Small', newValue: ' Tiny ' },
  get('0:3'),
  { op: 'editorGetVariantOptions', setId: '0:6', propertyId: SIZE },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'Tiny', newValue: 'Tiny' },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'Nope', newValue: 'X' },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'Tiny', newValue: 'Large' },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'Tiny', newValue: ' ' },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: 'missing', previousValue: 'a', newValue: 'b' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'editorGetVariantOptions', setId: '0:6', propertyId: SIZE },
  { op: 'redoAction' },
  { op: 'redoAction' },
  { op: 'redoAction' },
  { op: 'editorState' }
)
hand(
  ...VAR_DOC,
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: 'Medium' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Medium' },
  get('0:6'),
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Missing' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Small' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Small', replacement: 'Nope' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Small', replacement: 'Large' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: STATE, value: 'Hover', replacement: 'Rest' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: 'missing', value: 'x' },
  { op: 'editorRemoveVariantValue', setId: '0:3', propertyId: SIZE, value: 'x' },
  get('0:6'),
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: STATE, value: 'Rest', replacement: 'Hover' },
  { op: 'editorState' }
)
// Removing the default value moves the default (options.ts:93-:100); a value no variant uses goes.
hand(
  ...VAR_DOC,
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: 'Medium' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'Small', replacement: 'Medium' },
  get('0:6'),
  get('0:3')
)
// setVariantPropertyValue (:302-:350): changed, unchanged, conflict, invalid.
hand(
  ...VAR_DOC,
  { op: 'editorSetVariantPropertyValue', variantId: '0:3', propertyId: SIZE, value: ' Medium ' },
  get('0:3'),
  { op: 'editorSetVariantPropertyValue', variantId: '0:3', propertyId: SIZE, value: 'Medium' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:3', propertyId: SIZE, value: 'Large' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:4', propertyId: STATE, value: 'Hover' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:3', propertyId: SIZE, value: ' ' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:3', propertyId: 'missing', value: 'x' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:6', propertyId: SIZE, value: 'x' },
  { op: 'editorSetVariantPropertyValue', variantId: 'missing', propertyId: SIZE, value: 'x' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'editorState' }
)
// switchInstanceVariant (index.ts:67-:100): changed, unchanged, unavailable, invalid, read-only.
hand(
  ...VAR_DOC,
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'Size', newValue: 'Large' },
  get('0:7'),
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'Size', newValue: 'Large' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'Size', newValue: 'Small' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'State', newValue: 'Hover' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'Color', newValue: 'Red' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:3', propertyName: 'Size', newValue: 'Large' },
  { op: 'editorSwitchInstanceVariant', instanceId: 'missing', propertyName: 'Size', newValue: 'Large' },
  { op: 'undoAction' },
  get('0:7'),
  { op: 'redoAction' },
  { op: 'editorState' }
)
hand(
  frame(P, 0, 0, 50, 50, { name: 'Solo' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorSwitchInstanceVariant', instanceId: '0:4', propertyName: 'Size', newValue: 'Large' },
  upd('0:4', { componentId: null }),
  { op: 'editorSwitchInstanceVariant', instanceId: '0:4', propertyName: 'Size', newValue: 'Large' }
)
// A library's component set or variant cannot be edited (assertComponentSetEditable throws).
hand(
  ...VAR_DOC,
  upd('0:4', { librarySource: LIB }),
  { op: 'editorAddPropertyDefinition', setId: '0:6', name: 'X' },
  { op: 'editorRemovePropertyDefinition', setId: '0:6', propertyId: SIZE },
  { op: 'editorRenamePropertyDefinition', setId: '0:6', propertyId: SIZE, newName: 'Y' },
  { op: 'editorReorderPropertyDefinitions', setId: '0:6', propertyIds: [STATE, SIZE] },
  { op: 'editorAddVariantValue', setId: '0:6', propertyId: SIZE, value: 'x' },
  { op: 'editorReorderVariantValues', setId: '0:6', propertyId: SIZE, values: [] },
  { op: 'editorRenameVariantValue', setId: '0:6', propertyId: SIZE, previousValue: 'a', newValue: 'b' },
  { op: 'editorRemoveVariantValue', setId: '0:6', propertyId: SIZE, value: 'x' },
  { op: 'editorSetVariantPropertyValue', variantId: '0:4', propertyId: SIZE, value: 'x' },
  { op: 'editorCreateInstance', componentId: '0:4' },
  upd('0:7', { librarySource: LIB }),
  { op: 'editorSwitchInstanceVariant', instanceId: '0:7', propertyName: 'Size', newValue: 'Small' },
  get('0:6')
)

// addVariant (add.ts:178), duplicateVariant and removeVariant (index.ts:112-:146).
hand(
  ...VAR_DOC,
  { op: 'editorAddVariant', nodeId: '0:6' },
  get('0:6'),
  { op: 'editorGetNode', id: '0:7' },
  { op: 'editorAddVariant', nodeId: '0:3' },
  { op: 'editorAddVariant', nodeId: '0:2' },
  { op: 'editorAddVariant', nodeId: 'missing' },
  { op: 'undoAction' },
  get('0:6'),
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'redoAction' },
  { op: 'editorDuplicateVariant', variantId: '0:4' },
  get('0:6'),
  { op: 'editorDuplicateVariant', variantId: '0:6' },
  { op: 'editorDuplicateVariant', variantId: 'missing' },
  { op: 'undoAction' },
  { op: 'redoAction' },
  { op: 'editorRemoveVariant', variantId: '0:4' },
  get('0:6'),
  { op: 'undoAction' },
  get('0:6'),
  { op: 'redoAction' },
  { op: 'editorRemoveVariant', variantId: '0:6' },
  { op: 'editorRemoveVariant', variantId: 'missing' },
  { op: 'editorState' }
)
hand(
  frame(P, 40, 30, 50, 50, { name: 'Solo' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorAddVariant', nodeId: '0:3' },
  get('0:4'),
  get('0:5'),
  get('0:3'),
  { op: 'undoAction' },
  get('0:4'),
  { op: 'redoAction' },
  { op: 'editorRemoveVariant', variantId: '0:5' },
  { op: 'editorRemoveVariant', variantId: '0:3' },
  { op: 'editorRemoveVariant', variantId: '0:3' },
  { op: 'editorState' }
)
hand(
  ...VAR_DOC,
  upd('0:3', { librarySource: LIB }),
  { op: 'editorAddVariant', nodeId: '0:6' },
  { op: 'editorDuplicateVariant', variantId: '0:3' },
  { op: 'editorRemoveVariant', variantId: '0:3' }
)
// setInstanceComponentProperty (properties.ts:127-:179): a boolean property drives layers; undo
// puts back the assignments, the override state and each layer.
hand(
  ...BOUND_DOC,
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:7', propertyId: 'p1' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:7', propertyId: 'p1', value: 'false' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:7', propertyId: 'p1' },
  get('0:7'),
  get('0:8'),
  get('0:9'),
  { op: 'undoAction' },
  get('0:7'),
  get('0:8'),
  { op: 'redoAction' },
  get('0:8'),
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:7', propertyId: 'p1', value: 'true' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:7', propertyId: 'nope', value: 'x' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:3', propertyId: 'p1', value: 'x' },
  { op: 'editorSetInstanceComponentProperty', instanceId: 'missing', propertyId: 'p1', value: 'x' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:7', propertyId: 'nope' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:3', propertyId: 'p1' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  get('0:8'),
  { op: 'editorState' }
)
// A property set on a nested instance records an override on the instance above, undone too.
hand(
  frame(P, 0, 0, 100, 60, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1', componentPropertyReferences: [BOUND] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  upd('0:3', { componentPropertyDefinitions: [SHOW] }),
  frame(P, 300, 0, 200, 100, { name: 'Host' }),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:5', x: 5, y: 5 },
  select('0:5'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:5' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:9', propertyId: 'p1', value: 'false' },
  get('0:8'),
  get('0:9'),
  get('0:10'),
  { op: 'undoAction' },
  get('0:8'),
  get('0:9'),
  { op: 'redoAction' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:9', propertyId: 'p1' },
  { op: 'editorState' }
)
// A variant property switches the instance (properties.ts:136-:139).
hand(
  ...VAR_DOC,
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:7', propertyId: SIZE, value: 'Large' },
  get('0:7'),
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:7', propertyId: SIZE },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:7', propertyId: SIZE, value: 'Nope' },
  { op: 'undoAction' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:7', propertyId: SIZE }
)
// An instance-swap property (properties.ts:140-:145): swaps the nested instance, undone as one edit.
const SWAPPROP = { id: 'ps', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:3' }
const SWAPDOC: Op[] = [
  frame(P, 0, 0, 40, 40, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  frame(P, 100, 0, 60, 40, { name: 'B' }),
  rect('0:5', 2, 2, { name: 'b1', width: 30 }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:5'),
  { op: 'editorCreateComponent' },
  frame(P, 300, 0, 120, 80, { name: 'Host' }),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:7', x: 5, y: 5 },
  upd('0:8', { componentPropertyReferences: [{ propertyId: 'ps', field: 'INSTANCE_SWAP' }] }),
  select('0:7'),
  { op: 'editorCreateComponent' },
  upd('0:7', { componentPropertyDefinitions: [SWAPPROP] }),
  { op: 'editorCreateInstance', componentId: '0:7' }
]
hand(
  ...SWAPDOC,
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:10', propertyId: 'ps' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:10', propertyId: 'ps', value: '0:5' },
  get('0:10'),
  { op: 'editorGetChildren', id: '0:10' },
  { op: 'editorGetInstanceComponentPropertyValue', instanceId: '0:10', propertyId: 'ps' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:10', propertyId: 'ps', value: 'nope' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:10' },
  { op: 'redoAction' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:10', propertyId: 'ps', value: '0:3' },
  { op: 'editorState' }
)
// Sets of variations (variations.ts, variations/create.ts, variations/pick.ts).
const VF = (id: string) => ({ op: 'editorGetVariationSet', nodeId: id })
hand(
  frame(P, 0, 0, 100, 60, { name: 'Card' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  frame(P, 400, 0, 50, 50, { name: 'Neighbour' }),
  VF('0:3'),
  { op: 'editorCanCreateVariations', nodeId: '0:3' },
  { op: 'editorIsVariationOriginalChanged', nodeId: '0:3' },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 2, labels: ['Calmer palette', ' '] },
  get('0:6'),
  { op: 'editorGetNode', id: '0:7' },
  VF('0:3'),
  VF('0:6'),
  VF('0:7'),
  { op: 'editorIsVariationOriginalChanged', nodeId: '0:3' },
  upd('0:3', { width: 120 }),
  { op: 'editorIsVariationOriginalChanged', nodeId: '0:6' },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:6', count: 1, labels: ['From a version'] },
  VF('0:3'),
  { op: 'editorDuplicateAsVariation', nodeId: '0:3' },
  { op: 'undoAction' },
  VF('0:3'),
  { op: 'redoAction' },
  { op: 'editorCanCreateVariations', nodeId: '0:6' },
  { op: 'editorCanCreateVariations', nodeId: '0:5' },
  { op: 'editorState' }
)
// Refusals and request checks (create.ts:56-:120).
hand(
  frame(P, 0, 0, 100, 60, { name: 'Card' }),
  { op: 'editorCanCreateVariations', nodeId: '0:2' },
  { op: 'editorCanCreateVariations', nodeId: 'missing' },
  { op: 'editorCreateVariations', nodeId: '0:2', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: 'missing', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 0, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 9, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1.5, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: ['a', 'b'] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: ['x'.repeat(41)] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 3, labels: ['x'.repeat(40)] },
  { op: 'editorCanCreateVariations', nodeId: '0:4' },
  { op: 'editorCreateVariations', nodeId: '0:4', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:4', count: 1, labels: [] },
  VF('0:4'),
  { op: 'editorState' }
)
// A section, a set inside an instance and a library layer cannot be varied.
hand(
  frame(P, 0, 0, 100, 60, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorCanCreateVariations', nodeId: '0:6' },
  { op: 'editorCanCreateVariations', nodeId: '0:4' },
  { op: 'editorCreateVariations', nodeId: '0:4', count: 1, labels: [] },
  { op: 'editorCreateVariations', nodeId: '0:6', count: 1, labels: [] },
  upd('0:3', { librarySource: LIB }),
  { op: 'editorCanCreateVariations', nodeId: '0:3' },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: [] },
  frame(P, 600, 0, 50, 50, { name: 'Free' }),
  { op: 'editorCreateVariations', nodeId: '0:9', count: 1, labels: [] },
  { op: 'editorCanCreateVariations', nodeId: '0:10' },
  { op: 'editorCreateVariations', nodeId: '0:10', count: 1, labels: [] },
  { op: 'editorGetNode', id: '0:10' }
)
// Pick (pick.ts:15-:35, :134-:150): replaces the original, selects it; refusals throw.
hand(
  frame(P, 0, 0, 100, 60, { name: 'Card' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  { op: 'editorCreateVariations', nodeId: '0:3', count: 2, labels: ['One', 'Two'] },
  upd('0:7', { width: 160, name: 'Wide' }),
  { op: 'editorPickVariation', versionId: '0:7' },
  get('0:3'),
  { op: 'editorGetChildren', id: '0:3' },
  { op: 'editorGetNode', id: '0:5' },
  { op: 'undoAction' },
  get('0:3'),
  VF('0:3'),
  { op: 'redoAction' },
  { op: 'editorPickVariation', versionId: '0:3' },
  { op: 'editorPickVariation', versionId: 'missing' },
  { op: 'editorState' }
)
hand(
  frame(P, 0, 0, 100, 60, { name: 'Card' }),
  { op: 'editorCreateVariations', nodeId: '0:3', count: 2, labels: [] },
  { op: 'editorPickVariation', versionId: '0:4' },
  { op: 'editorPickVariation', versionId: '0:3' },
  upd('0:3', { locked: true }),
  { op: 'editorPickVariation', versionId: '0:5' },
  VF('0:5'),
  upd('0:3', { locked: false }),
  upd('0:3', { librarySource: LIB }),
  { op: 'editorPickVariation', versionId: '0:5' },
  VF('0:5'),
  { op: 'editorPickVariation', versionId: '0:5' }
)
// Discard (variations.ts:103-:114): removes the set and selects the original.
hand(
  frame(P, 0, 0, 100, 60, { name: 'Card' }),
  { op: 'editorCreateVariations', nodeId: '0:3', count: 2, labels: [] },
  { op: 'editorDiscardVariations', nodeId: '0:5' },
  { op: 'editorGetSelection' },
  get('0:4'),
  { op: 'undoAction' },
  VF('0:3'),
  { op: 'redoAction' },
  { op: 'editorDiscardVariations', nodeId: '0:3' },
  { op: 'editorCreateVariations', nodeId: '0:3', count: 1, labels: [] },
  { op: 'deleteNode', id: '0:3' },
  VF('0:6'),
  { op: 'editorDiscardVariations', nodeId: '0:6' },
  { op: 'editorState' }
)
// Component property authoring (authoring/index.ts, context.ts, values.ts). Text layers are left
// out: writing a text property's source needs the text engine.
/** Components `0:3` A (rect `0:4`) and `0:5` B (rect `0:6`); `0:7` Host (rect `0:8`, nested instance `0:9` of A). */
const AUTH_DOC: Op[] = [
  frame(P, 0, 0, 40, 40, { name: 'A' }),
  rect('0:3', 1, 1, { name: 'a1' }),
  frame(P, 100, 0, 60, 40, { name: 'B' }),
  rect('0:5', 2, 2, { name: 'b1', width: 30 }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:5'),
  { op: 'editorCreateComponent' },
  frame(P, 300, 0, 120, 80, { name: 'Host' }),
  rect('0:7', 60, 5, { name: 'h1' }),
  { op: 'editorCreateInstance', componentId: '0:3', parentId: '0:7', x: 5, y: 5 },
  select('0:7'),
  { op: 'editorCreateComponent' }
]
const PROP1 = 'prop:0000000000000001'
const PROP2 = 'prop:0000000000000002'
hand(
  ...AUTH_DOC,
  { op: 'editorGetComponentPropertyAuthoring', nodeId: '0:8' },
  { op: 'editorGetComponentPropertyAuthoring', nodeId: '0:9' },
  { op: 'editorGetComponentPropertyAuthoring', nodeId: '0:10' },
  { op: 'editorGetComponentPropertyAuthoring', nodeId: '0:7' },
  { op: 'editorGetComponentPropertyAuthoring', nodeId: 'missing' },
  { op: 'editorGetExposableInstances', componentId: '0:7' },
  { op: 'editorGetExposableInstances', componentId: '0:3' },
  // create
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: ' Show ', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: ' ', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Flag', type: 'BOOLEAN', defaultValue: 'maybe' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Variant', type: 'VARIANT', defaultValue: 'x' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: 'nope' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Icon', type: 'INSTANCE_SWAP', defaultValue: '0:3' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Label', type: 'TEXT', defaultValue: 'Hello' },
  { op: 'editorCreateComponentProperty', ownerId: '0:8', name: 'x', type: 'TEXT', defaultValue: 'y' },
  { op: 'editorCreateComponentProperty', ownerId: 'missing', name: 'x', type: 'TEXT', defaultValue: 'y' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'Bad', type: 'NOPE', defaultValue: 'y' },
  get('0:7'),
  { op: 'undoAction' },
  { op: 'undoAction' },
  get('0:7'),
  { op: 'redoAction' },
  { op: 'redoAction' },
  // bind and detach
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: PROP1 },
  get('0:8'),
  { op: 'editorGetComponentPropertyBindings', ownerId: '0:7', propertyId: PROP1 },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: PROP1 },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: PROP2 },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: 'missing' },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'INSTANCE_SWAP', propertyId: PROP2 },
  { op: 'editorBindComponentProperty', nodeId: '0:9', field: 'INSTANCE_SWAP', propertyId: PROP2 },
  { op: 'editorBindComponentProperty', nodeId: '0:9', field: 'INSTANCE_SWAP', propertyId: PROP1 },
  { op: 'editorBindComponentProperty', nodeId: '0:7', field: 'VISIBLE', propertyId: PROP1 },
  { op: 'editorBindComponentProperty', nodeId: 'missing', field: 'VISIBLE', propertyId: PROP1 },
  { op: 'undoAction' },
  get('0:9'),
  { op: 'redoAction' },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE' },
  get('0:8'),
  { op: 'undoAction' },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: null },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: PROP1 },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'BOGUS', propertyId: PROP1 },
  { op: 'editorState' }
)
hand(
  ...AUTH_DOC,
  // expose creates a property from the layer, then links it
  { op: 'editorExposeComponentProperty', nodeId: '0:8', field: 'VISIBLE', name: 'Visible' },
  get('0:7'),
  get('0:8'),
  { op: 'editorExposeComponentProperty', nodeId: '0:8', field: 'VISIBLE', name: 'Visible' },
  { op: 'editorExposeComponentProperty', nodeId: '0:9', field: 'INSTANCE_SWAP', name: 'Icon' },
  get('0:9'),
  { op: 'editorExposeComponentProperty', nodeId: '0:9', field: 'TEXT', name: 'T' },
  { op: 'editorExposeComponentProperty', nodeId: '0:7', field: 'VISIBLE', name: 'Q' },
  { op: 'undoAction' },
  get('0:7'),
  get('0:9'),
  { op: 'redoAction' },
  // rename
  { op: 'editorRenameComponentProperty', ownerId: '0:7', propertyId: PROP1, name: ' Shown ' },
  { op: 'editorRenameComponentProperty', ownerId: '0:7', propertyId: PROP1, name: 'Shown' },
  { op: 'editorRenameComponentProperty', ownerId: '0:7', propertyId: PROP1, name: 'Icon' },
  { op: 'editorRenameComponentProperty', ownerId: '0:7', propertyId: PROP1, name: ' ' },
  { op: 'editorRenameComponentProperty', ownerId: '0:7', propertyId: 'missing', name: 'x' },
  { op: 'editorRenameComponentProperty', ownerId: '0:8', propertyId: PROP1, name: 'x' },
  get('0:7'),
  { op: 'undoAction' },
  get('0:7'),
  // default
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: PROP1, value: 'false' },
  get('0:8'),
  get('0:7'),
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: PROP1, value: 'false' },
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: PROP1, value: 'maybe' },
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: PROP2, value: '0:5' },
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: PROP2, value: 'nope' },
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:7', propertyId: 'missing', value: 'x' },
  { op: 'undoAction' },
  get('0:8'),
  get('0:9'),
  { op: 'redoAction' },
  { op: 'editorState' }
)
// Delete, move and nested-instance exposure.
hand(
  ...AUTH_DOC,
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'P1', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'P2', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorCreateComponentProperty', ownerId: '0:7', name: 'P3', type: 'BOOLEAN', defaultValue: 'false' },
  { op: 'editorBindComponentProperty', nodeId: '0:8', field: 'VISIBLE', propertyId: PROP2 },
  { op: 'editorCreateInstance', componentId: '0:7' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:11', propertyId: PROP2, value: 'false' },
  get('0:11'),
  { op: 'editorMoveComponentProperty', ownerId: '0:7', propertyId: PROP1, index: 2 },
  get('0:7'),
  { op: 'editorMoveComponentProperty', ownerId: '0:7', propertyId: PROP1, index: 2 },
  { op: 'editorMoveComponentProperty', ownerId: '0:7', propertyId: PROP1, index: 3 },
  { op: 'editorMoveComponentProperty', ownerId: '0:7', propertyId: PROP1, index: -1 },
  { op: 'editorMoveComponentProperty', ownerId: '0:7', propertyId: 'missing', index: 0 },
  { op: 'editorMoveComponentProperty', ownerId: '0:8', propertyId: PROP1, index: 0 },
  { op: 'undoAction' },
  get('0:7'),
  { op: 'redoAction' },
  { op: 'editorDeleteComponentProperty', ownerId: '0:7', propertyId: PROP2 },
  get('0:7'),
  get('0:8'),
  get('0:11'),
  { op: 'editorDeleteComponentProperty', ownerId: '0:7', propertyId: PROP2 },
  { op: 'editorDeleteComponentProperty', ownerId: '0:8', propertyId: PROP1 },
  { op: 'undoAction' },
  get('0:7'),
  get('0:8'),
  get('0:11'),
  { op: 'redoAction' },
  { op: 'editorGetExposableInstances', componentId: '0:7' },
  { op: 'editorSetInstanceExposed', nodeId: '0:9', exposed: true },
  get('0:9'),
  { op: 'editorSetInstanceExposed', nodeId: '0:9', exposed: true },
  { op: 'editorSetInstanceExposed', nodeId: '0:9', exposed: false },
  { op: 'undoAction' },
  get('0:9'),
  { op: 'editorSetInstanceExposed', nodeId: '0:8', exposed: true },
  { op: 'editorSetInstanceExposed', nodeId: '0:12', exposed: true },
  { op: 'editorSetInstanceExposed', nodeId: 'missing', exposed: true },
  { op: 'editorState' }
)
// A move in a component set goes through the set's reorder (variants), and a library layer is read-only.
hand(
  ...VAR_DOC,
  { op: 'editorMoveComponentProperty', ownerId: '0:6', propertyId: SIZE, index: 1 },
  get('0:6'),
  { op: 'editorMoveComponentProperty', ownerId: '0:6', propertyId: SIZE, index: 0 },
  { op: 'editorMoveComponentProperty', ownerId: '0:6', propertyId: SIZE, index: 5 },
  upd('0:3', { librarySource: LIB }),
  { op: 'editorCreateComponentProperty', ownerId: '0:3', name: 'x', type: 'BOOLEAN', defaultValue: 'true' },
  { op: 'editorMoveComponentProperty', ownerId: '0:3', propertyId: SIZE, index: 0 },
  { op: 'editorSetInstanceExposed', nodeId: '0:3', exposed: true },
  { op: 'editorBindComponentProperty', nodeId: '0:3', field: 'VISIBLE', propertyId: SIZE },
  { op: 'editorGetComponentPropertyAuthoring', nodeId: '0:3' }
)
// Behaviour completion (behaviours/complete.ts): text, part, variant and state properties a
// behaviour is missing are created and bound in one undo step.
/** Component `0:3` Switch holding text `0:4` and rect `0:5`, with a toggle behaviour. */
const BEHAVIOUR_DOC: Op[] = [
  frame(P, 0, 0, 100, 60, { name: 'Switch' }),
  text('0:3', 4, 4, 'Hello'),
  rect('0:3', 50, 4),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorSetBehaviour', ownerId: '0:3', behaviour: TOGGLE }
]
hand(
  ...BEHAVIOUR_DOC,
  { op: 'editorAddBehaviourText', ownerId: '0:3', valueId: 'label', name: 'Label' },
  get('0:3'),
  get('0:4'),
  { op: 'editorAddBehaviourText', ownerId: '0:3', valueId: 'hint', name: 'Hint' },
  { op: 'editorGetChildren', id: '0:3' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:3' },
  get('0:3'),
  { op: 'redoAction' },
  { op: 'editorAddBehaviourText', ownerId: 'missing', valueId: 'x', name: 'X' },
  { op: 'editorAddBehaviourText', ownerId: '0:5', valueId: 'x', name: 'X' },
  { op: 'editorState' }
)
hand(
  ...BEHAVIOUR_DOC,
  { op: 'editorAddBehaviourPart', ownerId: '0:3', partId: 'icon', name: 'Icon' },
  { op: 'editorGetChildren', id: '0:3' },
  get('0:3'),
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:3' },
  { op: 'redoAction' },
  { op: 'editorAddBehaviourPart', ownerId: '0:5', partId: 'icon', name: 'Icon' },
  { op: 'editorState' }
)
// A lone component becomes the only variant of a new set that takes over the behaviour.
hand(
  ...BEHAVIOUR_DOC,
  { op: 'editorAddBehaviourVariant', ownerId: '0:3', valueId: 'value', name: 'Checked' },
  { op: 'editorGetChildren', id: P },
  get('0:3'),
  { op: 'editorGetNode', id: '0:6' },
  { op: 'editorSelection' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: P },
  { op: 'redoAction' },
  { op: 'editorAddBehaviourVariant', ownerId: '0:6', valueId: 'value2', name: 'Checked' },
  { op: 'editorAddBehaviourVariant', ownerId: '0:6', valueId: 'value3', name: 'Other' },
  { op: 'editorState' }
)
hand(
  ...BEHAVIOUR_DOC,
  { op: 'editorAddBehaviourStates', ownerId: '0:3' },
  { op: 'editorGetChildren', id: P },
  get('0:6'),
  { op: 'editorGetNode', id: '0:3' },
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: P },
  { op: 'redoAction' },
  { op: 'editorAddBehaviourStates', ownerId: '0:6' },
  { op: 'editorAddBehaviourStates', ownerId: '0:6' },
  { op: 'editorAddBehaviourStates', ownerId: '0:6' },
  { op: 'editorAddBehaviourStates', ownerId: 'missing' },
  { op: 'editorAddBehaviourStates', ownerId: '0:5' },
  { op: 'editorState' }
)
hand(
  frame(P, 0, 0, 100, 60, { name: 'Bare' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorAddBehaviourStates', ownerId: '0:3' },
  { op: 'editorAddBehaviourVariant', ownerId: '0:3', valueId: 'a', name: 'B' },
  { op: 'editorAddBehaviourText', ownerId: '0:3', valueId: 'a', name: 'B' },
  { op: 'editorAddBehaviourPart', ownerId: '0:3', partId: 'a', name: 'B' }
)
// --- Generated scripts -------------------------------------------------------------------------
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

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const scripts: Op[][] = []
  for (let s = 0; s < GENERATED; s++) {
    const ops: Op[] = [{ op: 'editorCreate' }]
    const nodes: string[] = []
    const components: string[] = []
    let next = 3
    const add = (op: Op): string => {
      ops.push(op)
      const id = `0:${next++}`
      nodes.push(id)
      return id
    }
    const count = 3 + Math.floor(random() * 4)
    for (let i = 0; i < count; i++) {
      const r = random()
      const parent = nodes.length > 0 && random() < 0.4 ? pick(nodes.filter((id) => !components.includes(id))) ?? P : P
      if (r < 0.5) add(frame(parent, Math.round(random() * 300), Math.round(random() * 300), 40 + Math.round(random() * 80), 30 + Math.round(random() * 60), { name: pick(['Card', 'Row', 'A/B', 'S=1, T=2', 'Card']) }))
      else if (r < 0.8) add(rect(parent, Math.round(random() * 50), Math.round(random() * 50)))
      else add(text(parent, Math.round(random() * 50), Math.round(random() * 50), pick(['x', 'Hello', ''])))
    }
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      const anyNode = (): string => (random() < 0.05 ? 'missing' : pick(nodes))
      if (random() < 0.4) {
        const propertyId = (): string => `prop:${(1 + Math.floor(random() * 4)).toString(16).padStart(16, '0')}`
        const value = (): string => pick(['Small', 'Large', 'Red', ' Mid ', ''])
        const extra: Op[][] = [
          [{ op: 'editorSwapInstance', instanceId: anyNode(), componentId: anyNode() }],
          [{ op: 'editorAddPropertyDefinition', setId: anyNode(), name: pick(['Size', 'State', ' ', 'Size']), defaultValue: value() }],
          [{ op: 'editorRemovePropertyDefinition', setId: anyNode(), propertyId: propertyId() }],
          [{ op: 'editorRenamePropertyDefinition', setId: anyNode(), propertyId: propertyId(), newName: pick(['Scale', 'State', '']) }],
          [{ op: 'editorReorderPropertyDefinitions', setId: anyNode(), propertyIds: [propertyId(), propertyId()] }],
          [{ op: 'editorAddVariantValue', setId: anyNode(), propertyId: propertyId(), value: value() }],
          [{ op: 'editorRenameVariantValue', setId: anyNode(), propertyId: propertyId(), previousValue: value(), newValue: value() }],
          [{ op: 'editorRemoveVariantValue', setId: anyNode(), propertyId: propertyId(), value: value(), replacement: value() }],
          [{ op: 'editorSetVariantPropertyValue', variantId: anyNode(), propertyId: propertyId(), value: value() }],
          [{ op: 'editorSwitchInstanceVariant', instanceId: anyNode(), propertyName: pick(['Size', 'State']), newValue: value() }],
          [{ op: 'editorAddVariant', nodeId: anyNode() }],
          [{ op: 'editorDuplicateVariant', variantId: anyNode() }],
          [{ op: 'editorRemoveVariant', variantId: anyNode() }],
          [{ op: 'editorSetInstanceComponentProperty', instanceId: anyNode(), propertyId: propertyId(), value: value() }],
          [{ op: 'editorCreateVariations', nodeId: anyNode(), count: pick([1, 2, 3, 0]), labels: [] }],
          [{ op: 'editorDuplicateAsVariation', nodeId: anyNode() }],
          [{ op: 'editorPickVariation', versionId: anyNode() }],
          [{ op: 'editorDiscardVariations', nodeId: anyNode() }],
          [{ op: 'editorGetVariationSet', nodeId: anyNode() }],
          [{ op: 'editorSetStatus', ids: [anyNode()], stateId: pick(['ready', 'review', 'nope']) }],
          [{ op: 'flushComponentSync' }],
          [{ op: 'editorSetBehaviour', ownerId: anyNode(), behaviour: TOGGLE }, { op: 'editorAddBehaviourStates', ownerId: anyNode() }],
          [{ op: 'editorSetBehaviour', ownerId: anyNode(), behaviour: TOGGLE }, { op: 'editorAddBehaviourText', ownerId: anyNode(), valueId: 'label', name: 'Label' }],
          [{ op: 'editorSetBehaviour', ownerId: anyNode(), behaviour: TOGGLE }, { op: 'editorAddBehaviourPart', ownerId: anyNode(), partId: 'icon', name: 'Icon' }],
          [{ op: 'editorSetBehaviour', ownerId: anyNode(), behaviour: TOGGLE }, { op: 'editorAddBehaviourVariant', ownerId: anyNode(), valueId: 'v', name: 'On' }],
          [{ op: 'editorCreateComponentProperty', ownerId: anyNode(), name: pick(['Show', 'Icon', ' ']), type: pick(['BOOLEAN', 'INSTANCE_SWAP', 'TEXT', 'VARIANT']), defaultValue: pick(['true', 'false', anyNode()]) }],
          [{ op: 'editorExposeComponentProperty', nodeId: anyNode(), field: pick(['VISIBLE', 'INSTANCE_SWAP']), name: pick(['Prop', ' ']) }],
          [{ op: 'editorBindComponentProperty', nodeId: anyNode(), field: pick(['VISIBLE', 'INSTANCE_SWAP']), propertyId: pick([propertyId(), null]) }],
          [{ op: 'editorRenameComponentProperty', ownerId: anyNode(), propertyId: propertyId(), name: pick(['Renamed', 'Show']) }],
          [{ op: 'editorSetComponentPropertyDefault', ownerId: anyNode(), propertyId: propertyId(), value: pick(['true', 'false', anyNode()]) }],
          [{ op: 'editorDeleteComponentProperty', ownerId: anyNode(), propertyId: propertyId() }],
          [{ op: 'editorMoveComponentProperty', ownerId: anyNode(), propertyId: propertyId(), index: pick([0, 1, 2, -1]) }],
          [{ op: 'editorSetInstanceExposed', nodeId: anyNode(), exposed: random() < 0.5 }],
          [{ op: 'editorGetComponentPropertyAuthoring', nodeId: anyNode() }],
          [{ op: 'editorCanConvertToFrame', id: anyNode() }, { op: 'editorConvertComponentToFrame', id: anyNode() }],
          [{ op: 'editorCanPushInstanceOverrides', id: anyNode() }, { op: 'editorPushInstanceOverrides', id: anyNode() }],
          [{ op: 'editorResetInstanceOverrides', id: anyNode() }],
          [{ op: 'setNodeVisibility', id: anyNode(), visible: random() < 0.5 }]
        ]
        ops.push(...pick(extra))
      } else if (r < 0.2) {
        ops.push(select(anyNode(), ...(random() < 0.3 ? [anyNode()] : [])))
        ops.push({ op: 'editorCreateComponent' })
        for (const id of nodes) if (!components.includes(id)) components.push(id)
      } else if (r < 0.4) ops.push({ op: 'editorCreateInstance', componentId: anyNode(), ...(random() < 0.5 ? { x: Math.round(random() * 400), y: Math.round(random() * 400) } : {}), ...(random() < 0.2 ? { parentId: anyNode() } : {}) })
      else if (r < 0.5) ops.push(select(anyNode()), { op: 'editorDetachInstance' })
      else if (r < 0.6) ops.push(select(...nodes.slice(0, 2 + Math.floor(random() * 3))), { op: 'editorCreateComponentSet' })
      else if (r < 0.65) ops.push({ op: 'editorCanCombineAsVariants', ids: nodes.slice(0, 2 + Math.floor(random() * 3)) })
      else if (r < 0.8) ops.push({ op: 'undoAction' })
      else if (r < 0.9) ops.push({ op: 'redoAction' })
      else ops.push(get(anyNode()))
    }
    ops.push(...END, ...nodes.slice(0, 3).map(get), { op: 'editorGetChildren', id: P })
    scripts.push(ops)
  }
  return scripts
}

// --- Lane W: text a component property writes, measured through slice E6 --------------------
// `measurePropertyText` (properties.ts:38) after a property value (:59, :163) and the text source
// value `componentPropertyTextChanges` (values.ts:31, :56) when a TEXT field is bound or its
// default changes. The texts size themselves (`textAutoResize`) or keep a fixed box.
const W_LABEL = { id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'hi' }
/** `0:3` Card (texts `0:4` auto width, `0:5` auto height, both driven by `p1`), instance `0:6`. */
const W_TEXT_DOC: Op[] = [
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 10, 'hi', { textAutoResize: 'WIDTH_AND_HEIGHT', componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  text('0:3', 1, 40, 'hi', { textAutoResize: 'HEIGHT', fontSize: 20, componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  upd('0:3', { componentPropertyDefinitions: [W_LABEL] }),
  { op: 'editorCreateInstance', componentId: '0:3' }
]
hand(
  ...W_TEXT_DOC,
  { op: 'editorGetChildren', id: '0:6' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:6', propertyId: 'p1', value: 'A much longer label that wraps' },
  get('0:7'),
  get('0:8'),
  { op: 'undoAction' },
  get('0:7'),
  get('0:8'),
  { op: 'redoAction' },
  get('0:7'),
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:6', propertyId: 'p1', value: '' },
  get('0:7'),
  get('0:8')
)
// The default of a TEXT property rewrites the bound texts of the component (properties.ts).
hand(
  ...W_TEXT_DOC,
  { op: 'editorSetComponentPropertyDefault', ownerId: '0:3', propertyId: 'p1', value: 'Default text here' },
  get('0:4'),
  get('0:5'),
  get('0:7'),
  { op: 'undoAction' },
  get('0:4'),
  get('0:5'),
  { op: 'redoAction' },
  get('0:4')
)
// Binding a TEXT field shows the property's default in the layer, measured.
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 10, 'x', { textAutoResize: 'WIDTH_AND_HEIGHT' }),
  text('0:3', 1, 40, 'y', { textAutoResize: 'NONE' }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateComponentProperty', ownerId: '0:3', name: 'Label', type: 'TEXT', defaultValue: 'Bound default' },
  { op: 'editorBindComponentProperty', nodeId: '0:4', field: 'TEXT', propertyId: 'prop:0000000000000001' },
  get('0:4'),
  { op: 'editorBindComponentProperty', nodeId: '0:5', field: 'TEXT', propertyId: 'prop:0000000000000001' },
  get('0:5'),
  { op: 'undoAction' },
  get('0:5'),
  { op: 'undoAction' },
  get('0:4'),
  { op: 'redoAction' },
  get('0:4'),
  { op: 'editorExposeComponentProperty', nodeId: '0:5', field: 'TEXT', name: 'Second' },
  get('0:3'),
  get('0:5')
)

// Create slot around layers of a component that are no slot frame: they are wrapped in a new auto
// layout frame named Slot first (slots/authoring.ts:89-:103, auto-layout-wrap.ts:50).
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  rect('0:3', 10, 10),
  rect('0:3', 40, 12),
  rect('0:3', 10, 60),
  select('0:3'),
  { op: 'editorCreateComponent' },
  select('0:4', '0:5'),
  { op: 'editorCreateSlot' },
  { op: 'editorGetChildren', id: '0:3' },
  get('0:3'),
  get('0:7'),
  get('0:4'),
  { op: 'undoAction' },
  { op: 'editorGetChildren', id: '0:3' },
  get('0:3'),
  get('0:4'),
  { op: 'redoAction' },
  { op: 'editorGetChildren', id: '0:3' },
  get('0:7'),
  select('0:6'),
  { op: 'editorCreateSlot' },
  get('0:8'),
  select('0:6', '0:7'),
  { op: 'editorCreateSlot' }
)

// --- Lane FU1: `resolvePlayState` (play/states.ts:104): the root's page context with the
// instance in the state the path names, laid out again; the document is untouched.
hand(
  frame(P, 0, 0, 400, 300, { name: 'Screen' }),
  frame(P, 0, 0, 100, 60, { name: 'State=Default' }),
  frame(P, 200, 0, 100, 60, { name: 'State=Active' }),
  select('0:4'),
  { op: 'editorCreateComponent' },
  select('0:5'),
  { op: 'editorCreateComponent' },
  select('0:4', '0:5'),
  { op: 'editorCreateComponentSet' },
  { op: 'editorCreateInstance', componentId: '0:4', parentId: '0:3', x: 10, y: 10 },
  { op: 'renameNode', id: '0:7', name: 'Card' },
  {
    op: 'resolvePlayState',
    rootId: '0:3',
    states: {
      Card: { variants: { State: 'Active' } },
      Missing: { variants: { State: 'Default' } },
      Other: { variants: { State: 'Active' }, prefer: { State: 'Default' } }
    }
  },
  { op: 'resolvePlayState', rootId: '0:3', states: {} },
  { op: 'editorGetNode', id: '0:7' },
  { op: 'editorGetChildren', id: '0:3' },
  ...END
)

// The document node's own edits: an undo keeps its live comments and the `pluginData` mark that
// follows them (`restoreLayer`'s root case, document-change.ts:127).
hand(
  {
    op: 'updateNode',
    id: '0:1',
    changes: {
      pluginData: [{ pluginID: 'pairdraw', key: 'comments', value: '{"threads":[]}' }]
    }
  },
  get('0:1'),
  {
    op: 'updateNode',
    id: '0:1',
    changes: {
      pluginData: [{ pluginID: 'pairdraw', key: 'comments', value: '{"threads":[{"id":"t1"}]}' }]
    }
  },
  get('0:1'),
  { op: 'undoAction' },
  get('0:1'),
  { op: 'redoAction' },
  get('0:1'),
  { op: 'updateNode', id: '0:1', changes: { name: 'Doc' } },
  { op: 'undoAction' },
  get('0:1'),
  { op: 'redoAction' },
  get('0:1'),
  {
    op: 'updateNode',
    id: '0:1',
    changes: {
      source: {
        format: null,
        id: null,
        orderKey: null,
        editedFields: ['pluginData'],
        fig: { rawNodeFields: {} }
      }
    }
  },
  { op: 'updateNode', id: '0:1', changes: { name: 'Again' } },
  { op: 'undoAction' },
  get('0:1'),
  { op: 'redoAction' },
  get('0:1')
)

// --- Lane EFU: focus (`components/focus.ts`) ----------------------------------------------------
// focusComponent: a component on the current page, centred at the current zoom; a non-component
// and a missing id leave the editor as it was. The page switch is async in the editor, so a
// component on another page is not recorded.
hand(
  frame(P, 100, 50, 200, 100),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'setViewport', panX: 10, panY: 20, zoom: 2 },
  { op: 'editorFocusComponent', id: '0:3' },
  { op: 'editorFocusComponent', id: '0:4' },
  { op: 'editorFocusComponent', id: 'missing' },
  { op: 'editorFocusComponent' }
)
// Without an editor the operation fails before its arguments are read.
HAND.push([{ op: 'editorFocusComponent', id: 5 }])
// goToMainComponent: the selected instance follows its main component; nothing selected does
// nothing, and an instance whose main is gone has nowhere to go.
hand(
  frame(P, 40, 30, 100, 40),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3', x: 240, y: 150 },
  select('0:4'),
  { op: 'setViewport', panX: 0, panY: 0, zoom: 1 },
  { op: 'editorGoToMainComponent' },
  { op: 'select', ids: [] },
  { op: 'editorGoToMainComponent' }
)

// --- Lane U9L2: public entry points the libraries service calls ---------------------------------
const BEFORE_EXTRA = HAND.length
// findVariantByValues (variants/model.ts:99): matching values, no values, no match, missing set.
hand(
  node('COMPONENT_SET', P, { name: 'Button' }),
  node('COMPONENT', '0:3', { name: 'Size=Small', y: 0, componentPropertyValues: { Size: 'Small' } }),
  node('COMPONENT', '0:3', { name: 'Size=Large', y: 50, componentPropertyValues: { Size: 'Large' } }),
  upd('0:3', {
    componentPropertyDefinitions: [
      {
        id: 'v1',
        name: 'Size',
        type: 'VARIANT',
        defaultValue: 'Small',
        variantOptions: ['Small', 'Large']
      }
    ]
  }),
  { op: 'editorFindVariantByValues', setId: '0:3', values: { Size: 'Large' } },
  { op: 'editorFindVariantByValues', setId: '0:3', values: { Size: 'Small' } },
  { op: 'editorFindVariantByValues', setId: '0:3', values: {} },
  { op: 'editorFindVariantByValues', setId: '0:3', values: { Size: 'Nope' } },
  { op: 'editorFindVariantByValues', setId: 'missing', values: { Size: 'Small' } }
)
hand({ op: 'editorFindVariantByValues', setId: '0:3', values: 5 })
hand({ op: 'editorFindVariantByValues', setId: '0:3', values: { Size: 2 } })
HAND.push([{ op: 'editorFindVariantByValues', setId: '0:3', values: {} }])
// reapplyInstanceComponentProperties (properties.ts:60): restores the assigned text; a
// non-instance and a missing id do nothing.
hand(
  frame(P, 0, 0, 200, 100, { name: 'Card' }),
  text('0:3', 1, 60, 'hi', { componentPropertyReferences: [{ propertyId: 'p1', field: 'TEXT' }] }),
  upd('0:3', { componentPropertyDefinitions: [{ id: 'p1', name: 'Label', type: 'TEXT', defaultValue: 'hi' }] }),
  select('0:3'),
  { op: 'editorCreateComponent' },
  { op: 'editorCreateInstance', componentId: '0:3' },
  { op: 'editorSetInstanceComponentProperty', instanceId: '0:5', propertyId: 'p1', value: 'hello' },
  get('0:6'),
  upd('0:6', { text: 'broken' }),
  get('0:6'),
  { op: 'editorReapplyInstanceComponentProperties', id: '0:5' },
  get('0:6'),
  { op: 'editorReapplyInstanceComponentProperties', id: '0:6' },
  { op: 'editorReapplyInstanceComponentProperties', id: 'missing' }
)
// enabledLibraries typed read/write and pushUndoEntry (undo.ts:297).
hand(
  rect(P, 1, 1, { name: 'Box' }),
  { op: 'editorEnabledLibraryBindings' },
  { op: 'editorSetEnabledLibrary', libraryId: 'lib-a', revisionId: 'r1', enabled: true },
  { op: 'editorSetEnabledLibrary', libraryId: 'lib-b', revisionId: 'r2', enabled: false },
  { op: 'editorEnabledLibraryBindings' },
  { op: 'editorEnabledLibrary', libraryId: 'lib-a' },
  { op: 'editorEnabledLibrary', libraryId: 'missing' },
  { op: 'editorSetEnabledLibrary', libraryId: 'lib-a', revisionId: 'r2', enabled: false },
  { op: 'editorEnabledLibrary', libraryId: 'lib-a' },
  { op: 'editorDeleteEnabledLibrary', libraryId: 'lib-a' },
  { op: 'editorEnabledLibraryBindings' },
  { op: 'editorDeleteEnabledLibrary', libraryId: 'missing' },
  { op: 'editorPushUndoEntry', id: '0:3', label: 'Move library', x: 42 },
  get('0:3'),
  { op: 'editorState' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'editorState' },
  { op: 'redoAction' },
  get('0:3'),
  { op: 'editorState' },
  { op: 'editorPushUndoEntry', id: 'missing', label: 'Missing', x: 1 },
  { op: 'editorSetEnabledLibrary', libraryId: 'lib-c', revisionId: 'r3', enabled: 'yes' }
)

// --- Lane CE2: editorCreateVariations reports a missing editor before reading its fields -------
// `e4.ts:408` takes `editorOf(run.graph).editor` before `text(op, 'nodeId')`, `optionalNum` and
// `textList`, so a script without an editor reports `InvalidOp: no editor` even when the fields
// are malformed.
HAND.push([{ op: 'editorCreateVariations', nodeId: 5, count: 1, labels: [] }])
HAND.push([{ op: 'editorCreateVariations', nodeId: '0:3', count: 'x', labels: 'y' }])

// A limit of a slot is cleared again: `null` in a script is the `undefined` TS takes for it.
hand(
  ...SLOT_DOC,
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: SLOT, patch: { slotSettings: { maxChildren: 3, minChildren: 1 } } },
  get('0:3'),
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: SLOT, patch: { slotSettings: { maxChildren: null } } },
  get('0:3'),
  { op: 'editorUpdateSlot', ownerId: '0:3', propertyId: SLOT, patch: { slotSettings: { minChildren: null, stretchChildOnInsert: true } } },
  get('0:3'),
  { op: 'undoAction' },
  { op: 'undoAction' },
  get('0:3'),
  { op: 'redoAction' },
  get('0:3')
)

// These two read their values before they look for the editor.
HAND.push([{ op: 'editorFindVariantByValues', setId: '0:3' }])
HAND.push([{ op: 'editorDeleteEnabledLibrary' }])

const EXTRA = HAND.splice(BEFORE_EXTRA)
const lines = [...HAND, ...generated(SEED), ...EXTRA].map((ops) =>
  JSON.stringify({ fn: 'runEditorE4Script', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
