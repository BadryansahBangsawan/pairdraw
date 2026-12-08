import { useLocalStorage } from '@vueuse/core'
import { uniq } from 'es-toolkit'
import * as v from 'valibot'
import { toRaw } from 'vue'

import { DEFAULT_SNAPPING_PREFERENCES, type SnappingPreferences } from '@pairdraw/core'
import { COMMENT_SORTS, type CommentSort } from '@pairdraw/scene-graph/comments'

import { DEFAULT_AGENT_STEPS, resolveAgentStepLimit } from '@/app/ai/reply/step-limit'
import {
  DEFAULT_TOOLBAR_LAYOUT,
  normalizeToolbarLayout,
  type ToolbarLayout
} from '@/app/editor/toolbar/layout'
import { DEFAULT_RECENT_FILES_LIMIT } from '@/app/recent-files/limit'
import { recentFilesLimitSchema } from '@/app/recent-files/schema'
import { DEFAULT_ACCENT } from '@/app/shell/accent/palette'
import { accentPreferenceSchema, type AccentPreference } from '@/app/shell/accent/schema'

import { nudgeDistanceSchema } from './schema'

export const ANIMATION_PREFERENCES = ['system', 'off'] as const
export type AnimationPreference = (typeof ANIMATION_PREFERENCES)[number]

export const REASONING_DISPLAYS = ['collapsed', 'while-thinking', 'expanded'] as const
export type ReasoningDisplay = (typeof REASONING_DISPLAYS)[number]

export const CHANGE_PREVIEW_SIZES = ['off', 'small', 'medium', 'large'] as const
/** How large the before/after images kept for each AI edit are; `off` keeps only the JSX diff. */
export type ChangePreviewSize = (typeof CHANGE_PREVIEW_SIZES)[number]

export const CANVAS_RENDERING_MODES = ['retained', 'tiled'] as const
export type CanvasRenderingMode = (typeof CANVAS_RENDERING_MODES)[number]

/** Multipliers for how far each wheel or pinch event zooms the canvas; 1 is Figma's rate. */
export const ZOOM_SPEEDS = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2] as const
export type ZoomSpeed = (typeof ZOOM_SPEEDS)[number]

/** How far the arrow keys move the selection: `small` alone, `large` with Shift. */
export interface NudgePreferences {
  small: number
  large: number
}

export const DESIGN_CHECK_PRESETS = ['recommended', 'strict', 'accessibility'] as const
export type DesignCheckPreset = (typeof DESIGN_CHECK_PRESETS)[number]

export interface DesignCheckPreferences {
  preset: DesignCheckPreset
  /** Rules turned off on top of the preset. */
  disabledRules: string[]
}

export interface CommentPreferences {
  /** Pins on the canvas outside the Comment tool; View → Comments, Shift+C. */
  showOnCanvas: boolean
  /** The comments list and the canvas also show resolved threads. */
  showResolved: boolean
  /** The comments list shows only the current page's threads. */
  onlyPage: boolean
  /** The comments list shows only threads you started or replied to. */
  onlyMine: boolean
  sort: CommentSort
}

/** Whether guided AI setup was offered and finished or skipped. */
const AI_SETUP_STATES = ['pending', 'done'] as const
export type AISetupState = (typeof AI_SETUP_STATES)[number]

/** Which events send a system notification while Pairdraw is out of view. */
export interface NotificationPreferences {
  /** An agent waits on a permission request. */
  agentNeedsInput: boolean
  /** An AI reply finished. */
  agentFinished: boolean
  /** An AI reply ended with an error. */
  agentFailed: boolean
}

/** How the person's Design instructions meet Pairdraw's: added after them, or in their place. */
const DESIGN_PROMPT_MODES = ['add', 'replace'] as const
export type DesignPromptMode = (typeof DESIGN_PROMPT_MODES)[number]

/**
 * The prompts the person wrote in place of Pairdraw's; null keeps the built-in one. The Design
 * prompt is plain Markdown, which adds to the built-in instructions or replaces them; the others
 * are Knap templates (`src/app/ai/prompts/`). No credentials live here: keys stay in the
 * credential store, and a prompt holds only instructions.
 */
