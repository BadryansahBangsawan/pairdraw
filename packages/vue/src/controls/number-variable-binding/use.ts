import type { EffectBindingField, LayoutGridBindingField } from '@pairdraw/scene-graph/variables'

import { createAndBindNumberVariable } from '#vue/controls/binding-provider/number'
import { useVariableBinding } from '#vue/controls/variable-binding/use'

/** The binding path of a shadow field on the n-th effect. */
export function effectBindingPath(index: number, field: EffectBindingField): NumberBindingPath {
  return `effects/${index}/${field}`
}

/** The binding path of a layout grid's field on the n-th grid. */
export function layoutGridBindingPath(
  index: number,
  field: LayoutGridBindingField
): NumberBindingPath {
  return `layoutGrids/${index}/${field}`
}

export type NumberBindingPath =
  | 'width'
  | 'height'
  | 'minWidth'
  | 'maxWidth'
  | 'minHeight'
  | 'maxHeight'
  | 'cornerRadius'
  | 'topLeftRadius'
  | 'topRightRadius'
  | 'bottomLeftRadius'
  | 'bottomRightRadius'
  | 'itemSpacing'
  | 'counterAxisSpacing'
  | 'paddingTop'
  | 'paddingRight'
  | 'paddingBottom'
  | 'paddingLeft'
  | 'opacity'
  | 'fontSize'
  | 'fontWeight'
  | 'lineHeight'
  | 'letterSpacing'
  | 'paragraphSpacing'
  | 'paragraphIndent'
  | 'gridColumnGap'
  | 'gridRowGap'
  | `effects/${number}/${EffectBindingField}`
  | `layoutGrids/${number}/${LayoutGridBindingField}`

export function useNumberVariableBinding(path: NumberBindingPath) {
  const binding = useVariableBinding({
    type: 'FLOAT',
    path
  })

  function createAndBindVariable(nodeId: string, value: number, name?: string) {
    createAndBindNumberVariable(binding.store, { nodeId, path: binding.bindingPath() }, value, name)
  }

  return {
    ...binding,
    numberVariables: binding.variables,
    createAndBindVariable
  }
}
