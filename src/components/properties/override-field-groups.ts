import { AUTO_LAYOUT_FIELDS } from '@pairdraw/scene-graph/fields'
import { SIZE_FIELDS } from '@pairdraw/scene-graph/fields'
import { INSTANCE_OVERRIDE_FIELDS } from '@pairdraw/scene-graph/instances'

/** The names an instance can record, as the file's own table says. */
const recordable = new Set<string>(INSTANCE_OVERRIDE_FIELDS)
const onlyRecorded = (fields: readonly string[]): readonly string[] =>
  fields.filter((field) => recordable.has(field))

/**
 * The override-state fields each property row's controls write. A row and its marker read the
 * same list, so a marker cannot claim a field the row does not edit, and the reset clears exactly
 * what the row changed. Keep every name one the instance override state can record.
 */
export const FILL_OVERRIDE_FIELDS = onlyRecorded(['fills', 'fillStyleId'])
export const STROKE_OVERRIDE_FIELDS = onlyRecorded([
  'strokes',
  'strokeWeight',
  'strokeAlign',
  'strokeJoin',
  'strokeMiterLimit',
  'dashPattern',
  'strokeStyleId'
])
export const EFFECT_OVERRIDE_FIELDS = onlyRecorded(['effects', 'effectStyleId'])
export const TEXT_OVERRIDE_FIELDS = onlyRecorded([
  'text',
  'fontFamily',
  'fontSize',
  'fontWeight',
  'lineHeight',
  'letterSpacing',
  'italic',
  'textAlignHorizontal',
  'textAlignVertical',
  'textCase',
  'textDecoration',
  'fontVariations',
  'fontFeatures',
  'textAutoResize',
  'textTruncation',
  'maxLines',
  'leadingTrim',
  'listSpacing',
  'hangingList',
  'textDirection',
  'styleRuns',
  'textParagraphs',
  'textStyleId'
])
/** A layer in an instance keeps no size limit of its own (the file holds one for the component). */
export const SIZE_OVERRIDE_FIELDS = onlyRecorded([...SIZE_FIELDS])
export const CORNER_OVERRIDE_FIELDS = onlyRecorded([
  'cornerRadius',
  'topLeftRadius',
  'topRightRadius',
  'bottomLeftRadius',
  'bottomRightRadius',
  'cornerSmoothing'
])
export const AUTO_LAYOUT_OVERRIDE_FIELDS = onlyRecorded([
  ...AUTO_LAYOUT_FIELDS,
  'itemReverseZIndex',
  'layoutAlignSelf',
  'layoutGrow',
  'counterAxisAlignContent'
])
export const GRID_OVERRIDE_FIELDS = onlyRecorded(['layoutGrids', 'gridStyleId'])
/** Only what a control edits today; overflow and scroll behaviour are whole-layer reset only. */
export const CLIP_OVERRIDE_FIELDS = onlyRecorded(['clipsContent'])
export const APPEARANCE_OVERRIDE_FIELDS = onlyRecorded(['visible'])
export const OPACITY_OVERRIDE_FIELDS = onlyRecorded(['opacity', 'blendMode'])
