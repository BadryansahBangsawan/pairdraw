import { computed, type Component } from 'vue'
import IconImagePlus from '~icons/lucide/image-plus'
import IconSmilePlus from '~icons/lucide/smile-plus'

import type { Tool } from '@pairdraw/core'
import { useI18n, useMenuMessages, usePanelMessages } from '@pairdraw/vue/i18n'

import type { ToolbarEntry } from '@/app/editor/toolbar/layout'
import { toolIcons } from '@/components/icons'

export function useToolLabels() {
  const { tools } = useI18n()
  return computed<Record<Tool, string>>(() => ({
    SELECT: tools.value.move,
    FRAME: tools.value.frame,
    SLICE: tools.value.slice,
    SECTION: tools.value.section,
    RECTANGLE: tools.value.rectangle,
    ELLIPSE: tools.value.ellipse,
    LINE: tools.value.line,
    POLYGON: tools.value.polygon,
    STAR: tools.value.star,
    PEN: tools.value.pen,
    PENCIL: tools.value.pencil,
    TEXT: tools.value.text,
    STICKY: tools.value.sticky,
    SHAPE_WITH_TEXT: tools.value.shape,
    CONNECTOR: tools.value.connector,
    HAND: tools.value.hand,
    COMMENT: tools.value.comment,
    ZOOM: tools.value.zoom,
    SCALE: tools.value.scale,
    EYEDROPPER: tools.value.eyedropper
  }))
}

/** Names for everything the toolbar can show, tools and commands alike. */
export function useToolbarEntryLabels() {
  const toolLabels = useToolLabels()
  const panels = usePanelMessages()
  const menu = useMenuMessages()
  return computed<Record<ToolbarEntry, string>>(() => ({
    ...toolLabels.value,
    'place-image': menu.value.placeImage,
    'insert-icon': panels.value.insertIcon
  }))
}

export const toolbarEntryIcons: Readonly<Record<ToolbarEntry, Component>> = {
  ...toolIcons,
  'place-image': IconImagePlus,
  'insert-icon': IconSmilePlus
}
