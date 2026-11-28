import * as v from 'valibot'

import type { DocumentColorSpace } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'

import type { FigmaAPI, FigmaNodeProxy } from '#core/figma-api'
import type { FigmaFontName, FigmaFontNameInput } from '#core/figma-api/fonts/names'
import type { FigmaVariationSettings } from '#core/figma-api/fonts/variations'
import { PairdrawAPI } from '#core/pairdraw-api'
import { normalizeLinkURL } from '#core/text/hyperlink'
import { collectNodeFontFaces } from '#core/text/requirements/collect'
import {
  parseOptionalToolColor,
  toolNumber,
  nodeIdInputSchema,
  defineTool,
  nodeNotFound,
  toolFailure
} from '#core/tools/schema'
import { textRangeError } from '#core/tools/text-range'

/**
 * A link a text tool sets, as the editor's link field takes it: a web or mail address, with
 * `https:` or `mailto:` added when typed without a scheme. Null or blank removes the link.
 */
const hyperlinkInputSchema = v.optional(
  v.pipe(
    v.nullable(v.string()),
    v.description(
      'Link the text opens: an http(s) or mailto address ("example.com" becomes https://example.com, "hi@example.com" becomes mailto:). null or "" removes the link. Links are not underlined automatically; set text_decoration for that.'
    )
  )
)

/**
 * A scheme at the start of a typed link, even with a digit after its colon (`tel:123`), unless it
 * reads as a host and port (`localhost:3000`, `example.com:8080`), which gets `https://`.
 */
const TYPED_SCHEME = /^([a-z][a-z\d+.-]*):/i

/** A web address in the form the Figma API's link setter takes: `http(s)://host…`. */
const WEB_URL = /^https?:\/\/[^\s/?#]+\S*$/

/** Whether a typed link names a scheme other than the http, https, and mailto links take. */
function hasForeignScheme(typed: string): boolean {
  const scheme = TYPED_SCHEME.exec(typed)?.[1]?.toLowerCase()
  if (!scheme || scheme.includes('.') || scheme === 'localhost') return false
  return !['http', 'https', 'mailto'].includes(scheme)
}

/** What setting `hyperlink` asks for: no change, a removal, a URL, or an address it refuses. */
function requestedHyperlink(
  hyperlink: string | null | undefined
): { link: { type: 'URL'; value: string } | null } | { error: string } | null {
  if (hyperlink === undefined) return null
  if (hyperlink === null || hyperlink.trim() === '') return { link: null }
  const url = hasForeignScheme(hyperlink.trim()) ? null : normalizeLinkURL(hyperlink)
  if (!url) {
    return {
      error: `"${hyperlink}" is not a link the editor opens: use an http, https, or mailto address`
    }
  }
  // Figma keeps schemes in lower case and web addresses as `scheme://host`, so a loosely typed
  // `http:example.com` is written as the URL it parses to.
  const lowered = url.replace(TYPED_SCHEME, (scheme) => scheme.toLowerCase())
  const value =
    lowered.startsWith('mailto:') || WEB_URL.test(lowered) ? lowered : new URL(lowered).href
  return { link: { type: 'URL', value } }
}

/** The fonts a text layer uses, which an edit that lays it out again needs loaded. */
export function textFonts(figma: FigmaAPI, id: string): FigmaFontNameInput[] {
  const node = figma.graph.getNode(id)
  return node ? collectNodeFontFaces(node) : []
}

export const setText = defineTool({
  name: 'set_text',

  description: 'Set text content of a text node.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    text: v.pipe(v.string(), v.description('Text content'))
  }),
  fonts: (figma, { id }) => textFonts(figma, id),
  execute: (figma, { id, text }) => {
    const node = figma.getNodeById(id)
    if (!node) return { error: `Node "${id}" not found` }
    node.characters = text
    return { id, text }
  }
})

/** Variable font axes a font tool can set, as Figma's `variationSettings`. */
// An object with a value for every key rather than a record: a record publishes `propertyNames`,
// which OpenAI refuses, and a JSON object's keys are strings anyway.
const variationsInputSchema = v.optional(
  v.pipe(
    v.objectWithRest({}, v.number()),
    v.description(
      'Variable font axis values by OpenType tag (e.g. {"wght": 550, "wdth": 75}); axes left out keep the style\'s values. Without a style, the nearest named style is picked.'
    )
  )
)

/** OpenType features a text tool sets, by tag; tags left out keep their state. */
const fontFeaturesInputSchema = v.optional(
  v.pipe(
    v.objectWithRest({}, v.boolean()),
    v.description(
      'OpenType feature toggles by four-letter tag (e.g. {"TNUM": true, "LIGA": false, "SS02": true}); tags left out keep their state. Only features the font has take effect.'
    )
  )
)

