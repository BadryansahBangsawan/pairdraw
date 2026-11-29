import { guidToString, stringToGuid } from '@pairdraw/kiwi/fig/guid'
import type {
  Annotation,
  AnnotationCategory,
  AnnotationCategoryColor,
  AnnotationMeasurement,
  AnnotationPropertyName
} from '@pairdraw/scene-graph'
import type { Color, GUID } from '@pairdraw/scene-graph/primitives'

/** Figma's annotation property names and the archive's enum names. */
const PROPERTY_TO_KIWI: Record<AnnotationPropertyName, string> = {
  fills: 'FILL',
  strokes: 'STROKE',
  width: 'WIDTH',
  height: 'HEIGHT',
  minWidth: 'MIN_WIDTH',
  minHeight: 'MIN_HEIGHT',
  maxWidth: 'MAX_WIDTH',
  maxHeight: 'MAX_HEIGHT',
  strokeWeight: 'STROKE_WIDTH',
  cornerRadius: 'CORNER_RADIUS',
  effects: 'EFFECT',
  textStyleId: 'TEXT_STYLE',
  textAlignHorizontal: 'TEXT_ALIGN_HORIZONTAL',
  fontFamily: 'FONT_FAMILY',
  fontSize: 'FONT_SIZE',
  fontWeight: 'FONT_WEIGHT',
  lineHeight: 'LINE_HEIGHT',
  letterSpacing: 'LETTER_SPACING',
  itemSpacing: 'STACK_SPACING',
  padding: 'STACK_PADDING',
  layoutMode: 'STACK_MODE',
  alignItems: 'STACK_ALIGNMENT',
  opacity: 'OPACITY',
  mainComponent: 'COMPONENT',
  fontStyle: 'FONT_STYLE',
  gridRowGap: 'GRID_ROW_GAP',
  gridColumnGap: 'GRID_COLUMN_GAP',
  gridRowCount: 'GRID_ROW_COUNT',
  gridColumnCount: 'GRID_COLUMN_COUNT',
  gridRowAnchorIndex: 'GRID_ROW_ANCHOR_INDEX',
  gridColumnAnchorIndex: 'GRID_COLUMN_ANCHOR_INDEX',
  gridRowSpan: 'GRID_ROW_SPAN',
  gridColumnSpan: 'GRID_COLUMN_SPAN'
}
const PROPERTY_FROM_KIWI = new Map(
  Object.entries(PROPERTY_TO_KIWI).map(([name, kiwi]) => [kiwi, name as AnnotationPropertyName])
)

/** Preset category labels, as Figma's English UI names them. */
const PRESET_LABELS: Record<string, string> = {
  ACCESSIBILITY: 'Accessibility',
  BEHAVIOR: 'Behavior',
  CONTENT: 'Content',
  DEVELOPMENT: 'Development',
  INTERACTION: 'Interaction'
}
/** Preset category colours as Figma's UI shows them; the archive stores no colour for presets. */
const PRESET_COLORS: Record<string, AnnotationCategoryColor> = {
  ACCESSIBILITY: 'teal',
  BEHAVIOR: 'orange',
  CONTENT: 'green',
  DEVELOPMENT: 'blue',
  INTERACTION: 'violet'
}
const COLOR_FROM_KIWI: Record<string, AnnotationCategoryColor> = {
  YELLOW: 'yellow',
  ORANGE: 'orange',
  RED: 'red',
  PINK: 'pink',
  VIOLET: 'violet',
  BLUE: 'blue',
  TEAL: 'teal',
  GREEN: 'green'
}
const COLOR_TO_KIWI = Object.fromEntries(
  Object.entries(COLOR_FROM_KIWI).map(([kiwi, color]) => [color, kiwi])
)

export interface KiwiAnnotation {
  label?: string
  labelV2?: string
  properties?: { type?: string }[]
  categoryId?: GUID
}

/**
 * Reads one annotation: `label` is the saved text and `labelV2` the rich form when the file has
 * one, so a file that only carries `label` reads as markdown equal to its text.
 */