export interface PromptPreferences {
  review: string | null
  title: string | null
  summary: string | null
  design: { mode: DesignPromptMode; text: string }
}

export interface AppPreferences {
  appearance: { animations: AnimationPreference; accent: AccentPreference }
  chat: {
    reasoningDisplay: ReasoningDisplay
    maxAgentSteps: number
    changePreviewSize: ChangePreviewSize
    /** Whether the view follows our AI agents while they work. */
    followAgents: boolean
    /** Whether the chat column beside the properties panel is open. */
    columnOpen: boolean
    /** Whether the canvas offers a prompt for the AI chat while the chat column is closed. */
    canvasPrompt: boolean
    /** Whether layers an agent adds trace in and the frames it works in shimmer. */
    animateEdits: boolean
    /** Whether every agent's permission request is allowed without asking the person. */
    alwaysAllow: boolean
    /** Whether a reply that changed top-level frames shows their before and after renders. */
    turnRenders: boolean
    /** Whether a long chat is compacted into a summary before the context fills up. */
    compactAutomatically: boolean
    /** Whether the chat shows each reply's token usage and the conversation's running cost. */
    showTokenUsage: boolean
  }
  files: {
    recentLimit: number
    /** Whether a document with a writable source saves its edits after a pause; the menu's opt-out. */
    autosave: boolean
  }
  version: 1
  recovery: {
    enabled: boolean
  }
  editing: {
    snapping: SnappingPreferences
    nudge: NudgePreferences
  }
  navigation: {
    zoomSpeed: ZoomSpeed
    /** A mouse wheel zooms without Ctrl or Cmd; Shift+wheel still pans. */
    wheelZoom: boolean
    /** Wheel zoom goes the other way; a trackpad pinch keeps its direction. */
    invertZoom: boolean
  }
  rendering: {
    canvasMode: CanvasRenderingMode
    /**
     * Ultralight mode: tiled rendering, no animations, cheaper effects, and at most one device
     * pixel per CSS pixel, for slow or battery-powered machines.
     */
    ultralight: boolean
  }
  /** What the canvas shows, kept across documents and sessions. */
  view: {
    /** The pixel grid when zoomed in close; View → Pixel grid, Shift+'. */
    pixelGrid: boolean
    /** Every layout grid on frames; View → Layout Grids, Ctrl+Shift+4 or Control+G. */
    layoutGrids: boolean
  }
  /** Which side panels of the desktop editor are open. */
  workspace: {
    layersOpen: boolean
  }
  designCheck: DesignCheckPreferences
  comments: CommentPreferences
  toolbar: ToolbarLayout
  onboarding: {
    aiSetup: AISetupState
  }
  prompts: PromptPreferences
  notifications: NotificationPreferences
}

export const DEFAULT_APP_PREFERENCES: Readonly<AppPreferences> = {
  appearance: { animations: 'system', accent: { ...DEFAULT_ACCENT } },
  chat: {
    reasoningDisplay: 'collapsed',
    maxAgentSteps: DEFAULT_AGENT_STEPS,
    changePreviewSize: 'medium',
    followAgents: true,
    columnOpen: false,
    // The canvas carries a prompt while the chat column is closed; Settings → AI turns it off.
    canvasPrompt: true,
    // Edits play on the canvas unless the app's motion is off; Settings → AI turns them off.
    animateEdits: true,
    // Coding agents ask before they run commands or change files until the person turns this on.
    alwaysAllow: false,
    // A reply shows the frames it changed, in small before and after renders, unless turned off.
    turnRenders: true,
    // A long chat summarizes itself before the window fills; Settings → AI turns it off.
    compactAutomatically: true,
    // The token and cost meter shows by default; Settings → AI turns it off.
    showTokenUsage: true
  },
  // A design saves itself once its tab has a writable source; File → Autosave turns it off.
  files: { recentLimit: DEFAULT_RECENT_FILES_LIMIT, autosave: true },
  version: 1,
  recovery: { enabled: true },
  editing: {
    snapping: { ...DEFAULT_SNAPPING_PREFERENCES },
    nudge: { small: 1, large: 10 }
  },
  navigation: { zoomSpeed: 1, wheelZoom: false, invertZoom: false },
  rendering: { canvasMode: 'retained', ultralight: false },
  view: { pixelGrid: true, layoutGrids: true },
  // The canvas starts on its own: the sidebar opens from its toggle, on the view the person left.
  workspace: { layersOpen: false },
  designCheck: { preset: 'recommended', disabledRules: [] },
  comments: {
    showOnCanvas: true,
    showResolved: false,
    onlyPage: false,
    onlyMine: false,
    sort: 'newest'
  },
  toolbar: structuredClone(DEFAULT_TOOLBAR_LAYOUT),
  onboarding: { aiSetup: 'pending' },
  notifications: { agentNeedsInput: true, agentFinished: false, agentFailed: false },
  prompts: { review: null, title: null, summary: null, design: { mode: 'add', text: '' } }
}

