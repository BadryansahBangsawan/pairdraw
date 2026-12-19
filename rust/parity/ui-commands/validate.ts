/**
 * Input-shape validation for the ui-commands parity driver. Script arguments are JSON text; the
 * held-out check perturbs inner values of recorded scripts to other JSON types, and the TS side
 * must answer with one predictable error class for a wrong shape (the Rust port checks the same
 * shape). Every rule here mirrors a check in `rust/ui-commands-rs/src/port.rs`.
 */

type Rec = Record<string, unknown>

function bad(message: string): never {
  throw new TypeError(`invalid script: ${message}`)
}

function isRec(value: unknown): value is Rec {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function reqStr(obj: Rec, key: string): void {
  if (typeof obj[key] !== 'string') bad(`${key} must be a string`)
}

function optStr(obj: Rec, key: string): void {
  if (key in obj && typeof obj[key] !== 'string') bad(`${key} must be a string`)
}

function optNullableStr(obj: Rec, key: string): void {
  if (key in obj && obj[key] !== null && typeof obj[key] !== 'string') bad(`${key} must be a string or null`)
}

function reqNullableStr(obj: Rec, key: string): void {
  if (!(key in obj) || (obj[key] !== null && typeof obj[key] !== 'string')) bad(`${key} must be a string or null`)
}

function optBool(obj: Rec, key: string): void {
  if (key in obj && typeof obj[key] !== 'boolean') bad(`${key} must be a boolean`)
}

function optNumber(obj: Rec, key: string): void {
  if (key in obj && typeof obj[key] !== 'number') bad(`${key} must be a number`)
}

function optCount(obj: Rec, key: string): void {
  if (key in obj && !(typeof obj[key] === 'number' && Number.isInteger(obj[key]) && (obj[key] as number) >= 0)) {
    bad(`${key} must be a non-negative integer`)
  }
}

function optNullableBool(obj: Rec, key: string): void {
  if (key in obj && obj[key] !== null && typeof obj[key] !== 'boolean') bad(`${key} must be a boolean or null`)
}

function reqNumberObj(obj: Rec, key: string, fields: string[]): void {
  if (!(key in obj)) return
  const value = obj[key]
  if (!isRec(value)) bad(`${key} must be an object`)
  for (const field of fields) {
    if (typeof value[field] !== 'number') bad(`${key}.${field} must be a number`)
  }
}

function strArray(value: unknown, name: string): void {
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'string')) {
    bad(`${name} must be a string array`)
  }
}

function validateCanvasView(obj: Rec): void {
  if (!isRec(obj.canvasView)) bad('canvasView must be an object')
  reqStr(obj.canvasView, 'id')
  optNumber(obj.canvasView, 'revision')
}

function validateStatePatch(obj: Rec): void {
  for (const key of [
    'hasWritableSource',
    'cloudBinding',
    'canStartShaderMode',
    'canAutoArrangeNodes',
    'profilerHudVisible',
    'commentsShowOnCanvas',
    'layersPanelOpen',
    'designPanelOpen',
    'showRulers',
    'showRemoteCursors',
    'autosaveEnabled',
    'showUI',
    'numberFieldFocused',
    'inputFocused',
    'showsDocument'
  ]) {
    optBool(obj, key)
  }
  for (const key of [
    'textLinkTargets',
    'replaceableInstanceLayers',
    'visiblePaneCount',
    'maxVisiblePanes'
  ]) {
    optCount(obj, key)
  }
  for (const key of ['theme', 'locale', 'documentKind', 'activeTool']) optStr(obj, key)
  for (const key of ['focus', 'overlay', 'origin']) optStr(obj, key)
  optNullableStr(obj, 'editingTextId')
  for (const key of ['showAnnotations', 'showPixelGrid', 'showLayoutGrids']) optNullableBool(obj, key)
  if ('canvasView' in obj) validateCanvasView(obj)
  if ('hostRestrictions' in obj && !isRec(obj.hostRestrictions)) bad('hostRestrictions must be an object')
  if ('selectedIds' in obj) strArray(obj.selectedIds, 'selectedIds')
  if ('availableLocales' in obj) strArray(obj.availableLocales, 'availableLocales')
  if ('selectedNodes' in obj) {
    if (!Array.isArray(obj.selectedNodes)) bad('selectedNodes must be an array')
    for (const node of obj.selectedNodes) {
      if (!isRec(node)) bad('selectedNodes entries must be objects')
      reqStr(node, 'type')
    }
  }
  if ('nodes' in obj) {
    if (!isRec(obj.nodes)) bad('nodes must be an object')
    for (const node of Object.values(obj.nodes)) {
      if (!isRec(node)) bad('nodes entries must be objects')
      optStr(node, 'layoutMode')
    }
  }
  if ('otherPages' in obj) {
    if (!Array.isArray(obj.otherPages)) bad('otherPages must be an array')
    for (const page of obj.otherPages) {
      if (!isRec(page)) bad('otherPages entries must be objects')
      reqStr(page, 'id')
      reqStr(page, 'name')
    }
  }
  if ('localeLabels' in obj) {
    if (!isRec(obj.localeLabels)) bad('localeLabels must be an object')
    for (const label of Object.values(obj.localeLabels)) {
      if (typeof label !== 'string') bad('localeLabels values must be strings')
    }
  }
  if ('commandEnabled' in obj) {
    if (!isRec(obj.commandEnabled)) bad('commandEnabled must be an object')
    for (const enabled of Object.values(obj.commandEnabled)) {
      if (typeof enabled !== 'boolean') bad('commandEnabled values must be booleans')
    }
  }
  if ('snappingPreferences' in obj) {
    const snapping = obj.snappingPreferences
    if (!isRec(snapping)) bad('snappingPreferences must be an object')
    for (const field of ['geometry', 'objects', 'pixelGrid']) {
      if (typeof snapping[field] !== 'boolean') bad(`snappingPreferences.${field} must be a boolean`)
    }
  }
  reqNumberObj(obj, 'viewportCenter', ['x', 'y'])
  reqNumberObj(obj, 'nudge', ['small', 'large'])
  optNumber(obj, 'zoom')
  optNumber(obj, 'panX')
  optNumber(obj, 'panY')
}

