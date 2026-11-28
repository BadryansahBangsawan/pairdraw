import { computed } from 'vue'

import type { SharedStyleKind } from '@pairdraw/scene-graph'
import { MIXED } from '@pairdraw/vue/controls/node-props'
import { useSharedStyleBinding } from '@pairdraw/vue/controls/shared-style'
import { useI18n } from '@pairdraw/vue/i18n'

import { useEditorStore } from '@/app/editor/active-store'

export function useSharedStylePicker(kind: SharedStyleKind) {
  const { panels } = useI18n()
  const store = useEditorStore()
  const defaultName = computed(() => store.selectedNode.value?.name ?? '')
  const canCreate = computed(() => {
    void store.state.sceneVersion
    return store.canCreateStyle(kind)
  })
  const binding = useSharedStyleBinding(kind)
  const { active, styleId, styles } = binding
  const visible = computed(
    () => active.value && (styles.value.length > 0 || styleId.value !== null)
  )
  const hasStyle = computed(() => styleId.value !== null)
  const value = computed(() => (styleId.value === MIXED ? 'MIXED' : (styleId.value ?? 'NONE')))
  const options = computed(() => {
    const result: Array<{ value: string; label: string }> = [
      { value: 'NONE', label: panels.value.none }
    ]
    if (styleId.value === MIXED) result.unshift({ value: 'MIXED', label: panels.value.mixed })
    for (const style of styles.value) result.push({ value: style.id, label: style.name })
    if (
      typeof styleId.value === 'string' &&
      !styles.value.some((style) => style.id === styleId.value)
    ) {
      result.push({ value: styleId.value, label: panels.value.missingStyle({ id: styleId.value }) })
    }
    return result
  })
  function update(next: string) {
    if (next === 'MIXED') return
    if (next === 'NONE') binding.unbind()
    else binding.bind(next)
  }
  /** Makes a style from the selected layer's own fields and binds it, as one undo step. */
  function create(name: string) {
    return store.createStyleFromSelection(kind, name)
  }
  return { visible, hasStyle, value, options, update, defaultName, create, canCreate }
}
