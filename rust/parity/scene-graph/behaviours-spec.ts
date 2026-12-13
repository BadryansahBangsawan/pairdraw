/**
 * Parity driver for the behaviour spec (`packages/scene-graph/src/behaviours/{kinds,model,spec,
 * schema}.ts`): a JSON script builds a component or component set and calls `behaviourFromSpec`,
 * `behaviourContract`, `emptyBehaviour`, `guessOnOff`, `guessInteractionStates`,
 * `isNumberRange` or `validateChoiceValues`. The Rust counterpart is `rust/sg-behaviours-rs` on
 * `rust/shared/scene-graph`'s `behaviours` module.
 *
 * The script is `{op, kind?, spec?, owner?, behaviour?, options?, explicit?, propertyId?, values?,
 * settings?}`; invalid scripts are `{"error":"invalid script"}`. Results are canonical JSON
 * (object keys sorted) so the two sides compare text, and errors are the thrown `.message`.
 */
import * as v from 'valibot'

import { SceneGraph } from '@pairdraw/scene-graph'
import type { ComponentPropertyDefinition, SceneNode } from '@pairdraw/scene-graph'
import { behaviourContract } from '../../../packages/scene-graph/src/behaviours/kinds.ts'
import {
  emptyBehaviour,
  guessInteractionStates
} from '../../../packages/scene-graph/src/behaviours/model.ts'
import { isNumberRange } from '../../../packages/scene-graph/src/behaviours/schema.ts'
import {
  behaviourFromSpec,
  behaviourToSpec,
  guessOnOff,
  validateChoiceValues
} from '../../../packages/scene-graph/src/behaviours/spec.ts'

const propertySchema = v.object({
  id: v.string(),
  name: v.string(),
  type: v.picklist(['BOOLEAN', 'INSTANCE_SWAP', 'SLOT', 'TEXT', 'VARIANT']),
  defaultValue: v.optional(v.string()),
  variantOptions: v.optional(v.array(v.string()))
})

const childSchema: v.GenericSchema<Child> = v.lazy(() =>
  v.object({
    type: v.picklist(['FRAME', 'TEXT']),
    name: v.optional(v.string()),
    text: v.optional(v.string()),
    slotPropertyId: v.optional(v.string()),
    children: v.optional(v.array(childSchema))
  })
)

type Child = {
  type: 'FRAME' | 'TEXT'
  name?: string
  text?: string
  slotPropertyId?: string
  children?: Child[]
}

const variantSchema = v.object({
  name: v.string(),
  properties: v.optional(v.array(propertySchema)),
  children: v.optional(v.array(childSchema))
})

const ownerSchema = v.object({
  type: v.picklist(['COMPONENT', 'COMPONENT_SET']),
  properties: v.optional(v.array(propertySchema)),
  variants: v.optional(v.array(variantSchema))
})

const scriptSchema = v.object({
  op: v.picklist([
    'fromSpec',
    'empty',
    'contract',
    'guessOnOff',
    'guessStates',
    'isNumberRange',
    'validate',
    'toSpec'
  ]),
  kind: v.optional(v.string()),
  spec: v.optional(v.unknown()),
  owner: v.optional(ownerSchema),
  behaviour: v.optional(v.unknown()),
  options: v.optional(v.array(v.string())),
  explicit: v.optional(v.object({ on: v.optional(v.string()), off: v.optional(v.string()) })),
  propertyId: v.optional(v.string()),
  values: v.optional(v.array(v.string())),
  settings: v.optional(
    v.object({ min: v.optional(v.number()), max: v.optional(v.number()), step: v.optional(v.number()) })
  )
})

function definition(property: {
  id: string
  name: string
  type: string
  defaultValue?: string
  variantOptions?: string[]
}): ComponentPropertyDefinition {
  return {
    id: property.id,
    name: property.name,
    type: property.type,
    defaultValue: property.defaultValue ?? '',
    ...(property.variantOptions ? { variantOptions: property.variantOptions } : {})
  } as ComponentPropertyDefinition
}