const STORAGE_KEY = 'pairdraw:preferences:v1'

/** Keys earlier builds stored that this build removed; every other unknown key is kept for newer builds. */
const REMOVED_KEYS = {
  root: ['sharing'],
  chat: ['approveActions'],
  designCheck: ['showOnCanvas']
} as const

/**
 * An object whose fields each fall back to their default, and that is all defaults when absent.
 * Keys it does not know stay, so a save here keeps what a newer build stored, except `removed`.
 */
function section<TEntries extends v.ObjectEntries>(
  entries: TEntries,
  removed: readonly string[] = []
) {
  const schema = v.pipe(
    v.looseObject(entries),
    v.transform((value) => {
      for (const key of removed) Reflect.deleteProperty(value, key)
      return value
    })
  )
  return v.fallback(schema, () => v.parse(schema, {}))
}

const defaults = DEFAULT_APP_PREFERENCES
const snapping = defaults.editing.snapping
const nudge = defaults.editing.nudge

/** Stored preferences, read field by field so one bad value keeps the rest. */
const appPreferencesSchema = section(
  {
    appearance: section({
      animations: v.fallback(v.picklist(ANIMATION_PREFERENCES), defaults.appearance.animations),
      accent: v.fallback(accentPreferenceSchema, () => ({ ...DEFAULT_ACCENT }))
    }),
    chat: section(
      {
        reasoningDisplay: v.fallback(
          v.picklist(REASONING_DISPLAYS),
          defaults.chat.reasoningDisplay
        ),
        maxAgentSteps: v.fallback(
          v.pipe(v.unknown(), v.transform(resolveAgentStepLimit)),
          defaults.chat.maxAgentSteps
        ),
        changePreviewSize: v.fallback(
          v.picklist(CHANGE_PREVIEW_SIZES),
          defaults.chat.changePreviewSize
        ),
        followAgents: v.fallback(v.boolean(), defaults.chat.followAgents),
        columnOpen: v.fallback(v.boolean(), defaults.chat.columnOpen),
        canvasPrompt: v.fallback(v.boolean(), defaults.chat.canvasPrompt),
        animateEdits: v.fallback(v.boolean(), defaults.chat.animateEdits),
        alwaysAllow: v.fallback(v.boolean(), defaults.chat.alwaysAllow),
        turnRenders: v.fallback(v.boolean(), defaults.chat.turnRenders),
        compactAutomatically: v.fallback(v.boolean(), defaults.chat.compactAutomatically),
        showTokenUsage: v.fallback(v.boolean(), defaults.chat.showTokenUsage)
      },
      REMOVED_KEYS.chat
    ),
    files: section({
      recentLimit: v.fallback(recentFilesLimitSchema, defaults.files.recentLimit),
      autosave: v.fallback(v.boolean(), defaults.files.autosave)
    }),
    version: v.fallback(v.literal(1), 1),
    recovery: section({ enabled: v.fallback(v.boolean(), defaults.recovery.enabled) }),
    editing: section({
      snapping: section({
        geometry: v.fallback(v.boolean(), snapping.geometry),
        objects: v.fallback(v.boolean(), snapping.objects),
        pixelGrid: v.fallback(v.boolean(), snapping.pixelGrid),
        halfPixel: v.fallback(v.boolean(), snapping.halfPixel ?? false)
      }),
      nudge: section({
        small: v.fallback(nudgeDistanceSchema, nudge.small),
        large: v.fallback(nudgeDistanceSchema, nudge.large)
      })
    }),
    navigation: section({
      zoomSpeed: v.fallback(v.picklist(ZOOM_SPEEDS), defaults.navigation.zoomSpeed),
      wheelZoom: v.fallback(v.boolean(), defaults.navigation.wheelZoom),
      invertZoom: v.fallback(v.boolean(), defaults.navigation.invertZoom)
    }),
    rendering: section({
      canvasMode: v.fallback(v.picklist(CANVAS_RENDERING_MODES), defaults.rendering.canvasMode),
      ultralight: v.fallback(v.boolean(), defaults.rendering.ultralight)
    }),
    view: section({
      pixelGrid: v.fallback(v.boolean(), defaults.view.pixelGrid),
      layoutGrids: v.fallback(v.boolean(), defaults.view.layoutGrids)
    }),
    workspace: section(
      {
        layersOpen: v.fallback(v.boolean(), defaults.workspace.layersOpen)
      },
      ['propertiesOpen']
    ),
    designCheck: section(
      {
        preset: v.fallback(v.picklist(DESIGN_CHECK_PRESETS), defaults.designCheck.preset),
        disabledRules: v.fallback(
          v.pipe(
            v.array(v.unknown()),
            v.transform((rules) => uniq(rules.filter((rule) => typeof rule === 'string')))
          ),
          () => []
        )
      },
      REMOVED_KEYS.designCheck
    ),
    comments: section({
      showOnCanvas: v.fallback(v.boolean(), defaults.comments.showOnCanvas),
      showResolved: v.fallback(v.boolean(), defaults.comments.showResolved),
      onlyPage: v.fallback(v.boolean(), defaults.comments.onlyPage),
      onlyMine: v.fallback(v.boolean(), defaults.comments.onlyMine),
      sort: v.fallback(v.picklist(COMMENT_SORTS), defaults.comments.sort)
    }),
    toolbar: v.fallback(
      v.pipe(
        v.looseObject({
          groups: v.fallback(v.array(v.array(v.unknown())), () =>
            structuredClone(DEFAULT_TOOLBAR_LAYOUT.groups)
          ),
          hidden: v.fallback(v.array(v.unknown()), () => [])
        }),
        v.transform(({ groups, hidden, ...extra }) => ({
          ...extra,
          ...normalizeToolbarLayout(groups, hidden)
        }))
      ),
      () => structuredClone(DEFAULT_TOOLBAR_LAYOUT)
    ),
    onboarding: section({
      aiSetup: v.fallback(v.picklist(AI_SETUP_STATES), defaults.onboarding.aiSetup)
    }),
    notifications: section({
      agentNeedsInput: v.fallback(v.boolean(), defaults.notifications.agentNeedsInput),
      agentFinished: v.fallback(v.boolean(), defaults.notifications.agentFinished),
      agentFailed: v.fallback(v.boolean(), defaults.notifications.agentFailed)
    }),
    prompts: section({
      review: v.fallback(v.nullable(v.string()), null),
      title: v.fallback(v.nullable(v.string()), null),
      summary: v.fallback(v.nullable(v.string()), null),
      design: section({
        mode: v.fallback(v.picklist(DESIGN_PROMPT_MODES), defaults.prompts.design.mode),
        text: v.fallback(v.string(), defaults.prompts.design.text)
      })
    })
  },
  REMOVED_KEYS.root
)