export function annotationFromChange(change: KiwiAnnotation): Annotation {
  const label = change.label ?? ''
  const markdown = change.labelV2 ?? ''
  return {
    label: label || markdown,
    labelMarkdown: markdown || label,
    properties: (change.properties ?? [])
      .map((property) => (property.type ? PROPERTY_FROM_KIWI.get(property.type) : undefined))
      .filter((name): name is AnnotationPropertyName => name !== undefined),
    categoryId: change.categoryId ? guidToString(change.categoryId) : null
  }
}

export function annotationToChange(annotation: Annotation): KiwiAnnotation {
  const label = annotation.label || annotation.labelMarkdown
  const markdown = annotation.labelMarkdown || annotation.label
  const change: KiwiAnnotation = {
    label,
    properties: annotation.properties.map((type) => ({ type: PROPERTY_TO_KIWI[type] }))
  }
  if (markdown !== label) change.labelV2 = markdown
  if (annotation.categoryId) change.categoryId = stringToGuid(annotation.categoryId)
  return change
}

export interface KiwiMeasurement {
  id?: GUID
  fromNode?: GUID
  toNode?: GUID
  fromNodeSide?: string
  toSameSide?: boolean
  innerOffsetRelative?: number
  outerOffsetFixed?: number
  freeText?: string
}

export function measurementFromChange(change: KiwiMeasurement): AnnotationMeasurement {
  return {
    id: change.id ? guidToString(change.id) : '',
    fromNodeId: change.fromNode ? guidToString(change.fromNode) : '',
    toNodeId: change.toNode ? guidToString(change.toNode) : '',
    fromNodeSide: (change.fromNodeSide ?? 'TOP') as AnnotationMeasurement['fromNodeSide'],
    toSameSide: change.toSameSide === true,
    innerOffsetRelative: change.innerOffsetRelative ?? 0,
    outerOffsetFixed: change.outerOffsetFixed ?? 0,
    freeText: change.freeText ?? ''
  }
}

export function measurementToChange(
  measurement: AnnotationMeasurement,
  guidFor: (nodeId: string) => GUID
): KiwiMeasurement {
  return {
    id: guidFor(measurement.id),
    fromNode: guidFor(measurement.fromNodeId),
    toNode: guidFor(measurement.toNodeId),
    fromNodeSide: measurement.fromNodeSide,
    toSameSide: measurement.toSameSide,
    innerOffsetRelative: measurement.innerOffsetRelative,
    outerOffsetFixed: measurement.outerOffsetFixed,
    freeText: measurement.freeText
  }
}

export interface KiwiCategory {
  id?: GUID
  preset?: string
  custom?: {
    color?: string
    label?: string
    customColor?: Color
  }
}

export interface KiwiAnnotationCategories {
  version?: number
  items?: KiwiCategory[]
}

export function categoryFromChange(change: KiwiCategory): AnnotationCategory {
  const preset = change.preset && change.preset !== 'NONE' ? change.preset : null
  const custom = change.custom
  return {
    id: change.id ? guidToString(change.id) : '',
    label: preset ? (PRESET_LABELS[preset] ?? preset) : (custom?.label ?? ''),
    color: preset
      ? (PRESET_COLORS[preset] ?? 'yellow')
      : (COLOR_FROM_KIWI[custom?.color ?? ''] ?? 'yellow'),
    isPreset: preset !== null,
    customColor: custom?.customColor
      ? {
          r: custom.customColor.r,
          g: custom.customColor.g,
          b: custom.customColor.b,
          a: custom.customColor.a ?? 1
        }
      : null
  }
}

export function categoryToChange(category: AnnotationCategory): KiwiCategory {
  const change: KiwiCategory = {
    id: stringToGuid(category.id),
    preset: category.isPreset ? presetName(category.label) : 'NONE'
  }
  if (!category.isPreset) {
    const custom: NonNullable<KiwiCategory['custom']> = {
      color: COLOR_TO_KIWI[category.color],
      label: category.label
    }
    if (category.customColor) custom.customColor = category.customColor
    change.custom = custom
  }
  return change
}

function presetName(label: string): string {
  const found = Object.entries(PRESET_LABELS).find(([, name]) => name === label)
  return found?.[0] ?? 'NONE'
}