function createChild(graph: SceneGraph, parentId: string, child: Child): void {
  const node = graph.createNode(child.type, parentId, { name: child.name ?? child.type })
  if (child.type === 'TEXT') graph.updateNode(node.id, { text: child.text ?? '' })
  if (child.slotPropertyId)
    graph.updateNode(node.id, {
      componentPropertyReferences: [
        { propertyId: child.slotPropertyId, field: 'SLOT_CONTENT' }
      ]
    })
  for (const nested of child.children ?? []) createChild(graph, node.id, nested)
}

function createOwner(
  graph: SceneGraph,
  owner: v.InferOutput<typeof ownerSchema>
): SceneNode {
  const page = graph.getPages()[0]
  const node = graph.createNode(owner.type, page.id, { name: 'Behavior' })
  if (owner.properties)
    graph.updateNode(node.id, {
      componentPropertyDefinitions: owner.properties.map(definition)
    })
  for (const variant of owner.variants ?? []) {
    const created = graph.createNode('COMPONENT', node.id, { name: variant.name })
    if (variant.properties)
      graph.updateNode(created.id, {
        componentPropertyDefinitions: variant.properties.map(definition)
      })
    for (const child of variant.children ?? []) createChild(graph, created.id, child)
  }
  return node
}

/** JSON with object keys sorted, so both sides compare text. */
function canonicalJSON(value: unknown): string {
  const canonical = (item: unknown): unknown => {
    if (Array.isArray(item)) return item.map(canonical)
    if (item && typeof item === 'object') {
      const record = item as Record<string, unknown>
      return Object.fromEntries(
        Object.keys(record)
          .sort()
          .filter((key) => record[key] !== undefined)
          .map((key) => [key, canonical(record[key])])
      )
    }
    return item
  }
  return JSON.stringify(canonical(value))
}

/** Runs one behaviour operation. */
export function runBehaviourScript(script: string): string {
  let parsed: v.InferOutput<typeof scriptSchema>
  try {
    const result = v.safeParse(
      v.pipe(
        v.string(),
        v.parseJson(),
        scriptSchema
      ),
      script
    )
    if (!result.success) return JSON.stringify({ error: 'invalid script' })
    parsed = result.output
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  let counter = 0
  const graph = new SceneGraph(() => `0:${++counter}`)
  try {
    switch (parsed.op) {
      case 'contract': {
        const contract = behaviourContract(parsed.kind as never)
        return JSON.stringify({ ok: canonicalJSON(contract) })
      }
      case 'empty':
        return JSON.stringify({ ok: canonicalJSON(emptyBehaviour(parsed.kind as never)) })
      case 'guessOnOff': {
        const { on, off } = guessOnOff(parsed.options ?? [], parsed.explicit ?? {})
        return JSON.stringify({ ok: canonicalJSON({ on, off }) })
      }
      case 'guessStates':
        return JSON.stringify({
          ok: canonicalJSON(guessInteractionStates(parsed.propertyId ?? '', parsed.values ?? []))
        })
      case 'isNumberRange': {
        const settings = parsed.settings ?? {}
        return JSON.stringify({
          ok: isNumberRange({
            min: settings.min ?? 0,
            max: settings.max ?? 100,
            step: settings.step ?? 1
          })
        })
      }
      case 'validate': {
        if (!parsed.owner) return JSON.stringify({ error: 'invalid script' })
        const owner = createOwner(graph, parsed.owner)
        validateChoiceValues(graph, owner, parsed.behaviour as never)
        return JSON.stringify({ ok: null })
      }
      case 'fromSpec': {
        if (!parsed.owner) return JSON.stringify({ error: 'invalid script' })
        const owner = createOwner(graph, parsed.owner)
        return JSON.stringify({
          ok: canonicalJSON(behaviourFromSpec(graph, owner, parsed.spec as never))
        })
      }
      case 'toSpec': {
        if (!parsed.owner) return JSON.stringify({ error: 'invalid script' })
        const owner = createOwner(graph, parsed.owner)
        return JSON.stringify({
          ok: canonicalJSON(behaviourToSpec(graph, owner, parsed.behaviour as never))
        })
      }
    }
  } catch (error) {
    const message = (error as { message?: unknown } | null)?.message
    return JSON.stringify({ error: typeof message === 'string' ? message : String(error) })
  }
}