function validateFieldEdits(obj: Rec): void {
  validateStatePatch(obj)
}

function validateGroup(value: unknown): void {
  if (!isRec(value)) bad('group must be an object')
  reqStr(value, 'label')
  if (!Array.isArray(value.items)) bad('group.items must be an array')
  validateEntries(value.items)
}

function validateEntries(entries: unknown): void {
  if (!Array.isArray(entries)) bad('entries must be an array')
  for (const entry of entries) {
    if (!isRec(entry)) bad('entry must be an object')
    if ('type' in entry && typeof entry.type !== 'string') bad('entry.type must be a string')
    if ('id' in entry) optStr(entry, 'id')
    if ('label' in entry) optStr(entry, 'label')
    if ('shortcut' in entry) optStr(entry, 'shortcut')
    if ('command' in entry) optStr(entry, 'command')
    if ('sub' in entry) validateEntries(entry.sub)
  }
}

export function validateAppMenuShortcuts(obj: Rec): void {
  if ('groups' in obj) {
    if (!Array.isArray(obj.groups)) bad('groups must be an array')
    for (const group of obj.groups) validateGroup(group)
  }
}

export function validateAppMenuShortcut(obj: Rec): void {
  reqStr(obj, 'id')
}

export function validatePlatformShortcut(obj: Rec): void {
  if ('id' in obj) optStr(obj, 'id')
  if ('userAgent' in obj) reqStr(obj, 'userAgent')
  if ('entry' in obj) {
    const entry = obj.entry
    if (!isRec(entry)) bad('entry must be an object')
    if ('shortcut' in entry) optStr(entry, 'shortcut')
    if ('shortcutMac' in entry) optStr(entry, 'shortcutMac')
  }
}

export function validateShortcutNull(obj: Rec): void {
  reqNullableStr(obj, 'shortcut')
}

export function validateFormatShortcut(obj: Rec): void {
  reqNullableStr(obj, 'shortcut')
  if ('platform' in obj && obj.platform !== null) {
    if (typeof obj.platform !== 'string') bad('platform must be a string')
    if (!['mac', 'windows', 'linux'].includes(obj.platform)) bad('unknown platform')
  }
  optStr(obj, 'userAgent')
}

export function validateIdScript(obj: Rec): void {
  reqStr(obj, 'id')
  optStr(obj, 'userAgent')
}

export function validateReservedScript(obj: Rec): void {
  reqStr(obj, 'key')
  reqStr(obj, 'code')
  for (const key of ['metaKey', 'ctrlKey', 'altKey', 'shiftKey']) optBool(obj, key)
}

export function validateNudgeDistance(obj: Rec): void {
  if ('large' in obj && typeof obj.large !== 'boolean') bad('large must be a boolean')
  reqNumberObj(obj, 'nudge', ['small', 'large'])
}

export function validateNudgeForKey(obj: Rec): void {
  const state = obj.state
  if (!isRec(state)) bad('state must be an object')
  reqStr(state, 'documentKind')
  validateCanvasView(state)
  if (!isRec(state.hostRestrictions)) bad('hostRestrictions must be an object')
  if ('selectedIds' in state) strArray(state.selectedIds, 'selectedIds')
  optNullableStr(state, 'editingTextId')
  const event = obj.event
  if (!isRec(event)) bad('event must be an object')
  reqStr(event, 'code')
  for (const key of ['shiftKey', 'metaKey', 'ctrlKey', 'altKey']) optBool(event, key)
  reqNumberObj(obj, 'nudge', ['small', 'large'])
}

