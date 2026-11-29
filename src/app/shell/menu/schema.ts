import type { EditorCommandId } from '@pairdraw/vue/editor/commands'

import { REMOVE_AUTO_LAYOUT_SHORTCUT } from '@/app/shell/keyboard/auto-layout'
import { EXTRA_EXPORT_FORMATS_INCLUDED } from '@/constants'

type AppMenuTarget = 'all' | 'browser' | 'native'

export type AppMenuIcon =
  | 'download'
  | 'eye'
  | 'file'
  | 'folder-open'
  | 'layers'
  | 'pencil'
  | 'redo'
  | 'save'
  | 'settings'
  | 'type'
  | 'variables'
  | 'undo'
  | 'zoom-in'
  | 'zoom-out'

type AppMenuPaletteLabel =
  | 'exportSelectionAsPNG'
  | 'exportSelectionAsSVG'
  | 'exportSelectionAsPPTX'
  | 'exportSelectionAsDrawIO'
  | 'exportSelectionAsFig'

interface AppMenuPaletteMetadata {
  icon?: AppMenuIcon
  label?: AppMenuPaletteLabel
  description?: string
  keywords?: string[]
}

type AppMenuHandler = 'editor' | 'shell'

/** A feature an item waits for: it shows only while the feature is available (`./features`). */
/** Items shown only for a document backed by a file on disk. */
export type AppMenuFeature = 'local-file' | 'cloud-document'

export interface AppMenuActionItem {
  type?: 'item'
  id: string
  label: string
  shortcut?: string
  /** The same action's shortcut on macOS, when Figma uses different keys per platform. */
  shortcutMac?: string
  accelerator?: string
  /** The native accelerator on macOS, when it differs from {@link accelerator}. */
  acceleratorMac?: string
  command?: EditorCommandId
  checkbox?: boolean
  target?: AppMenuTarget
  handler?: AppMenuHandler
  feature?: AppMenuFeature
  palette?: AppMenuPaletteMetadata
  sub?: AppMenuEntry[]
}

interface AppMenuSeparatorItem {
  type: 'separator'
  target?: AppMenuTarget
}

export type AppMenuEntry = AppMenuActionItem | AppMenuSeparatorItem

export interface AppMenuGroupSchema {
  label: string
  target?: AppMenuTarget
  paletteIcon?: AppMenuIcon
  items: AppMenuEntry[]
}

/** Settings…, where each platform expects it: the macOS application menu, otherwise File. */
const SETTINGS_MENU_ITEM = {
  id: 'settings',
  label: 'Settings…',
  shortcut: 'MOD+,',
  accelerator: 'CmdOrCtrl+,'
} satisfies AppMenuActionItem

/**
 * About and Check for Updates…, which macOS keeps in the application menu and Windows and Linux
 * in Help (`desktop/src/menu/mod.rs`).
 */
const ABOUT_MENU_ITEM = { id: 'about', label: 'About Pairdraw' } satisfies AppMenuActionItem
const CHECK_UPDATES_MENU_ITEM = {
  id: 'check-updates',
  label: 'Check for Updates…'
} satisfies AppMenuActionItem

/** The export formats a build can leave out; see `EXTRA_EXPORT_FORMATS_INCLUDED`. */
const EXTRA_EXPORT_ITEMS = [
  {
    id: 'export-pptx',
    label: 'PPTX',
    palette: { icon: 'download', label: 'exportSelectionAsPPTX' }
  },
  {
    id: 'export-drawio',
    label: 'draw.io',
    palette: { icon: 'download', label: 'exportSelectionAsDrawIO' }
  }
] as const satisfies readonly AppMenuActionItem[]