/** Why a feature map cannot apply: a tag is not four letters, or a value is not a boolean. */
function badFeatureEntry(features: Record<string, boolean> | undefined): { error: string } | null {
  for (const [tag, enabled] of Object.entries(features ?? {})) {
    if (tag.length !== 4) return { error: `"${tag}" is not a four-letter OpenType feature tag` }
    if (typeof enabled !== 'boolean') {
      return { error: `Feature "${tag}" needs a boolean value, received ${typeof enabled}` }
    }
  }
  return null
}

/**
 * The font a font tool gives text: what it names, the rest from `current`. Axes without a style
 * leave the style out, for the nearest named style to be picked.
 */
function fontNameInput(
  args: { family?: string; style?: string; variations?: FigmaVariationSettings },
  current: FigmaFontName | null
): FigmaFontNameInput {
  return {
    family: args.family ?? current?.family ?? '',
    style: args.style ?? (args.variations ? undefined : (current?.style ?? 'Regular')),
    variationSettings: args.variations
  }
}

/**
 * The font `set_font` gives the text, or null when it keeps the text's. Text set in several fonts
 * takes the given family or style for all of it, keeping the rest from its first character. Axes
 * without a style are set per range, each range taking its nearest named style, as in Figma.
 */
function requestedFont(
  node: FigmaNodeProxy,
  args: { family?: string; style?: string; variations?: FigmaVariationSettings }
): { whole: FigmaFontName } | { perRange: FigmaFontNameInput } | null {
  if (!args.family && !args.style && !args.variations) return null
  const fontName =
    typeof node.fontName === 'symbol' && node.characters.length > 0
      ? node.getRangeFontName(0, 1)
      : node.fontName
  const current = typeof fontName === 'symbol' ? null : fontName
  const family = args.family ?? current?.family ?? ''
  if (args.variations && !args.style && node.characters.length > 0) {
    return { perRange: { family, variationSettings: args.variations } }
  }
  const style = args.style ?? current?.style ?? 'Regular'
  return { whole: { family, style, variationSettings: args.variations } }
}

export const setFont = defineTool({
  name: 'set_font',

  description: 'Set font properties of a text node.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    family: v.optional(v.pipe(v.string(), v.description('Font family name'))),
    size: v.optional(toolNumber(v.pipe(v.number(), v.minValue(1), v.description('Font size')))),
    style: v.optional(
      v.pipe(v.string(), v.description('Font style (e.g. "Bold", "Regular", "Bold Italic")'))
    ),
    variations: variationsInputSchema
  }),
  // A new font replaces the text's, which then need not be loaded, so a missing font can be
  // replaced; a size or per-range axes lay out the text in its own fonts.
  fonts: (figma, args) => {
    const node = figma.getNodeById(args.id)
    const font = node && requestedFont(node, args)
    if (font && 'whole' in font) return [font.whole]
    return [...(font ? [font.perRange] : []), ...textFonts(figma, args.id)]
  },
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    const badTag = badVariationTag(args.variations)
    if (badTag) return badTag
    const font = requestedFont(node, args)
    try {
      if (font && 'whole' in font) node.fontName = font.whole
      else if (font) node.setRangeFontName(0, node.characters.length, font.perRange)
      // The size comes after the font, so it lays the text out in the font it ends up in.
      if (args.size !== undefined) node.fontSize = args.size
    } catch (error) {
      return toolFailure(error)
    }
    return { id: args.id, fontName: node.fontName, fontSize: node.fontSize }
  }
})

/** The font `set_font_range` gives its range: what it names, the rest from the range's start. */
function rangeFont(
  node: FigmaNodeProxy,
  args: { start: number; family?: string; style?: string; variations?: FigmaVariationSettings }
): FigmaFontNameInput {
  const inText = args.start < node.characters.length
  const current = inText ? node.getRangeFontName(args.start, args.start + 1) : node.fontName
  return fontNameInput(args, typeof current === 'symbol' ? null : current)
}

type RangeEdit = {
  hyperlink: { link: { type: 'URL'; value: string } | null } | null
  color: Color | undefined
}

/** Why a variation setting cannot apply: an axis tag is not four letters. */
function badVariationTag(variations: FigmaVariationSettings | undefined): { error: string } | null {
  const tag = Object.keys(variations ?? {}).find((key) => key.length !== 4)
  return tag === undefined ? null : { error: `"${tag}" is not a four-letter OpenType axis tag` }
}

