import { parse as parseYaml } from 'yaml'
import { z } from 'zod'

/** Modifiers held during a pointer action, in GPUI Kit spelling. `space` held with a drag pans. */
export const modifierSchema = z.enum(['shift', 'alt', 'ctrl', 'secondary', 'space'])
export type Modifier = z.infer<typeof modifierSchema>

export const scenePointSchema = z.tuple([z.number(), z.number()])
export type ScenePoint = z.infer<typeof scenePointSchema>

const pointerClickSchema = z.strictObject({
  click: scenePointSchema,
  mods: z.array(modifierSchema).optional(),
  button: z.enum(['left', 'middle', 'right']).optional()
})

const pointerDoubleClickSchema = z.strictObject({
  doubleClick: scenePointSchema,
  mods: z.array(modifierSchema).optional()
})

const pointerDragSchema = z.strictObject({
  drag: z.tuple([scenePointSchema, scenePointSchema]),
  mods: z.array(modifierSchema).optional(),
  steps: z.number().int().positive().optional()
})

const pointerMoveSchema = z.strictObject({ move: scenePointSchema })

const pointerWheelSchema = z.strictObject({
  wheel: z.strictObject({
    at: scenePointSchema,
    dx: z.number().default(0),
    dy: z.number(),
    mods: z.array(modifierSchema).optional()
  })
})

export const pointerActionSchema = z.union([
  pointerClickSchema,
  pointerDoubleClickSchema,
  pointerDragSchema,
  pointerMoveSchema,
  pointerWheelSchema
])
export type PointerAction = z.infer<typeof pointerActionSchema>

export const checkpointSchema = z.enum(['doc', 'canvas', 'file'])
export type Checkpoint = z.infer<typeof checkpointSchema>

export const exportFormatSchema = z.enum(['png', 'svg', 'pdf', 'jsx', 'html', 'pen', 'fig'])
export type ExportFormat = z.infer<typeof exportFormatSchema>

const clickTargetSchema = z.strictObject({
  role: z.string().min(1),
  label: z.string().min(1),
  nth: z.number().int().nonnegative().optional()
})

const placeSchema = z.strictObject({
  place: z.strictObject({
    name: z.string().min(1),
    mime: z.string().min(1),
    content: z.string().optional(),
    base64: z.string().optional()
  })
})

export const stepSchema = z.union([
  z.strictObject({ key: z.string().min(1) }),
  z.strictObject({ pointer: pointerActionSchema }),
  z.strictObject({ command: z.string().min(1) }),
  z.strictObject({ menu: z.array(z.string().min(1)).min(1) }),
  z.strictObject({
    click: z
      .strictObject({
        role: z.string().min(1),
        label: z.string().min(1).optional(),
        /** The control's visible text, for one without an accessible name, such as a select trigger. */
        text: z.string().min(1).optional(),
        nth: z.number().int().nonnegative().optional(),
        region: z.string().min(1).optional(),
        double: z.boolean().optional(),
        saveAs: z.string().min(1).optional()
      })
      .refine((value) => (value.label === undefined) !== (value.text === undefined), {
        message: 'click needs label or text, not both'
      })
  }),
  z.strictObject({
    /** Press the middle of a control, move dx px sideways in one move, release. */
    scrub: clickTargetSchema.extend({ dx: z.number().int() })
  }),
  z.strictObject({
    drag: z.strictObject({
      from: clickTargetSchema,
      to: clickTargetSchema,
      at: scenePointSchema.optional()
    })
  }),
  z.strictObject({
    place: placeSchema.shape.place.refine((value) => value.content !== undefined || value.base64 !== undefined, {
      message: 'place needs content or base64'
    })
  }),
  z.strictObject({
    paste: z
      .strictObject({
        text: z.string().optional(),
        html: z.string().optional(),
        copied: z.boolean().optional()
      })
      .refine(
        (value) => value.text !== undefined || value.html !== undefined || value.copied === true,
        { message: 'paste needs text, html or copied' }
      )
  }),
  z.strictObject({
    outside: z.strictObject({
      file: z.string().min(1),
      from: z.string().min(1)
    })
  }),
  z.strictObject({ window: z.enum(['blur', 'hide']) }),
  z.strictObject({
    route: z.strictObject({
      url: z.string().min(1),
      status: z.number().int().min(100).max(599).optional(),
      contentType: z.string().min(1).optional(),
      body: z.string().optional(),
      bodyBase64: z.string().optional()
    })
  }),
  z.strictObject({
    field: z.strictObject({
      region: z.string().min(1),
      label: z.string().min(1),
      value: z.union([z.string(), z.number()])
    })
  }),
  z.strictObject({ type: z.string() }),
  z.strictObject({ save: z.strictObject({ as: z.string().min(1) }) }),
  z.strictObject({ reopen: z.string().min(1) }),
  z.strictObject({
    export: z.strictObject({
      format: exportFormatSchema,
      scale: z.number().positive().optional(),
      as: z.string().min(1).optional()
    })
  }),
  z.strictObject({ wait: z.union([z.enum(['render', 'autosave', 'settle']), z.number().nonnegative()]) }),
  z.strictObject({ expect: z.union([checkpointSchema, z.array(checkpointSchema).min(1)]) })
])
export type Step = z.infer<typeof stepSchema>

/** Steps only one of the apps plays, where the owner had the native app changed (ADR-066). */
const listedStepSchema = z.union([
  stepSchema,
  z.strictObject({ web: z.array(stepSchema).min(1) }),
  z.strictObject({ native: z.array(stepSchema).min(1) })
])

export const viewportSchema = z.strictObject({
  width: z.number().int().positive().default(1280),
  height: z.number().int().positive().default(800),
  scale: z.number().positive().default(2),
  pan: z.tuple([z.number(), z.number()]).default([0, 0]),
  zoom: z.number().positive().default(1)
})
export type Viewport = z.infer<typeof viewportSchema>

export const engineSchema = z.enum(['chromium', 'webkit'])
export type Engine = z.infer<typeof engineSchema>

export const flowSchema = z.strictObject({
  id: z.string().regex(/^[a-z0-9-]+\/[A-Za-z0-9._-]+$/, 'id must be "<area>/<name>"'),
  description: z.string().min(1).optional(),
  fixture: z.string().min(1).default('empty'),
  id_session: z.number().int().min(0).max(0x7fffffff).default(7),
  chrome: z.boolean().default(false),
  browser: z.boolean().default(false),
  engine: engineSchema.default('chromium'),
  viewport: viewportSchema.prefault({}),
  steps: z
    .array(listedStepSchema)
    .min(1)
    .transform((steps): Step[] =>
      steps.flatMap((step) => ('native' in step ? [] : 'web' in step ? step.web : [step]))
    )
})
export type Flow = z.infer<typeof flowSchema>

/** Parses and validates one flow YAML file. Throws with the field path on a malformed flow. */
export function parseFlow(yamlText: string, source = '<flow>'): Flow {
  const raw: unknown = parseYaml(yamlText)
  const result = flowSchema.safeParse(raw)
  if (!result.success) {
    throw new Error(`${source}: invalid flow:\n${z.prettifyError(result.error)}`)
  }
  return result.data
}
