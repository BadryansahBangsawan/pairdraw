/**
 * Parity driver for lane SG2 (`rust/shared/scene-graph/src/scene/extra.rs`): all 53 portable
 * scene-graph exports from `AUD-gaps2.md` section `scene-graph` group (c) (21 constants + 32
 * functions), layered on top of S1 (`core.ts`), S3 (`variables.ts`), and S4 (`instances.ts`) ops.
 *
 * The Rust counterpart is `rust/sg-extra-rs`.
 */
import {
  partBinding,
  renameBehaviourProperties,
  textBinding,
  type Behaviour
} from '../../../packages/scene-graph/src/behaviours/model.ts'
import { SRGB_SYNTAX_MODES } from '../../../packages/scene-graph/src/color/management.ts'
import {
  editCommentThread,
  type CommentThread
} from '../../../packages/scene-graph/src/comments/threads.ts'
import {
  CONNECTOR_LABEL_FONT,
  connectorLineEnds
} from '../../../packages/scene-graph/src/connectors/sublayers.ts'
import { copyDerivedGlyphs, copyStroke, copyStrokes } from '../../../packages/scene-graph/src/copy.ts'
import { GENERIC_FONT_FAMILIES_BY_CLASS } from '../../../packages/scene-graph/src/css/text.ts'
import {
  addDesignDecision,
  normalizeDesignValue,
  pinDesignExample
} from '../../../packages/scene-graph/src/design-memory/model.ts'
import {
  DESIGN_DECISION_AUTHORS,
  DESIGN_MEMORY_ENFORCEMENTS,
  type DesignDecisionAuthor,
  type DesignMemory,
  type DesignMemoryGroup
} from '../../../packages/scene-graph/src/design-memory/schema.ts'
import { EXPORT_FORMAT_IDS } from '../../../packages/scene-graph/src/export-format.ts'
import { PAINT_FIELDS } from '../../../packages/scene-graph/src/fields/appearance.ts'
import { SIZE_FIELDS } from '../../../packages/scene-graph/src/fields/geometry.ts'
import { AUTO_LAYOUT_FIELDS } from '../../../packages/scene-graph/src/fields/layout.ts'
import {
  generatedFrameKind,
  generatedFrameText,
  layerResizes
} from '../../../packages/scene-graph/src/generated/index.ts'
import { SHAPE_WITH_TEXT_LABEL_LAYOUT } from '../../../packages/scene-graph/src/generated/shape-with-text.ts'
import { DEFAULT_GRADIENT_TRANSFORM } from '../../../packages/scene-graph/src/gradient.ts'
import { clearInstanceOverrides } from '../../../packages/scene-graph/src/instances/overrides.ts'
import { FITTED_CONTAINER_TYPES } from '../../../packages/scene-graph/src/node-defaults.ts'
import { contentPluginData } from '../../../packages/scene-graph/src/plugin-data/fields.ts'
import { POINT_COUNT_RANGE } from '../../../packages/scene-graph/src/polygon.ts'
import { isShapeWithTextType } from '../../../packages/scene-graph/src/shape-with-text/kinds.ts'
import { STYLE_LINK_FIELDS } from '../../../packages/scene-graph/src/shared-styles.ts'
import { presetAnimates } from '../../../packages/scene-graph/src/shaders/animation.ts'
import type { ShaderPreset } from '../../../packages/scene-graph/src/shaders/types.ts'
import { FIGMA_DEV_STATUSES } from '../../../packages/scene-graph/src/statuses/schema.ts'
import {
  FIGMA_STATUS_STATE_IDS,
  figmaDevStatusOf
} from '../../../packages/scene-graph/src/statuses/workflow.ts'
import { percentLength } from '../../../packages/scene-graph/src/text/lengths.ts'
import {
  paragraphIndexAt,
  paragraphStylesAfterEdit,
  paragraphStylesAfterTextChange,
  paragraphStylesInRange,
  paragraphStylesWithoutSpacing,
  sharedParagraphSpacing,
  withIndentation,
  withListType,
  withParagraphSpacing
} from '../../../packages/scene-graph/src/text/paragraphs.ts'
import type {
  DerivedTextGlyph,
  PluginDataEntry,
  SceneNode,
  Stroke,
  TextListType,
  TextParagraphStyle
} from '../../../packages/scene-graph/src/types.ts'
import {
  collectionsBoundIn,
  resolvedIconBinding
} from '../../../packages/scene-graph/src/variables/bindings.ts'
import {
  TEXT_CONTENT_VARIABLE_TYPES,
  VISIBILITY_VARIABLE_TYPES
} from '../../../packages/scene-graph/src/variables/fields.ts'
import type { VariableModeFallback } from '../../../packages/scene-graph/src/variables/resolution.ts'
import { isUnsupportedVariableValue } from '../../../packages/scene-graph/src/variables/value.ts'
import {
  VARIATION_LABEL_MAX_LENGTH,
  VARIATION_MAX_COUNT,
  VARIATION_MAX_LAYERS
} from '../../../packages/scene-graph/src/variations/schema.ts'
import { decode, encode } from './core/codec.ts'
import {
  InvalidOpError,
  nodeFields,
  num,
  runGraphScriptWith,
  text,
  textList,
  type ExtraOps,
  type Op
} from './core.ts'
import { instanceOps } from './instances.ts'
import { canonicalNodeFields } from './types/check.ts'
import { variableOps } from './variables.ts'