/** What a range edit sets, or why it cannot run: nothing named, a bad colour, or a bad link. */
function rangeEdit(
  args: {
    family?: string
    size?: number
    style?: string
    variations?: unknown
    font_features?: Record<string, boolean>
    color?: string
    hyperlink?: string | null
  },
  profile: DocumentColorSpace
): RangeEdit | { error: string } {
  if (
    !args.family &&
    !args.size &&
    !args.style &&
    !args.variations &&
    !args.font_features &&
    !args.color &&
    args.hyperlink === undefined
  ) {
    return {
      error:
        'set_font_range needs at least one of family, size, style, variations, font_features, color, or hyperlink'
    }
  }
  const hyperlink = requestedHyperlink(args.hyperlink)
  if (hyperlink && 'error' in hyperlink) return hyperlink
  const color = parseOptionalToolColor(args.color, profile)
  if ('error' in color) return color
  return { hyperlink: hyperlink ?? null, color: color.color }
}

export const setFontRange = defineTool({
  name: 'set_font_range',

  description: 'Set font properties, OpenType features, color, or a link for a text range.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    start: toolNumber(
      v.pipe(
        v.number(),
        v.integer(),
        v.minValue(0),
        v.description('Start character index, in UTF-16 code units')
      )
    ),
    end: toolNumber(
      v.pipe(
        v.number(),
        v.integer(),
        v.minValue(0),
        v.description('End character index, in UTF-16 code units')
      )
    ),
    family: v.optional(v.pipe(v.string(), v.description('Font family name'))),
    size: v.optional(toolNumber(v.pipe(v.number(), v.minValue(1), v.description('Font size')))),
    style: v.optional(v.pipe(v.string(), v.description('Font style'))),
    variations: variationsInputSchema,
    font_features: fontFeaturesInputSchema,
    color: v.optional(v.pipe(v.string(), v.description('Text color (hex)'))),
    hyperlink: hyperlinkInputSchema
  }),
  fonts: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return []
    const font = args.family || args.style || args.variations ? rangeFont(node, args) : null
    // A colour alone is a paint and lays nothing out, so text in a missing font can still take it.
    // Features reshape glyphs, so they need the text's fonts as a size change does.
    const laysOut = font !== null || args.size !== undefined || args.font_features !== undefined
    return [...(font ? [font] : []), ...(laysOut ? textFonts(figma, args.id) : [])]
  },
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    const { start, end } = args
    if (node.type !== 'TEXT') return { error: `Node "${args.id}" is not a TEXT node` }
    const badTag = badVariationTag(args.variations)
    if (badTag) return badTag
    const badFeature = badFeatureEntry(args.font_features)
    if (badFeature) return badFeature
    const edit = rangeEdit(args, figma.graph.documentColorSpace)
    if ('error' in edit) return edit
    const rangeError = textRangeError(node.characters, start, end)
    if (rangeError) return { error: rangeError }
    const { hyperlink, color } = edit
    // The range methods reject an empty range or one past the text, before changing anything.
    try {
      if (args.size) node.setRangeFontSize(start, end, args.size)
      if (args.family || args.style || args.variations) {
        node.setRangeFontName(start, end, rangeFont(node, args))
      }
      if (color) node.setRangeFills(start, end, [{ type: 'SOLID', color }])
      if (hyperlink) node.setRangeHyperlink(start, end, hyperlink.link)
      if (args.font_features) {
        new PairdrawAPI(figma).setRangeFontFeatures(node, start, end, args.font_features)
      }
    } catch (error) {
      return toolFailure(error)
    }
    return {
      id: args.id,
      range: { start, end },
      ...(hyperlink ? { hyperlink: hyperlink.link?.value ?? null } : {})
    }
  }
})

export const setTextRangeStyle = defineTool({
  name: 'set_text_range_style',

  description:
    "Set line height, letter spacing, text case, or decoration for a character range. Indices are UTF-16 code units, as the editor's text ranges are.",

  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    start: toolNumber(
      v.pipe(
        v.number(),
        v.integer(),
        v.minValue(0),
        v.description('Start index, in UTF-16 code units')
      )
    ),
    end: toolNumber(
      v.pipe(
        v.number(),
        v.integer(),
        v.minValue(0),
        v.description('End index, in UTF-16 code units')
      )
    ),
    line_height: v.optional(
      toolNumber(v.pipe(v.number(), v.minValue(0), v.description('Line height in pixels')))
    ),
    letter_spacing: v.optional(
      toolNumber(v.pipe(v.number(), v.description('Letter spacing in pixels')))
    ),
    text_case: v.optional(
      v.pipe(
        v.picklist(['ORIGINAL', 'UPPER', 'LOWER', 'TITLE']),
        v.description('Letter case in the range')
      )
    ),
    text_decoration: v.optional(
      v.pipe(
        v.picklist(['NONE', 'UNDERLINE', 'STRIKETHROUGH']),
        v.description('Decoration in the range')
      )
    )
  }),
  fonts: (figma, { id }) => textFonts(figma, id),
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    if (node.type !== 'TEXT') return { error: `Node "${args.id}" is not a TEXT node` }
    const updated: string[] = []
    if (args.line_height !== undefined) updated.push('lineHeight')
    if (args.letter_spacing !== undefined) updated.push('letterSpacing')
    if (args.text_case !== undefined) updated.push('textCase')
    if (args.text_decoration !== undefined) updated.push('textDecoration')
    if (updated.length === 0) {
      return {
        error:
          'set_text_range_style needs at least one of line_height, letter_spacing, text_case, or text_decoration'
      }
    }
    const rangeError = textRangeError(node.characters, args.start, args.end)
    if (rangeError) return { error: rangeError }
    // The range setters reject a bad range, but the guard above names what went wrong.
    try {
      if (args.line_height !== undefined) {
        node.setRangeLineHeight(args.start, args.end, { unit: 'PIXELS', value: args.line_height })
      }
      if (args.letter_spacing !== undefined) {
        node.setRangeLetterSpacing(args.start, args.end, {
          unit: 'PIXELS',
          value: args.letter_spacing
        })
      }
      if (args.text_case !== undefined) {
        node.setRangeTextCase(args.start, args.end, args.text_case)
      }
      if (args.text_decoration !== undefined) {
        node.setRangeTextDecoration(args.start, args.end, args.text_decoration)
      }
    } catch (error) {
      return toolFailure(error)
    }
    return { id: args.id, range: { start: args.start, end: args.end }, updated }
  }
})