const storedAppPreferencesSchema = v.fallback(
  v.pipe(v.string(), v.parseJson(), appPreferencesSchema),
  () => v.parse(appPreferencesSchema, {})
)

/** Reads stored preferences, keeping every valid field and defaulting the rest. */
export function parseAppPreferences(value: unknown): AppPreferences {
  return v.parse(appPreferencesSchema, value)
}

/** Reads stored preferences JSON, keeping every valid field and defaulting the rest. */
export function readStoredAppPreferences(raw: string): AppPreferences {
  return v.parse(storedAppPreferencesSchema, raw)
}

export function createAppPreferences(targetWindow?: Window) {
  return useLocalStorage<AppPreferences>(STORAGE_KEY, structuredClone(DEFAULT_APP_PREFERENCES), {
    window: targetWindow,
    serializer: {
      read: readStoredAppPreferences,
      write: (preferences) => JSON.stringify(preferences)
    }
  })
}

export const appPreferences = createAppPreferences()

export function updateAnimationPreference(animations: AnimationPreference): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    appearance: { ...toRaw(preferences.appearance), animations }
  }
}

export function updateAccentPreference(accent: AccentPreference): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    appearance: { ...toRaw(preferences.appearance), accent: { ...toRaw(accent) } }
  }
}

export function updateFilesAutosave(autosave: boolean): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    files: { ...toRaw(preferences.files), autosave }
  }
}