function node(op: Op, run: Parameters<ExtraOps>[2], key = 'id'): SceneNode {
  const id = text(op, key)
  const found = run.graph.getNode(id)
  if (!found) throw new InvalidOpError(`missing node "${id}"`)
  return found
}

function optionalNum(op: Op, key: string): number | undefined {
  const v = op[key]
  if (v === undefined) return undefined
  if (typeof v !== 'number') throw new InvalidOpError(`"${key}" must be a number`)
  return v
}

function optionalText(op: Op, key: string): string | undefined {
  const v = op[key]
  if (v === undefined) return undefined
  if (typeof v !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return v
}

function req(op: Op, key: string): unknown {
  if (!(key in op)) throw new InvalidOpError(`missing "${key}"`)
  return op[key]
}

function spacingField(op: Op): 'listSpacing' | 'paragraphSpacing' | 'paragraphIndent' {
  const f = text(op, 'field')
  if (f !== 'listSpacing' && f !== 'paragraphSpacing' && f !== 'paragraphIndent') {
    throw new InvalidOpError(`unknown spacing field "${f}"`)
  }
  return f
}

const extraOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    case 'constants':
      return encode({
        DESIGN_MEMORY_ENFORCEMENTS: [...DESIGN_MEMORY_ENFORCEMENTS],
        DESIGN_DECISION_AUTHORS: [...DESIGN_DECISION_AUTHORS],
        CONNECTOR_LABEL_FONT,
        VARIATION_MAX_COUNT,
        VARIATION_LABEL_MAX_LENGTH,
        VARIATION_MAX_LAYERS,
        SRGB_SYNTAX_MODES: [...SRGB_SYNTAX_MODES],
        GENERIC_FONT_FAMILIES_BY_CLASS,
        PAINT_FIELDS: [...PAINT_FIELDS],
        SIZE_FIELDS: [...SIZE_FIELDS],
        AUTO_LAYOUT_FIELDS: [...AUTO_LAYOUT_FIELDS],
        SHAPE_WITH_TEXT_LABEL_LAYOUT,
        FITTED_CONTAINER_TYPES: [...FITTED_CONTAINER_TYPES],
        POINT_COUNT_RANGE,
        STYLE_LINK_FIELDS: [...STYLE_LINK_FIELDS],
        FIGMA_DEV_STATUSES: [...FIGMA_DEV_STATUSES],
        FIGMA_STATUS_STATE_IDS,
        EXPORT_FORMAT_IDS: [...EXPORT_FORMAT_IDS],
        DEFAULT_GRADIENT_TRANSFORM,
        TEXT_CONTENT_VARIABLE_TYPES: [...TEXT_CONTENT_VARIABLE_TYPES],
        VISIBILITY_VARIABLE_TYPES: [...VISIBILITY_VARIABLE_TYPES]
      })

    case 'copyStroke': {
      const { strokes } = nodeFields({ fields: { strokes: [req(op, 'stroke')] } }, 'fields')
      return canonicalNodeFields({ strokes: [copyStroke(strokes![0])] })
    }

    case 'copyStrokes': {
      const { strokes } = nodeFields({ fields: { strokes: req(op, 'strokes') } }, 'fields')
      return canonicalNodeFields({ strokes: copyStrokes(strokes!) })
    }

    case 'copyDerivedGlyphs': {
      const { derivedTextGlyphs } = nodeFields(
        { fields: { derivedTextGlyphs: req(op, 'glyphs') } },
        'fields'
      )
      return canonicalNodeFields({ derivedTextGlyphs: copyDerivedGlyphs(derivedTextGlyphs!) })
    }

    case 'isShapeWithTextType':
      return encode(isShapeWithTextType(decode(op.value)))

    case 'figmaDevStatusOf':
      return encode(figmaDevStatusOf(decode(op.stateId) as string | null | undefined))

    case 'percentLength':
      return encode(percentLength(num(op, 'value')))

    case 'isUnsupportedVariableValue':
      return encode(isUnsupportedVariableValue(decode(op.value)))

    case 'generatedFrameKind': {
      const kind = generatedFrameKind(node(op, run))
      return encode(
        kind
          ? {
              rotates: kind.rotates,
              resizes: kind.resizes,
              strokesAndEffects: kind.strokesAndEffects,
              namedByText: kind.namedByText
            }
          : null
      )
    }

    case 'generatedFrameText':
      return encode(generatedFrameText(g, node(op, run))?.id)

    case 'layerResizes':
      return encode(layerResizes(node(op, run)))

    case 'partBinding': {
      const behaviour = decode(req(op, 'behaviour')) as Record<string, unknown>
      if (!behaviour || typeof behaviour !== 'object' || !behaviour.parts || typeof behaviour.parts !== 'object') {
        throw new InvalidOpError('"behaviour" must have parts object')
      }
      return encode(partBinding(behaviour as unknown as Behaviour, text(op, 'part')))
    }

    case 'textBinding': {
      const behaviour = decode(req(op, 'behaviour')) as Record<string, unknown>
      if (!behaviour || typeof behaviour !== 'object' || !behaviour.texts || typeof behaviour.texts !== 'object') {
        throw new InvalidOpError('"behaviour" must have texts object')
      }
      return encode(textBinding(behaviour as unknown as Behaviour, text(op, 'part')))
    }

    case 'renameBehaviourProperties': {
      const behaviour = decode(req(op, 'behaviour')) as Record<string, unknown>
      const map = decode(req(op, 'map')) as Record<string, string>
      if (!behaviour || typeof behaviour !== 'object' || !map || typeof map !== 'object') {
        throw new InvalidOpError('"behaviour" and "map" must be objects')
      }
      return encode(renameBehaviourProperties(behaviour as unknown as Behaviour, (id) => map[id] ?? id))
    }

    case 'editCommentThread': {
      const threads = decode(req(op, 'threads'))
      if (!Array.isArray(threads)) throw new InvalidOpError('"threads" must be an array')
      const id = text(op, 'threadId')
      const now = text(op, 'now')
      const mode = text(op, 'mode')
      const updated = editCommentThread(threads as CommentThread[], id, now, (thread) => {
        if (mode === 'resolve') return { ...thread, resolved: true }
        if (mode === 'reopen') return { ...thread, resolved: false }
        if (mode === 'rename') return { ...thread, text: `${thread.text}!` }
        throw new InvalidOpError(`unknown editCommentThread mode "${mode}"`)
      })
      return encode(updated)
    }

    case 'normalizeDesignValue':
      return encode(
        normalizeDesignValue(
          text(op, 'group') as DesignMemoryGroup,
          decode(op.value) as string | number
        )
      )

    case 'addDesignDecision': {
      const memory = decode(req(op, 'memory')) as DesignMemory
      if (!memory || typeof memory !== 'object' || !Array.isArray(memory.decisions)) {
        throw new InvalidOpError('"memory" must have decisions array')
      }
      const beforeLen = memory.decisions.length
      const next = addDesignDecision(
        memory,
        text(op, 'text'),
        text(op, 'author') as DesignDecisionAuthor
      )
      if (next.decisions.length > beforeLen) {
        const last = next.decisions[next.decisions.length - 1]
        if (!/^[0-9a-f]{16}$/.test(last.id)) {
          throw new Error(`unexpected decision id: ${last.id}`)
        }
        return encode({
          ...next,
          decisions: [...next.decisions.slice(0, -1), { ...last, id: '<hex8>' }]
        })
      }
      return encode(next)
    }

    case 'pinDesignExample': {
      const memory = decode(req(op, 'memory')) as DesignMemory
      if (!memory || typeof memory !== 'object' || !Array.isArray(memory.examples)) {
        throw new InvalidOpError('"memory" must have examples array')
      }
      return encode(pinDesignExample(memory, text(op, 'nodeId')))
    }

    case 'clearInstanceOverrides': {
      const inst = node(op, run)
      clearInstanceOverrides(inst.instanceOverrides)
      return encode({
        selfSize: inst.instanceOverrides.self.size,
        descendantsSize: inst.instanceOverrides.descendants.size
      })
    }

    case 'contentPluginData': {
      const { pluginData } = nodeFields({ fields: { pluginData: req(op, 'entries') } }, 'fields')
      return encode(contentPluginData(pluginData!))
    }

    case 'presetAnimates': {
      const preset = decode(req(op, 'preset')) as Record<string, unknown>
      const motionTable = decode(req(op, 'motion')) as Record<
        string,
        { animates?: boolean; speed?: boolean } | undefined
      >
      if (!preset || typeof preset !== 'object' || !Array.isArray(preset.components)) {
        throw new InvalidOpError('"preset" must have components array')
      }
      if (!motionTable || typeof motionTable !== 'object') {
        throw new InvalidOpError('"motion" must be an object')
      }
      return encode(presetAnimates(preset as unknown as ShaderPreset, (type) => motionTable[type]))
    }

    case 'paragraphIndexAt':
      return encode(paragraphIndexAt(text(op, 'text'), num(op, 'offset')))

    case 'withParagraphSpacing': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: [req(op, 'style')] } },
        'fields'
      )
      const f = spacingField(op)
      const value = optionalNum(op, 'value')
      return canonicalNodeFields({
        textParagraphs: [withParagraphSpacing(textParagraphs![0], f, value)]
      })
    }

    case 'sharedParagraphSpacing': {
      const f = spacingField(op)
      return encode(
        sharedParagraphSpacing(node(op, run), f, optionalNum(op, 'first'), optionalNum(op, 'last'))
      )
    }

    case 'paragraphStylesAfterEdit': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: req(op, 'paragraphs') } },
        'fields'
      )
      return canonicalNodeFields({
        textParagraphs: paragraphStylesAfterEdit(
          textParagraphs!,
          text(op, 'text'),
          num(op, 'start'),
          num(op, 'end'),
          text(op, 'inserted')
        )
      })
    }

    case 'paragraphStylesInRange': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: req(op, 'paragraphs') } },
        'fields'
      )
      const mode = text(op, 'mode')
      return canonicalNodeFields({
        textParagraphs: paragraphStylesInRange(
          textParagraphs!,
          text(op, 'text'),
          num(op, 'start'),
          num(op, 'end'),
          (style) => {
            if (mode === 'setSpacing') return { ...style, paragraphSpacing: num(op, 'spacing') }
            if (mode === 'clearSpacing') {
              const { paragraphSpacing: _s, ...rest } = style
              return rest
            }
            if (mode === 'setBullet') return { ...style, listType: 'UNORDERED', indentation: 1 }
            throw new InvalidOpError(`unknown paragraphStylesInRange mode "${mode}"`)
          }
        )
      })
    }

    case 'withListType': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: [req(op, 'style')] } },
        'fields'
      )
      const lt = text(op, 'listType')
      if (lt !== 'NONE' && lt !== 'ORDERED' && lt !== 'UNORDERED') {
        throw new InvalidOpError(`unknown listType "${lt}"`)
      }
      return canonicalNodeFields({
        textParagraphs: [withListType(textParagraphs![0], lt)]
      })
    }

    case 'withIndentation': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: [req(op, 'style')] } },
        'fields'
      )
      return canonicalNodeFields({
        textParagraphs: [withIndentation(textParagraphs![0], num(op, 'indentation'))]
      })
    }

    case 'paragraphStylesWithoutSpacing': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: req(op, 'paragraphs') } },
        'fields'
      )
      const f = spacingField(op)
      return canonicalNodeFields({
        textParagraphs: paragraphStylesWithoutSpacing(textParagraphs!, f)
      })
    }

    case 'paragraphStylesAfterTextChange': {
      const { textParagraphs } = nodeFields(
        { fields: { textParagraphs: req(op, 'paragraphs') } },
        'fields'
      )
      return canonicalNodeFields({
        textParagraphs: paragraphStylesAfterTextChange(
          textParagraphs!,
          text(op, 'before'),
          text(op, 'after')
        )
      })
    }

    case 'connectorLineEnds': {
      const ends = connectorLineEnds(g, node(op, run))
      return encode(
        ends ? { lineId: ends.line.id, start: ends.start, end: ends.end } : null
      )
    }

    case 'resolvedIconBinding': {
      const fallback = (optionalText(op, 'fallback') ?? 'active') as VariableModeFallback
      return encode(resolvedIconBinding(g, node(op, run), fallback))
    }

    case 'collectionsBoundIn':
      return encode([...collectionsBoundIn(g, textList(op, 'roots'))])

    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with S1 + S3 + S4 + SG2 extra operations on a fresh graph. */
export function runExtraScript(script: string): string {
  return runGraphScriptWith(script, extraOps)
}
