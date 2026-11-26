import { uniq } from 'es-toolkit/array'
import { computed, onScopeDispose, ref, watch, type ComputedRef } from 'vue'

import { fontManager } from '@pairdraw/core/text'
import type { SceneNode } from '@pairdraw/scene-graph'

/**
 * The families the selected text draws in, and a signal that changes when a face of any of them
 * arrives. Axes and features both read it, so a font that finishes loading after selection still
 * reaches the panel without another selection.
 */
export function useFontArrivals(nodes: ComputedRef<SceneNode[]>) {
  const arrived = ref(0)
  const families = computed(() => uniq(nodes.value.map((node) => node.fontFamily)))

  function request(current: readonly string[]) {
    for (const family of current) {
      if (fontManager.loadedFamilyFaces(family) !== undefined) continue
      void fontManager.familyFaces(family).then(() => arrived.value++)
    }
  }
  watch(families, request, { immediate: true })
  onScopeDispose(
    fontManager.onFamilyFacesReset(() => {
      arrived.value++
      request(families.value)
    })
  )
  // Faces may also arrive by the renderer, a paste or a script: the panel follows any of them.
  onScopeDispose(
    fontManager.onFaceLoaded((family) => {
      if (families.value.includes(family)) arrived.value++
    })
  )

  return { arrived, families }
}