export function validateToolAfterZoom(obj: Rec): void {
  reqNullableStr(obj, 'toolBefore')
  reqStr(obj, 'activeTool')
  if (typeof obj.heldMs !== 'number') bad('heldMs must be a number')
  if (typeof obj.zoomed !== 'boolean') bad('zoomed must be a boolean')
}

export function validateRunNodeEditKey(obj: Rec): void {
  const state = obj.state
  if (!isRec(state)) bad('state must be an object')
  reqStr(state, 'documentKind')
  validateCanvasView(state)
  if (!isRec(state.hostRestrictions)) bad('hostRestrictions must be an object')
  optNullableStr(state, 'editingTextId')
  for (const key of ['numberFieldFocused', 'cutTool', 'nodeEdit']) optBool(state, key)
  if ('selectedIds' in state) strArray(state.selectedIds, 'selectedIds')
  const event = obj.event
  if (!isRec(event)) bad('event must be an object')
  optStr(event, 'key')
  reqStr(event, 'code')
  for (const key of ['metaKey', 'ctrlKey', 'altKey', 'shiftKey', 'repeat']) optBool(event, key)
  optBool(obj, 'onCanvas')
  reqNumberObj(obj, 'nudge', ['small', 'large'])
}

function checkKeys(obj: Rec, allowed: string[], name: string): void {
  for (const key of Object.keys(obj)) {
    if (!allowed.includes(key)) bad(`${name} has an unknown key: ${key}`)
  }
}

function validateSections(value: unknown): void {
  if (!Array.isArray(value)) bad('sections must be an array')
  for (const section of value) {
    if (!isRec(section)) bad('section must be an object')
    checkKeys(section, ['id', 'label', 'entries'], 'section')
    reqStr(section, 'id')
    reqStr(section, 'label')
    if (!Array.isArray(section.entries)) bad('section.entries must be an array')
    for (const entry of section.entries) {
      if (!isRec(entry)) bad('section entry must be an object')
      checkKeys(entry, ['id', 'label', 'shortcut', 'gesture'], 'section entry')
      reqStr(entry, 'id')
      reqStr(entry, 'label')
      reqStr(entry, 'shortcut')
      optStr(entry, 'gesture')
    }
  }
}

export function validateShortcutSheet(obj: Rec): void {
  const op = obj.op
  if (op === 'constants') return
  if (op === 'menuEntries') {
    if (!('entries' in obj)) return
    validateSheetMenuEntries(obj.entries)
    return
  }
  if (op === 'sections') {
    if ('sections' in obj) validateSections(obj.sections)
    return
  }
  if (op === 'keyGroups') {
    reqStr(obj, 'shortcut')
    return
  }
  if (op === 'filter') {
    if ('sections' in obj) validateSections(obj.sections)
    reqStr(obj, 'query')
  }
}

function validateSheetMenuEntries(entries: unknown): void {
  if (!Array.isArray(entries)) bad('entries must be an array')
  for (const entry of entries) {
    if (!isRec(entry)) bad('entry must be an object')
    checkKeys(entry, ['menuId', 'id', 'label', 'shortcut', 'separator', 'sub'], 'menu entry')
    for (const key of ['menuId', 'id', 'label', 'shortcut']) {
      if (key in entry) optStr(entry, key)
    }
    optBool(entry, 'separator')
    if (entry.separator !== true && typeof entry.label !== 'string') {
      bad('menu entry label must be a string')
    }
    if ('sub' in entry) validateSheetMenuEntries(entry.sub)
  }
}

export function validateMenuState(obj: Rec): void {
  reqStr(obj, 'op')
  optStr(obj, 'userAgent')
  if ('state' in obj) {
    if (!isRec(obj.state)) bad('state must be an object')
    validateStatePatch(obj.state)
  }
}

export function validateResolveKey(obj: Rec): void {
  if ('platform' in obj) {
    if (typeof obj.platform !== 'string') bad('platform must be a string')
    if (!['mac', 'other'].includes(obj.platform)) bad('unknown platform')
  }
  optStr(obj, 'userAgent')
  if (!Array.isArray(obj.events)) bad('events must be an array')
  for (const event of obj.events) {
    if (!isRec(event)) bad('event must be an object')
    optStr(event, 'type')
    optStr(event, 'key')
    optStr(event, 'code')
    for (const key of ['meta', 'ctrl', 'alt', 'shift', 'repeat']) optBool(event, key)
    optNumber(event, 'button')
    if ('setup' in event) {
      if (!isRec(event.setup)) bad('setup must be an object')
      validateFieldEdits(event.setup)
    }
  }
}