export function updateRecoveryEnabled(enabled: boolean): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    recovery: { ...toRaw(preferences.recovery), enabled }
  }
}

export function updateAISetupState(aiSetup: AISetupState): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    onboarding: { ...toRaw(preferences.onboarding), aiSetup }
  }
}

export function updateNotificationPreferences(changes: Partial<NotificationPreferences>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    notifications: { ...toRaw(preferences.notifications), ...changes }
  }
}

export function updatePromptPreferences(changes: Partial<PromptPreferences>): void {
  // Raw, so the stored value holds plain objects rather than reactive views of them.
  const current = toRaw(appPreferences.value)
  const prompts = toRaw(current.prompts)
  const design = changes.design ?? prompts.design
  appPreferences.value = {
    ...current,
    prompts: { ...prompts, ...changes, design: { ...toRaw(design) } }
  }
}

export function updateCanvasRenderingMode(canvasMode: CanvasRenderingMode): void {
  updateRenderingPreferences({ canvasMode })
}

export function updateRenderingPreferences(changes: Partial<AppPreferences['rendering']>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    rendering: { ...toRaw(preferences.rendering), ...changes }
  }
}

export function updateZoomSpeed(zoomSpeed: ZoomSpeed): void {
  updateNavigationPreferences({ zoomSpeed })
}

export function updateNavigationPreferences(changes: Partial<AppPreferences['navigation']>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    navigation: { ...toRaw(preferences.navigation), ...changes }
  }
}

export function updateNudgePreferences(changes: Partial<NudgePreferences>): void {
  const preferences = toRaw(appPreferences.value)
  const editing = toRaw(preferences.editing)
  appPreferences.value = {
    ...preferences,
    editing: {
      ...editing,
      nudge: { ...toRaw(editing.nudge), ...changes }
    }
  }
}

export function updateViewPreferences(changes: Partial<AppPreferences['view']>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    view: { ...toRaw(preferences.view), ...changes }
  }
}

export function updateWorkspacePreferences(changes: Partial<AppPreferences['workspace']>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    workspace: { ...toRaw(preferences.workspace), ...changes }
  }
}

export function updateSnappingPreferences(changes: Partial<SnappingPreferences>): void {
  const preferences = toRaw(appPreferences.value)
  const editing = toRaw(preferences.editing)
  appPreferences.value = {
    ...preferences,
    editing: {
      ...editing,
      snapping: {
        ...toRaw(editing.snapping),
        ...changes
      }
    }
  }
}

export function updateDesignCheckPreferences(changes: Partial<DesignCheckPreferences>): void {
  const preferences = toRaw(appPreferences.value)
  const designCheck = toRaw(preferences.designCheck)
  appPreferences.value = {
    ...preferences,
    designCheck: {
      ...designCheck,
      ...changes,
      disabledRules: [...toRaw(changes.disabledRules ?? designCheck.disabledRules)]
    }
  }
}

export function updateCommentPreferences(changes: Partial<CommentPreferences>): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    comments: { ...toRaw(preferences.comments), ...changes }
  }
}

/** Copies a toolbar's data out of Vue's proxies, including keys a newer build saved. */
function toRawToolbar(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(toRawToolbar)
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value).map(([key, entry]) => [key, toRawToolbar(entry)])
    )
  }
  return value
}

export function updateToolbarLayout(toolbar: ToolbarLayout): void {
  const preferences = toRaw(appPreferences.value)
  appPreferences.value = {
    ...preferences,
    toolbar: {
      ...toRaw(preferences.toolbar),
      ...(toRawToolbar(toRaw(toolbar)) as ToolbarLayout)
    }
  }
}