export const APP_MENU_SCHEMA = [
  {
    label: 'File',
    paletteIcon: 'file',
    items: [
      { id: 'new', label: 'New Design', shortcut: 'MOD+N' },
      { id: 'new-tab', label: 'New Tab', shortcut: 'MOD+T' },
      // A second editor window, which only the desktop shell can open.
      { id: 'new-window', label: 'New Window', target: 'native', handler: 'shell' },
      { id: 'open', label: 'Open…', shortcut: 'MOD+O' },
      { id: 'open-recent', label: 'Open Recent', target: 'native' },
      // Figma's File › Place image…, which places images and SVG files in the middle of the view.
      {
        id: 'place-image',
        label: 'Place Image…',
        shortcut: 'MOD+SHIFT+K',
        palette: { keywords: ['import', 'picture', 'photo', 'png', 'jpeg', 'svg', 'upload'] }
      },
      { id: 'open-tour', label: 'Open the Tour', handler: 'shell' },
      {
        id: 'diagnostics',
        label: 'Diagnostics…',
        handler: 'shell',
        palette: { keywords: ['log', 'report', 'bug', 'problem', 'troubleshoot'] }
      },
      { type: 'separator' },
      { id: 'save', label: 'Save', shortcut: 'MOD+S' },
      { id: 'save-as', label: 'Save As…', shortcut: 'MOD+SHIFT+S' },
      { id: 'save-to', label: 'Save To…' },
      {
        id: 'save-version',
        label: 'Save to Version History…',
        shortcut: 'ALT+MOD+S',
        feature: 'cloud-document'
      },
      { id: 'version-history', label: 'Show Version History', feature: 'cloud-document' },
      { type: 'separator' },
      {
        id: 'export-selection',
        label: 'Export Selection',
        palette: { icon: 'download' },
        shortcut: 'MOD+SHIFT+E',
        sub: [
          {
            id: 'export-png',
            label: 'PNG',
            palette: { icon: 'download', label: 'exportSelectionAsPNG' }
          },
          {
            id: 'export-svg',
            label: 'SVG',
            palette: { icon: 'download', label: 'exportSelectionAsSVG' }
          },
          ...(EXTRA_EXPORT_FORMATS_INCLUDED ? EXTRA_EXPORT_ITEMS : []),
          {
            id: 'export-fig',
            label: '.fig',
            palette: { icon: 'download', label: 'exportSelectionAsFig' }
          }
        ]
      },
      // Figma's File › Export frames to PDF…: one PDF page per frame, in layer order.
      {
        id: 'export-pdf',
        label: 'Export Frames to PDF…',
        palette: { icon: 'download', keywords: ['pdf', 'slides', 'presentation', 'print'] }
      },
      // Records the prototype from a frame, following its After delay chain, as a video.
      {
        id: 'export-video',
        label: 'Export Prototype as Video…',
        palette: {
          icon: 'download',
          keywords: ['video', 'mp4', 'gif', 'webm', 'animation', 'motion', 'record', 'prototype']
        }
      },
      { type: 'separator' },
      { id: 'autosave', label: 'Autosave', checkbox: true, feature: 'local-file' },
      { id: 'close', label: 'Close Tab', shortcut: 'MOD+W' },
      // ⌃Tab on every platform, as in Figma's desktop app, so it is not a MOD shortcut.
      { id: 'previous-tab', label: 'Select Previous Tab', accelerator: 'Ctrl+Shift+Tab' },
      { id: 'next-tab', label: 'Select Next Tab', accelerator: 'Ctrl+Tab' },
      // Windows, Linux, and the browser menu; macOS shows it in the application menu instead.
      { type: 'separator' },
      { ...SETTINGS_MENU_ITEM, handler: 'shell' }
    ]
  },
  {
    label: 'Edit',
    paletteIcon: 'pencil',
    items: [
      {
        id: 'edit.undo',
        label: 'Undo',
        command: 'edit.undo'
      },
      {
        id: 'edit.redo',
        label: 'Redo',
        command: 'edit.redo'
      },
      { type: 'separator' },
      { id: 'copy', label: 'Copy', shortcut: 'MOD+C' },
      { id: 'cut', label: 'Cut', shortcut: 'MOD+X' },
      { id: 'paste', label: 'Paste', shortcut: 'MOD+V' },
      { id: 'paste-to-replace', label: 'Paste to replace', shortcut: 'MOD+SHIFT+R' },
      { id: 'replace-in-instance', label: 'Replace inside instance', shortcut: 'ALT+SHIFT+R' },
      {
        id: 'selection.duplicate',
        label: 'Duplicate',
        command: 'selection.duplicate'
      },
      {
        id: 'selection.delete',
        label: 'Delete',
        command: 'selection.delete'
      },
      { id: 'selection.rename', label: 'Rename Selection…', shortcut: 'MOD+R' },
      { type: 'separator' },
      {
        id: 'selection.selectAll',
        label: 'Select All',
        command: 'selection.selectAll'
      },
      {
        id: 'selection.selectInverse',
        label: 'Select Inverse',
        command: 'selection.selectInverse'
      },
      {
        id: 'find-layers',
        label: 'Find Layers…',
        shortcut: 'MOD+F',
        palette: { keywords: ['search', 'layer', 'name', 'go to'] }
      }
    ]
  },
  {
    label: 'View',
    paletteIcon: 'eye',
    items: [
      {
        id: 'view.zoom100',
        label: 'Zoom to 100%',
        command: 'view.zoom100'
      },
      {
        id: 'view.zoomFit',
        label: 'Zoom to Fit',
        command: 'view.zoomFit'
      },
      {
        id: 'view.zoomSelection',
        label: 'Zoom to Selection',
        command: 'view.zoomSelection'
      },
      { id: 'zoom-in', label: 'Zoom In', shortcut: 'MOD+=' },
      { id: 'zoom-out', label: 'Zoom Out', shortcut: 'MOD+-' },
      // No shortcut here: Z stays with the keymap, where it is spring-loaded and needs the raw
      // key, and a native accelerator would swallow it on the desktop.
      { id: 'view-zoom-tool', label: 'Zoom Tool', palette: { keywords: ['magnifier', 'magnify'] } },
      { type: 'separator' },
      {
        id: 'view.zoomPreviousFrame',
        label: 'Zoom to Previous Frame',
        command: 'view.zoomPreviousFrame'
      },
      { id: 'view.zoomNextFrame', label: 'Zoom to Next Frame', command: 'view.zoomNextFrame' },
      { id: 'view.previousPage', label: 'Previous Page', command: 'view.previousPage' },
      { id: 'view.nextPage', label: 'Next Page', command: 'view.nextPage' },
      { type: 'separator' },
      { id: 'view-split-right', label: 'Split Right' },
      { id: 'view-split-down', label: 'Split Down' },
      { type: 'separator' },
      {
        id: 'variables',
        label: 'Variables…',
        palette: {
          icon: 'variables',
          keywords: ['tokens', 'design tokens', 'css variables', 'collections', 'modes', 'theme']
        }
      },
      { type: 'separator' },
      { id: 'view-rulers', label: 'Rulers', checkbox: true, shortcut: 'SHIFT+R' },
      // Figma documents no shortcut for View › Annotations (Shift+T is the annotation tool).
      { id: 'view-annotations', label: 'Annotations', checkbox: true },
      // Figma's View › Layout grids, showing or hiding every layout grid at once.
      {
        id: 'view-layout-grids',
        label: 'Layout Grids',
        checkbox: true,
        shortcut: 'CTRL+SHIFT+4',
        shortcutMac: 'CTRL+G',
        acceleratorMac: 'Ctrl+G'
      },
      // Figma's View › Pixel grid, shown once zoomed in far enough.
      { id: 'view-pixel-grid', label: 'Pixel Grid', checkbox: true, shortcut: "SHIFT+'" },
      {
        id: 'view-multiplayer-cursors',
        label: 'Multiplayer Cursors',
        checkbox: true,
        shortcut: 'ALT+MOD+\\'
      },
      { id: 'view-comments', label: 'Comments', checkbox: true, shortcut: 'SHIFT+C' },
      { type: 'separator' },
      // The left sidebar's tabs; the sidebar stays as left across documents and sessions.
      { id: 'view-layers-panel', label: 'Layers Panel', checkbox: true, handler: 'shell' },
      { id: 'view-properties-panel', label: 'Design Panel', checkbox: true, handler: 'shell' },
      { type: 'separator' },
      {
        id: 'theme',
        label: 'Theme',
        sub: [
          { id: 'theme-light', label: 'Light', checkbox: true, handler: 'shell' },
          { id: 'theme-dark', label: 'Dark', checkbox: true, handler: 'shell' },
          { id: 'theme-auto', label: 'Auto', checkbox: true, handler: 'shell' }
        ]
      },
      { id: 'language', label: 'Language', target: 'browser' },
      { type: 'separator' },
      {
        id: 'preferences',
        label: 'Preferences',
        sub: [
          {
            id: 'snap-geometry',
            label: 'Snap to Geometry',
            checkbox: true,
            handler: 'shell'
          },
          {
            id: 'snap-objects',
            label: 'Snap to Objects',
            checkbox: true,
            handler: 'shell'
          },
          {
            id: 'snap-pixel-grid',
            label: 'Snap to Pixel Grid',
            checkbox: true,
            shortcut: "MOD+SHIFT+'",
            handler: 'shell'
          }
        ]
      },
      { type: 'separator' },
      { id: 'toggle-ui', label: 'Toggle UI', shortcut: 'MOD+\\' },
      { id: 'toggle-preview', label: 'Preview', shortcut: 'MOD+ALT+↩' },
      { id: 'present', label: 'Present', shortcut: 'MOD+↩', palette: { keywords: ['slides'] } },
      {
        id: 'view-shader-mode',
        label: 'Shader Mode',
        palette: { keywords: ['glsl', 'effect', 'animation', 'play'] },
        // The selection's shader paints enable it, which the native menu cannot follow.
        target: 'browser'
      },
      // The shortcut sheet, which ? also opens; ? is typed differently per layout, so no accelerator.
      { id: 'keyboard-shortcuts', label: 'Keyboard Shortcuts', handler: 'shell' },
      { type: 'separator' },
      { id: 'profiler', label: 'Profiler', checkbox: true, target: 'browser' },
      {
        id: 'dev-tools',
        label: 'Developer Tools',
        accelerator: 'CmdOrCtrl+Alt+I',
        target: 'native'
      }
    ]
  },
  {
    label: 'Object',
    paletteIcon: 'layers',
    items: [
      { id: 'selection.group', label: 'Group Selection', command: 'selection.group' },
      {
        id: 'selection.frameSelection',
        label: 'Frame Selection',
        command: 'selection.frameSelection'
      },
      { id: 'selection.ungroup', label: 'Ungroup Selection', command: 'selection.ungroup' },
      { type: 'separator' },
      {
        id: 'insert-icon',
        label: 'Insert Icon…',
        palette: { keywords: ['iconify', 'symbol', 'glyph', 'lucide'] }
      },
      {
        id: 'insert-script',
        label: 'Insert Script…',
        palette: { keywords: ['code', 'script', 'javascript', 'canvas'] }
      },
      {
        id: 'goodies',
        label: 'Goodies…',
        palette: { keywords: ['styles', 'design systems', 'scripts', 'shaders', 'gallery'] }
      },
      { type: 'separator' },
      {
        id: 'selection.toggleMask',
        label: 'Use as Mask',
        command: 'selection.toggleMask'
      },
      {
        id: 'selection.toggleVisibility',
        label: 'Show/Hide',
        command: 'selection.toggleVisibility'
      },
      {
        id: 'selection.toggleLock',
        label: 'Lock/Unlock',
        command: 'selection.toggleLock'
      },
      { type: 'separator' },
      {
        id: 'selection.flipHorizontal',
        label: 'Flip Horizontal',
        command: 'selection.flipHorizontal'
      },
      {
        id: 'selection.flipVertical',
        label: 'Flip Vertical',
        command: 'selection.flipVertical'
      },
      { type: 'separator' },
      {
        id: 'selection.booleanUnion',
        label: 'Union selection',
        command: 'selection.booleanUnion'
      },
      {
        id: 'selection.booleanSubtract',
        label: 'Subtract selection',
        command: 'selection.booleanSubtract'
      },
      {
        id: 'selection.booleanIntersect',
        label: 'Intersect selection',
        command: 'selection.booleanIntersect'
      },
      {
        id: 'selection.booleanExclude',
        label: 'Exclude selection',
        command: 'selection.booleanExclude'
      },
      { id: 'selection.flatten', label: 'Flatten', command: 'selection.flatten' },
      {
        id: 'selection.outlineText',
        label: 'Outline text',
        command: 'selection.outlineText'
      },
      {
        id: 'selection.outlineStroke',
        label: 'Outline stroke',
        command: 'selection.outlineStroke'
      },
      { type: 'separator' },
      {
        id: 'selection.createComponent',
        label: 'Create Component',
        command: 'selection.createComponent'
      },
      {
        id: 'selection.createComponentSet',
        label: 'Combine as variants',
        command: 'selection.createComponentSet'
      },
      {
        id: 'selection.createInstance',
        label: 'Create Instance',
        command: 'selection.createInstance'
      },
      {
        id: 'selection.createSlot',
        label: 'Create Slot',
        command: 'selection.createSlot'
      },
      {
        id: 'selection.convertToFrame',
        label: 'Convert to Frame',
        command: 'selection.convertToFrame'
      },
      {
        id: 'selection.goToMainComponent',
        label: 'Go to Main Component',
        command: 'selection.goToMainComponent'
      },
      {
        id: 'selection.detachInstance',
        label: 'Detach Instance',
        command: 'selection.detachInstance'
      },
      {
        id: 'selection.pushInstanceOverrides',
        label: 'Push Changes to Main Component',
        command: 'selection.pushInstanceOverrides'
      },
      {
        id: 'selection.resetInstanceOverrides',
        label: 'Reset All Changes',
        command: 'selection.resetInstanceOverrides'
      },
      {
        id: 'selection.detachIcon',
        label: 'Detach Icon',
        command: 'selection.detachIcon'
      },
      { type: 'separator' },
      {
        id: 'selection.moveToPage',
        label: 'Move to Page',
        command: 'selection.moveToPage',
        target: 'browser'
      },
      {
        id: 'selection.bringForward',
        label: 'Bring Forward',
        command: 'selection.bringForward'
      },
      {
        id: 'selection.bringToFront',
        label: 'Bring to Front',
        command: 'selection.bringToFront'
      },
      {
        id: 'selection.sendBackward',
        label: 'Send Backward',
        command: 'selection.sendBackward'
      },
      {
        id: 'selection.sendToBack',
        label: 'Send to Back',
        command: 'selection.sendToBack'
      }
    ]
  },
  {
    label: 'Text',
    paletteIcon: 'type',
    items: [
      { id: 'text.bold', label: 'Bold', shortcut: 'MOD+B' },
      { id: 'text.italic', label: 'Italic', shortcut: 'MOD+I' },
      { id: 'text.underline', label: 'Underline', shortcut: 'MOD+U' },
      { type: 'separator' },
      // The selected texts enable it, which the native menu cannot follow.
      {
        id: 'text-add-link',
        label: 'Add Link',
        palette: { keywords: ['hyperlink', 'url'] },
        target: 'browser'
      }
    ]
  },
  {
    label: 'Arrange',
    paletteIcon: 'layers',
    items: [
      {
        id: 'selection.wrapInAutoLayout',
        label: 'Wrap in Auto Layout',
        command: 'selection.wrapInAutoLayout'
      },
      // Figma's Remove auto layout, on every selected frame at once.
      {
        id: 'remove-auto-layout',
        label: 'Remove Auto Layout',
        shortcut: REMOVE_AUTO_LAYOUT_SHORTCUT
      },
      { type: 'separator' },
      { id: 'arrange.align-left', label: 'Align Left', shortcut: 'ALT+A' },
      { id: 'arrange.align-center', label: 'Align Center', shortcut: 'ALT+H' },
      { id: 'arrange.align-right', label: 'Align Right', shortcut: 'ALT+D' },
      { type: 'separator' },
      { id: 'arrange.align-top', label: 'Align Top', shortcut: 'ALT+W' },
      { id: 'arrange.align-middle', label: 'Align Middle', shortcut: 'ALT+V' },
      { id: 'arrange.align-bottom', label: 'Align Bottom', shortcut: 'ALT+S' },
      { type: 'separator' },
      {
        id: 'selection.distributeHorizontal',
        label: 'Distribute Horizontal Spacing',
        command: 'selection.distributeHorizontal'
      },
      {
        id: 'selection.distributeVertical',
        label: 'Distribute Vertical Spacing',
        command: 'selection.distributeVertical'
      },
      { type: 'separator' },
      { id: 'selection.tidyUp', label: 'Tidy Up', command: 'selection.tidyUp' },
      {
        id: 'selection.packHorizontal',
        label: 'Pack Horizontal',
        command: 'selection.packHorizontal'
      },
      { id: 'selection.packVertical', label: 'Pack Vertical', command: 'selection.packVertical' },
      {
        id: 'arrange-layout',
        label: 'Auto Arrange',
        sub: [
          {
            id: 'selection.arrangeSpread',
            label: 'Spread Apart',
            command: 'selection.arrangeSpread'
          },
          {
            id: 'selection.arrangeCompact',
            label: 'Spread and Compact',
            command: 'selection.arrangeCompact'
          },
          {
            id: 'selection.arrangePack',
            label: 'Pack into Rows',
            command: 'selection.arrangePack'
          },
          { type: 'separator' },
          {
            id: 'selection.arrangeFlowDown',
            label: 'Flow, Top to Bottom',
            command: 'selection.arrangeFlowDown'
          },
          {
            id: 'selection.arrangeFlowRight',
            label: 'Flow, Left to Right',
            command: 'selection.arrangeFlowRight'
          },
          {
            id: 'selection.arrangeTreeDown',
            label: 'Tree, Top to Bottom',
            command: 'selection.arrangeTreeDown'
          },
          {
            id: 'selection.arrangeTreeRight',
            label: 'Tree, Left to Right',
            command: 'selection.arrangeTreeRight'
          },
          {
            id: 'selection.arrangeRadial',
            label: 'Radial Map',
            command: 'selection.arrangeRadial'
          },
          { id: 'selection.arrangeNetwork', label: 'Network', command: 'selection.arrangeNetwork' }
        ]
      }
    ]
  },
  {
    // The desktop app's Help menu; macOS shows these in the application menu instead.
    label: 'Help',
    target: 'native',
    items: [
      { ...CHECK_UPDATES_MENU_ITEM, handler: 'shell' },
      { type: 'separator' },
      ABOUT_MENU_ITEM
    ]
  }
] satisfies AppMenuGroupSchema[]

/**
 * Custom entries in the macOS application menu.
 *
 * Placement stays in Rust because the OS-predefined items (About, Services, Hide)
 * sit between them. Only the labels and accelerators are shared here.
 */
export const APP_MENU_APP_ITEMS = [
  ABOUT_MENU_ITEM,
  CHECK_UPDATES_MENU_ITEM,
  SETTINGS_MENU_ITEM,
  { id: 'quit', label: 'Quit Pairdraw', shortcut: 'MOD+Q' }
] satisfies AppMenuActionItem[]