export const setTextResize = defineTool({
  name: 'set_text_resize',

  description: 'Set text auto-resize mode.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: nodeIdInputSchema,
    mode: v.pipe(
      v.picklist(['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE']),
      v.description('Resize mode')
    )
  }),
  fonts: (figma, { id }) => textFonts(figma, id),
  execute: (figma, { id, mode }) => {
    const node = figma.getNodeById(id)
    if (!node) return { error: `Node "${id}" not found` }
    node.textAutoResize = mode
    return { id, textAutoResize: mode }
  }
})

export const setTextProperties = defineTool({
  name: 'set_text_properties',

  description:
    'Set text layout properties: alignment, auto-resize, text case, decoration, truncation, OpenType features, and a link for the whole text.',
  execution: { kind: 'sync', mutation: 'properties' },
  input: v.strictObject({
    id: v.pipe(v.string(), v.description('Text node ID')),
    align_horizontal: v.optional(
      v.pipe(
        v.picklist(['LEFT', 'CENTER', 'RIGHT', 'JUSTIFIED']),
        v.description('Horizontal text alignment')
      )
    ),
    align_vertical: v.optional(
      v.pipe(v.picklist(['TOP', 'CENTER', 'BOTTOM']), v.description('Vertical text alignment'))
    ),
    auto_resize: v.optional(
      v.pipe(
        v.picklist(['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE']),
        v.description('Text auto-resize mode')
      )
    ),
    direction: v.optional(
      v.pipe(v.picklist(['AUTO', 'LTR', 'RTL']), v.description('Text direction'))
    ),
    text_decoration: v.optional(
      v.pipe(v.picklist(['NONE', 'UNDERLINE', 'STRIKETHROUGH']), v.description('Text decoration'))
    ),
    hyperlink: hyperlinkInputSchema,
    font_features: fontFeaturesInputSchema
  }),
  fonts: (figma, { id }) => textFonts(figma, id),
  execute: (figma, args) => {
    const node = figma.getNodeById(args.id)
    if (!node) return nodeNotFound(args.id)
    if (node.type !== 'TEXT') return { error: `Node "${args.id}" is not a TEXT node` }
    // Refused before anything changes, so a bad address leaves the text as it was.
    const hyperlink = requestedHyperlink(args.hyperlink)
    if (hyperlink && 'error' in hyperlink) return hyperlink
    const badFeature = badFeatureEntry(args.font_features)
    if (badFeature) return badFeature
    const updated: string[] = []
    if (args.align_horizontal !== undefined) {
      node.textAlignHorizontal = args.align_horizontal
      updated.push('textAlignHorizontal')
    }
    if (args.align_vertical !== undefined) {
      node.textAlignVertical = args.align_vertical
      updated.push('textAlignVertical')
    }
    if (args.auto_resize !== undefined) {
      node.textAutoResize = args.auto_resize
      updated.push('textAutoResize')
    }
    if (args.direction !== undefined) {
      new PairdrawAPI(figma).setTextDirection(node, args.direction)
      updated.push('textDirection')
    }
    if (args.text_decoration !== undefined) {
      node.textDecoration = args.text_decoration
      updated.push('textDecoration')
    }
    if (args.font_features) {
      new PairdrawAPI(figma).setFontFeatures(node, args.font_features)
      updated.push('fontFeatures')
    }
    if (hyperlink) {
      try {
        node.hyperlink = hyperlink.link
      } catch (error) {
        return toolFailure(error)
      }
      updated.push('hyperlink')
    }
    return { id: args.id, updated }
  }
})
