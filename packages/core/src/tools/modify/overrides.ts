import * as v from 'valibot'

import { resetInstanceOverrideFields } from '#core/figma-api/overrides'
import { defineTool, nodeIdInputSchema } from '#core/tools/schema'

export const resetOverrideFields = defineTool({
  name: 'reset_override_fields',

  description:
    'Reset overridden properties of a layer inside an instance to its component values. Fields use the ' +
    'property marker names: "fills", "strokes", "effects", "text", "layoutGrids", "opacity", "visible", ' +
    'and the other marker rows. Only the named fields reset; the rest of the instance keeps its changes. ' +
    'Slot content is content, not an override, and is refused.',

  execution: { kind: 'sync', mutation: 'properties' },

  input: v.strictObject({
    id: nodeIdInputSchema,
    fields: v.pipe(
      v.array(
        v.pipe(
          v.string(),
          v.description('A property marker field, such as "fills", "text", or "layoutGrids"')
        )
      ),
      v.minLength(1),
      v.description('The marker fields to reset')
    )
  }),

  execute: (figma, { id, fields }) => {
    const error = resetInstanceOverrideFields(figma.graph, id, fields)
    return error ? { error } : { id, fields }
  }
})
