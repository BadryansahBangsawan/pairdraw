# UI inventory for the native app (milestone 4)

From lane U0I (2026-12-19), read-only research over the TS app at `003ed1ce49`. The lead checked all 632 `path:line` citations by script (every file exists and every line is in range) and the 292 cited i18n keys against `packages/vue/src/i18n/messages` (2 misses are code expressions, not keys). Labels are i18n keys; their English text lives in that catalog.


Status: complete. Read-only lane; only this file was written. Sections 1-6 filled; all `path:line` citations checked by script (717 citations, 0 bad).

Sources read: `rust/MAP.md` ("Out of scope"), `docs/specs/rust-native-ui.md`, ADR-002…ADR-008 and ADR-060/061 in `rust/DECISIONS.md`, `rust/parity/flows.md`, `src/`, `packages/vue`, `src/app/shell/menu/schema.ts`, `src/app/shell/keyboard/`.

## 1. Screens and panels

Kept surfaces only; dropped/postponed ones are listed after the tables with the ADR that removes them.

### 1.1 Screens and main panels

| Screen / panel | Vue component | Parent (file:line) | Slice | Key children / notes |
|---|---|---|---|---|
| App root | `src/App.vue` | root, template `src/App.vue:88-111` | U1 | `AppShell`, `RouterView`, global dialogs (`:94-107`), `AppToaster` (`:108`); hosts teleport target for editor actions |
| App shell wrapper | `src/components/shell/AppShell.vue` | `src/App.vue:91-93` | U1 | hooks only (`useShellMenu`, `useExternalLinks`), renders slot |
| Workspace view | `src/views/WorkspaceView.vue` | `src/App.vue:92` | U1 | screen router: `ShellTopBar` (`:322`), `HomeWorkspace` (`:325`), `EditorWorkspace` (`:327-331`), `CommandPalette` (`:317`), `FindLayersDialog` (`:318`), `ImageAIPromptDialog` (`:320`), `ShortcutSheetHost` (`:321`), banners (`:314-315,324`) |
| Top bar | `src/components/shell/ShellTopBar.vue` | `src/views/WorkspaceView.vue:322` | U1 | brand / `AppMenu` (`:35-44`), `TabBar` (`:45`), teleported document actions slot (`:47`) |
| Browser app menu | `src/components/shell/AppMenu.vue` | `src/components/shell/ShellTopBar.vue:35` | U1 | brand dropdown listing `APP_MENU_SCHEMA` groups; desktop uses native menu (`src/components/shell/AppMenu.vue:42-45`) |
| Tab bar | `src/components/TabBar.vue` | `src/components/shell/ShellTopBar.vue:45` | U1 | tabs, rename input, dirty dot, close button, overflow scroll button, new-tab `+` (`:94-193`) |
| Home screen | `src/components/home/HomeWorkspace.vue` | `src/views/WorkspaceView.vue:325` | U1 | `HomePromptComposer`, `HomeImportCards`, `HomeLocationTabs`, `HomeLocationMenu`, `HomeSearchActions`, `HomeRecentHeader`, `RecentFilesSection`, `DraftsSection`, `StorageWorkspaceSection`, `DesignSystemsSection` (`:318-437`) |
| Home prompt composer | `src/components/home/HomePromptComposer.vue` | `src/components/home/HomeWorkspace.vue:319-325` | U1 | prompt input for AI creation (`:36-74`); AI chat dropped ADR-002, non-AI creation stays |
| Home import cards | `src/components/home/HomeImportCards.vue` | `src/components/home/HomeWorkspace.vue:326-332` | U1/U6 | Figma import, browser import, screenshot card (`:33-69`) |
| Home location tabs | `src/components/home/HomeLocationTabs.vue` | `src/components/home/HomeWorkspace.vue:333-355` | U1 | Recent / Drafts / Design systems tabs (`:23-59`) |
| Home location menu | `src/components/home/sidebar/HomeLocationMenu.vue` | `src/components/home/HomeWorkspace.vue:335-345` | U1 | places sidebar (cloud/storage/workspaces) |
| Home recent header | `src/components/home/recent/HomeRecentHeader.vue` | `src/components/home/HomeWorkspace.vue:381-389` | U1 | title, search, sort, grid/list, Open, New design (`:44-114`) |
| Home recent list | `src/components/home/recent/RecentFilesSection.vue` | `src/components/home/HomeWorkspace.vue:394-403` | U1 | grid/list of `DocumentEntry`, selection bar Open/Remove (`:99-103`), document delete dialog |
| Home drafts | `src/components/home/drafts/DraftsSection.vue` | `src/components/home/HomeWorkspace.vue:419-428` | U5 | drafts list, Open/Delete (`:142-146`), `DraftDeleteDialog` |
| Home storage | `src/components/home/storage/StorageWorkspaceSection.vue` | `src/components/home/HomeWorkspace.vue:405-417` | U5 | storage documents, Open/Delete (`:146-150`), retry/refresh |
| Home design systems | `src/components/home/design-systems/DesignSystemsSection.vue` | `src/components/home/HomeWorkspace.vue:430-435` | U9 | published libraries list, refresh (`:70-114`) |
| Home document entry | `src/components/home/document/DocumentEntry.vue` | `src/components/home/recent/RecentFilesSection.vue` | U1 | grid/list card button (`src/components/home/document/DocumentEntry.vue:119-126`), actions menu (`:167-170`) |
| Editor workspace | `src/components/editor/EditorWorkspace.vue` | `src/views/WorkspaceView.vue:327-331` | U2/U3 | splitter: `LayersPanel` (`:143`), `CanvasSplitRoot` (`:155`), `EditorToolbar` (`:159`), `ZoomDropdown` (`:161`), `WorkspacePill` (`:225-240`), dialogs (`:251-256`) |
| Left sidebar | `src/components/LayersPanel.vue` | `src/components/editor/EditorWorkspace.vue:143` | U3 | segmented tabs Layers/Assets/Slides/Design (`:43-48,68-80`); Layers = `PagesPanel` + `LayerTree` (`:85-108`), Design = `PropertiesPanel` (`:84`), Assets = `AssetsPanel` (`:82`) |
| Pages panel | `src/components/PagesPanel.vue` | `src/components/LayersPanel.vue:97` | U3 | page header + add page (`:122-127`), page rows (`:134-210`) |
| Layer tree | `src/components/LayerTree/LayerTree.vue` | `src/components/LayersPanel.vue:106` | U3 | rows (`LayerTreeNodeRow.vue`), lock/show actions (`LayerTreeActions.vue`), rename row (`LayerTreeRenameRow.vue`) |
| Assets panel | `src/components/assets-panel/AssetsPanel.vue` | `src/components/LayersPanel.vue:82` | U4/U9 | search (`:351`), manage libraries (`:359`), view toggle (`:372-374`), asset grid/list (`:393-455`) |
| Properties panel | `src/components/PropertiesPanel.vue` | `src/components/LayersPanel.vue:84` | U3 | Design / Code / Lint tabs (`:53-91`); `CommentsPanel` when comment tool (`:52`); cloud version history dropped |
| Design panel | `src/components/DesignPanel.vue` | `src/components/PropertiesPanel.vue:53-95` (design tab) | U3 | frame presets (`:159-164`), scale panel (`:166-172`), multi-selection sections (`:174-214`), single-selection sections (`:216-397`), empty document sections (`:399-410`) |
| Code panel | `src/components/CodePanel.vue` | `src/components/PropertiesPanel.vue:67-69` (code tab) | U6 | static HTML/CSS/JSX view (ADR-008): source/styling (`:463-478`), copy JSX ref (`:488-489`), copy/export (`:587-597`) |
| Design check (Lint) panel | `src/components/design-check/DesignCheckPanel.vue` | `src/components/PropertiesPanel.vue:72-88` (lint tab) | U3/U4 | scope control (`:69`), rules menu (`src/components/design-check/DesignCheckRulesMenu.vue:44`), severity filters (`src/components/design-check/SeverityFilters.vue:40-52`), issue list |
| Comments panel | `src/components/comments/CommentsPanel.vue` | `src/components/PropertiesPanel.vue:52` | U4 | header actions (`:94-103`), search (`:155-156`), list (`:167-194`); pins in `CommentsLayer.vue` |
| Canvas split root | `src/components/canvas/CanvasSplitRoot.vue` | `src/components/editor/EditorWorkspace.vue:155` | U2 | renders split panes (`src/components/canvas/CanvasSplitNode.vue:32` -> `EditorCanvas`) |
| Canvas pane header | `src/components/canvas/CanvasPaneHeader.vue` | `src/components/canvas/CanvasSplitNode.vue` | U2 | page name, zoom %, split menu (`src/components/canvas/CanvasPaneHeader.vue:51-97`); split tree math `src/app/editor/panes/split-tree.ts:43` |
| Canvas surface | `src/components/EditorCanvas.vue` | `src/components/canvas/CanvasSplitNode.vue:32` | U2 | Skia/CanvasKit surface, overlays, pointer/keyboard input |
| Canvas context menu | `src/components/canvas/CanvasMenu.vue` | `EditorCanvas` context-menu trigger | U2 | context menu items copy/cut/paste/... (`src/components/canvas/CanvasMenu.vue:84-200`) |
| Toolbar | `src/components/toolbar/EditorToolbar.vue` | `src/components/editor/EditorWorkspace.vue:159` | U2 | `src/components/toolbar/DesktopToolbar.vue:65-...` (`ToolButton`, `ToolFlyout`, `ShapeToolButton`, `ToolbarActionGroup`, `ToolbarContextMenu`, `ToolbarPlaceImageButton`), layers toggle (`:91-103`), shortcut sheet button (`:114`); `MobileToolbar` dropped |
| Zoom dropdown | `src/components/editor/ZoomDropdown.vue` | `src/components/editor/EditorWorkspace.vue:161` | U2 | zoom % trigger (`:105-112`), input, zoom in/out/fit, presets, pixel grid toggle (`:114-175`) |
| Workspace pill | `src/components/editor/WorkspacePill.vue` | `src/components/editor/EditorWorkspace.vue:225-240` | U1/U2 | collapsed-UI Show UI button (`:38-46`), preview pill reset/leave (`:47-65`) |
| Top-bar document actions | `src/components/editor/EditorWorkspaceTopBarActions.vue` | teleported to `ShellTopBar` (`src/components/editor/EditorWorkspace.vue:202-204`) | U1/U2 | AI chat toggle (dropped ADR-002), Goodies (dropped ADR-006), Preview, Present (dropped ADR-007), Settings |
| Save failure banner | `src/components/editor/EditorWorkspaceSaveFailure.vue` | `src/components/editor/EditorWorkspace.vue:156` | U5 | save error alert + Save As / Settings actions (`:33-40`) |
| Font status banner | `src/components/font-status/FontStatusBanner.vue` | `src/views/WorkspaceView.vue:324` | U3/U5 | missing/replaced fonts issues, toggle/replace/retry (`:21-79`) |
| Color space banner | `src/components/canvas/ColorSpaceBanner.vue` | `src/views/WorkspaceView.vue:315` | U2 | document color-space warning |
| File API banner | `src/components/FileApiBanner.vue` | `src/views/WorkspaceView.vue:314` | U5 | File System Access fallback notice |
| Canvas label editor | `src/components/canvas/labels/CanvasLabelEditor.vue` | canvas overlay | U2 | inline layer name input (`src/components/canvas/labels/CanvasLabelEditor.vue:77`) |
| Text link editor | `src/components/canvas/links/TextLinkEditor.vue`, `src/components/canvas/links/TextLinkForm.vue` | canvas overlay | U2 | link popover (`src/components/canvas/links/TextLinkEditor.vue:130`), address/open/remove/apply (`src/components/canvas/links/TextLinkForm.vue:79-99`) |
| Preparation indicator | `src/components/preparation/tab/PreparationIndicator.vue` | `src/components/TabBar.vue:138` | U1 | progressbar while a document loads (`:20-24`) |
| Toaster | `src/components/shell/AppToaster.vue` | `src/App.vue:108` | U1 | `src/components/ui/feedback/AppToast.vue:71-94` notifications, copy/close buttons, progress |
| Loading screen | `src/components/shell/LoadingScreen.vue` | `src/views/WorkspaceView.vue:332` | U1 | shown while a link opens |

### 1.2 Dialogs, popovers and overlays kept

| Dialog / popover | Vue component | Parent (file:line) | Slice | Notes |
|---|---|---|---|---|
| Settings | `src/components/settings/SettingsDialog.vue` | `src/App.vue:94` | U1 | sidebar sections (`:78-109`), mobile select (`:171-179`), content tabs (`:196-244`), Done (`:247-253`), discard alert (`:255-269`) |
| Settings › General | `src/components/settings/general/GeneralSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:196-198` | U1/U5 | language, appearance/theme/accent/animations, recovery toggle, recent files limit (`:66-178`) |
| Settings › Editor | `src/components/settings/editor/EditorSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:199-201` | U1/U2/U3 | snapping, nudge, navigation, toolbar, rendering (`:29-40`) |
| Settings › Fonts | `src/components/settings/fonts/FontSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:205-207` | U3/U5 | system font access, online fonts, cached fonts (`:52-125`) |
| Settings › Storage | `src/components/settings/storage/StorageSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:208-210` | U5 | provider preference/credential form, test connection, save/cancel (`:116-215`) |
| Settings › Notifications | `src/components/settings/notifications/NotificationSettingsSection.vue` | `src/components/settings/SettingsDialog.vue:211-213` | U1 | permission/allow and AI notification switches (`:24-62`) |
| Settings › Diagnostics | `src/components/settings/diagnostics/DiagnosticsSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:242-244` | U1 | local diagnostics switch, retention, export/save/clear, event list (`:76-147`) |
| Settings › Image services (Media) | `src/components/settings/media/MediaSettingsPanel.vue` | `src/components/settings/SettingsDialog.vue:233-235` | U8 | stock providers, vectorize, image AI, background removal rows (`:50-114`); editors `MediaImageAIEditor.vue`, `MediaBackgroundEditor.vue`, `MediaCredentialEditor.vue` |
| Settings › MCP | `src/components/settings/mcp/MCPWorkspacePanel.vue` | `src/components/settings/SettingsDialog.vue:236-238` | U1/U5 | local server `MCPSettingsPanel` (`:42-43`), MCP installer `MCPClientsSettings` desktop only (`:44-45`); external MCP connections dropped (ADR-002); WebMCP dropped (ADR-003) |
| Settings › MCP tool access drill-in | `src/components/settings/mcp/MCPWorkspacePanel.vue` + `tool-access/ToolAccessSettingsPanel.vue` | `src/components/settings/mcp/MCPWorkspacePanel.vue:38-50` | U1 | tool list for the local MCP server |
| Command palette | `src/components/commands/CommandPalette.vue` | `src/views/WorkspaceView.vue:317` | U1 | dialog title (`:74`), search/list, close (`:82`) |
| Find Layers | `src/components/layers/FindLayersDialog.vue` | `src/views/WorkspaceView.vue:318` | U3 | title/description (`:71-72`), input (`:75`), close (`:85`), empty (`:91`) |
| Rename selection | `src/components/selection/RenameSelectionDialog.vue` | `src/views/WorkspaceView.vue:316` | U3 | pattern/match/to, token buttons, preview, cancel/rename (`:66-129`) |
| Component to frame | `src/components/selection/ComponentToFrameDialog.vue` | `src/components/editor/EditorWorkspace.vue:256` | U4 | confirm dialog (`:46`) |
| Shortcut sheet | `src/components/shortcuts/ShortcutSheet.vue`, `src/components/shortcuts/ShortcutSheetHost.vue`, `src/components/shortcuts/ShortcutSheetBody.vue`, `src/components/shortcuts/ShortcutSheetButton.vue` | `src/views/WorkspaceView.vue:321`; toolbar `src/components/toolbar/EditorToolbar.vue:114` | U1 | heading (`src/components/shortcuts/ShortcutSheet.vue:32`), search/entries (`src/components/shortcuts/ShortcutSheetBody.vue:40-80`), toolbar button (`src/components/shortcuts/ShortcutSheetButton.vue:24-27`) |
| Variables dialog | `src/components/variables/VariablesDialog.vue` | `src/components/editor/EditorWorkspace.vue:251` | U4 | title, import, expand (`:138-156`); `TokensPanel.vue` + token subcomponents |
| Token import dialog | `src/components/variables/TokenImportDialog.vue` | `src/components/variables/TokensPanel.vue:360` | U4 | token JSON import |
| Token sync review | `src/components/variables/TokenSyncReviewDialog.vue` | `src/components/variables/TokensPanel.vue:360` | U4 | review CSS sync changes |
| Design memory dialog | `src/components/design-memory/DesignMemoryDialog.vue` | `src/components/editor/EditorWorkspace.vue:254` | U4 | dialog with tab list (`:52-74`) and `DesignMemoryDialogRules/Decisions/Examples/Learn.vue` |
| Comments delete confirm | `src/components/comments/CommentDeleteDialog.vue` | `src/components/editor/EditorWorkspace.vue:255` | U4 | alert dialog heading `messages.deleteComment` (`:36`) |
| Image AI prompt dialog | `src/components/image-ai/ImageAIPromptDialog.vue` | `src/views/WorkspaceView.vue:320` | U8 | prompt input, orientation, transparent, submit (`:102-158`) |
| Photo picker | `src/components/photo-picker/PhotoPicker.vue` | image fill / photo actions | U8 | stock photo search and service/key headings (`src/components/photo-picker/PhotoPicker.vue:99-126`) |
| HTML export options popover | `src/components/export/HTMLExportOptionsPopover.vue` | `ExportSection` / export dialog | U6 | trigger label `panels.exportHTMLOptions`, popover aria-label (`:37-52`), `src/components/export/HTMLExportFields.vue:60-102` |
| Browser toolbar | `src/components/browser/BrowserToolbar.vue` | `src/components/editor/EditorWorkspaceTopBarActions.vue:40` | U7 | open browser button (`:227-230`), toolbar (`:241-349`) |
| Save To dialog | `src/components/save-to/SaveToDialog.vue` | `src/App.vue:99` (`SaveToHost`) | U1/U5 | destination picker, heading, cancel/save (`:72-146`) |
| Clipboard import dialog | `src/components/clipboard/ClipboardImportDialog.vue` | `src/App.vue:105` (`ClipboardImportDialogHost`) | U6 | heading, conflict choice, cancel/as-is/confirm (`:123-188`) |
| Replace fonts dialog | `src/components/fonts/ReplaceFontsDialog.vue` | `src/App.vue:96` | U5/U3 | heading, replacement list, cancel/apply (`:84-106`) |
| Unsaved changes dialog | `src/components/document/UnsavedChangesDialog.vue` | `src/App.vue:103` | U5 | save/discard/cancel (`:52-74`) |
| Disk change dialog | `src/components/document/DiskChangeDialog.vue` | `src/App.vue:104` (`DiskChangeDialogHost`) | U5 | reload from disk / ignore (`:49-71`) |
| Recovery dialog | `src/components/recovery/RecoveryDialog.vue` | `src/App.vue:101` | U5 | crash recovery restore/discard/close (`:73-119`) |
| Recovered changes dialog | `src/components/recovery/RecoveredChangesDialog.vue` | `src/App.vue:102` | U5 | recovered edits keep/save-as/discard (`:59-91`) |
| Library manager | `src/components/libraries/LibraryManagerDialog.vue` | `src/components/assets-panel/AssetsPanel.vue:359` | U4/U9 | published/imported libraries management |
| Library update review | `src/components/libraries/review/LibraryUpdateReviewDialog.vue` | `src/App.vue:107` | U9 | review update before applying |
| Publish library dialog | `src/components/libraries/PublishLibraryDialog.vue` | `src/App.vue:106` | U9 | publish local library |
| Missing libraries | `src/components/libraries/MissingLibraries.vue` | editor canvas prompt/panel (`src/components/editor/EditorWorkspace.vue:155`) | U9 | missing library placeholders |
| Fill picker popover | `src/components/fill-picker/FillPicker.vue` | `FillSection` paint control | U3 | type picker, gradient/mesh/image editors (`src/components/fill-picker/FillPicker.vue:149-223`) |
| Color picker popover | `src/components/ColorPicker/ColorPicker.vue`, `ColorInput.vue` | fill/stroke paint fields | U3 | edit color trigger (`src/components/ColorPicker/ColorPicker.vue:56`), hex input |
| Color picker panel | `src/components/color-picker-panel/ColorPickerPanel.vue` | paint field popover (`src/components/color-picker-panel/EyedropperButton.vue:46`) | U3 | color area, format controls, fields, sliders, document colors, eyedropper |
| Font picker | `src/components/font-picker/FontPicker.vue` | `TypographySection` font field | U3 | search fonts (`src/components/font-picker/FontPicker.vue:71`), font list (`:81`) |
| Stroke picker | `src/components/properties/stroke/` (`StrokeSection.vue`) | DesignPanel single selection (`src/components/DesignPanel.vue:383`) | U3 | stroke settings, color, weight, caps/dash |
| Layer type menu | `src/components/properties/LayerTypeMenu.vue` | `src/components/DesignPanel.vue:225` | U3 | layer type dropdown (`:63-66`) |
| Alignment actions menu | `src/components/properties/AlignmentActionsMenu.vue` | `SelectionActionsControl` | U2/U3 | align/distribute menu (`src/components/properties/AlignmentActionsMenu.vue:47`) |
| Boolean operations control | `src/components/properties/BooleanOperationsControl.vue` | `SelectionActionsControl` / DesignPanel | U2/U3 | boolean operations menu (`src/components/properties/BooleanOperationsControl.vue:57-77`) |
| Toolbar context menu | `src/components/toolbar/ToolbarContextMenu.vue` | `src/components/toolbar/EditorToolbar.vue:78` | U2 | right-click toolbar: customize toolbar, hide tools |
| Eyedropper loupe | `src/components/canvas/CanvasEyedropperLoupe.vue` | canvas overlay (`src/components/canvas/CanvasEyedropperLoupe.vue:1`) | U2 | color sampling loupe |

### 1.3 Settings sections kept vs dropped

| Section id | Label (i18n key) | Panel | Kept / dropped | Slice |
|---|---|---|---|---|
| `general` | `settings.general` (`src/components/settings/SettingsDialog.vue:82`) | `GeneralSettingsPanel.vue` | kept | U1 (+ U5 recovery) |
| `editor` | `settings.editor` (`src/components/settings/SettingsDialog.vue:83`) | `EditorSettingsPanel.vue` | kept (snapping, nudge, navigation, toolbar); `RenderingSettingsSection` tiled/ultralight — progressive tiled renderer dropped ADR-006 | U1/U2/U3 |
| `plugins` | `settings.plugins` (`src/components/settings/SettingsDialog.vue:84`) | `PluginsSettingsPanel.vue` | dropped — plugins (ADR-004, ADR-006) | — |
| `fonts` | `settings.fonts` (`src/components/settings/SettingsDialog.vue:85`) | `FontSettingsPanel.vue` | kept | U3/U5 |
| `storage` | `settings.storage` (`src/components/settings/SettingsDialog.vue:86`) | `StorageSettingsPanel.vue` | kept (storage provider settings; cloud sync dropped ADR-003) | U5 |
| `notifications` | `settings.notifications` (`src/components/settings/SettingsDialog.vue:87`) | `NotificationSettingsSection.vue` | kept section; toggles are AI-agent notification prefs tied to ADR-002 | U1 |
| `cloud` | `settings.cloud` (`src/components/settings/SettingsDialog.vue:89`, only when `CLOUD_INCLUDED`) | `CloudSettingsSection` | dropped — cloud (ADR-003) | — |
| `ai` | `settings.models` (`src/components/settings/SettingsDialog.vue:96`) | `ModelsPanel` + `ChatSettingsSection` | dropped — AI chat/models (ADR-002) | — |
| `tools` | `settings.toolAccess` (`src/components/settings/SettingsDialog.vue:97`) | `ToolAccessSettingsPanel target="ai"` | dropped AI tool access (ADR-002); MCP tool access drill-in kept | — |
| `skills` | `settings.skills` (`src/components/settings/SettingsDialog.vue:98`) | `SkillsSettingsPanel.vue` | dropped — AI chat (ADR-002) | — |
| `prompts` | `settings.prompts` (`src/components/settings/SettingsDialog.vue:99`) | `PromptsSettingsPanel.vue` | dropped — AI chat (ADR-002) | — |
| `services` | `settings.imageServices` (`src/components/settings/SettingsDialog.vue:100`) | `MediaSettingsPanel.vue` | kept — image AI, stock, vectorize, background removal (ADR-006) | U8 |
| `mcp` | `settings.mcp` (`src/components/settings/SettingsDialog.vue:101`) | `MCPWorkspacePanel.vue` | partly kept: local server + MCP installer (ADR-008); external MCP connections dropped (ADR-002); WebMCP dropped (ADR-003) | U1/U5 |
| `usage` | `settings.usage` (`src/components/settings/SettingsDialog.vue:102`) | `UsageSettingsPanel.vue` | dropped — AI chat usage (ADR-002) | — |
| `diagnostics` | `settings.diagnostics` (`src/components/settings/SettingsDialog.vue:107`) | `DiagnosticsSettingsPanel.vue` | kept | U1 |
| drill-in: tool access (MCP) | `settings.toolAccess` | `ToolAccessSettingsPanel target="mcp"` (`src/components/settings/mcp/MCPWorkspacePanel.vue:40`) | kept | U1 |
| drill-in: toolbar layout | `settings.toolbar` | `ToolbarSettingsPanel.vue` (inside Editor) (`src/components/settings/editor/EditorSettingsPanel.vue:36`) | kept | U1/U2 |

### 1.4 Dropped or postponed surfaces (not in the native app)

| Surface | Component / source | ADR |
|---|---|---|
| AI chat panel and column | `src/components/chat/ChatPanel.vue` (`src/components/editor/EditorWorkspace.vue:197`), `editor-toggle-chat` (`src/components/editor/EditorWorkspaceTopBarActions.vue:42-49`), `src/components/editor/EditorCanvasPrompt.vue:73-82` | ADR-002 |
| AI setup, agents, models, prompts, skills, usage settings | `src/components/settings/SettingsDialog.vue:96-102`; `AISetupDialog`, `CompanionPairDialog` (`src/App.vue:95,97`) | ADR-002 |
| Cloud settings, version history, cloud hosts, cloud version dialog, sign-in/cloud views | `src/components/settings/SettingsDialog.vue:88-90,214-216`; `CloudVersionDialog` (`src/views/WorkspaceView.vue:326`); `CloudHosts` (`src/App.vue:100`); `src/views/cloud/*` | ADR-003 |
| Web/PWA, embed, WebMCP | `EmbedStatusOverlay` (`src/views/WorkspaceView.vue:333`); `src/components/settings/mcp/WebMCPSettingsPanel.vue:82-87` | ADR-003 |
| Collaboration rooms, voice call, active room overlay | `ActiveRoomOverlay` (`src/components/editor/EditorWorkspace.vue:114,214`), `VoiceCallAudio` (`src/App.vue:109`), `HomeJoinRoom` (`src/components/home/HomeWorkspace.vue:347` when `COLLABORATION_INCLUDED=false`) | ADR-003 |
| Plugins and plugin permission dialog | `PluginPermissionDialog` (`src/App.vue:98`) | ADR-004 |
| PPTX / draw.io export menu items | `src/app/shell/menu/schema.ts:96-107,162` (`EXTRA_EXPORT_FORMATS_INCLUDED=false`) | ADR-006 |
| Mobile HUD, mobile drawer, mobile toolbar | `MobileDrawer`, `MobileHud` (`src/components/editor/EditorWorkspace.vue:215,218`), `MobileToolbar` (`src/components/toolbar/EditorToolbar.vue:118`) | ADR-006 |
| Goodies dialog and top-bar button | `GoodiesDialog` (`src/views/WorkspaceView.vue:319`), `src/components/editor/EditorWorkspaceTopBarActions.vue:59-67` | ADR-006 |
| Slides panel, presentation, present button/shortcut | `SlidesPanel` (`src/components/LayersPanel.vue:20,83`), `SlidesPresentation` (`src/components/editor/EditorWorkspace.vue:116`), `editor-start-presentation` (`src/components/editor/EditorWorkspaceTopBarActions.vue:81-89`), `present` shortcut (`src/app/shell/keyboard/registry.ts:168-176`) | ADR-007 |
| Shader mode stage and shader fill picker editor | `ShaderModeStage` (`src/components/editor/EditorWorkspace.vue:118`), `src/components/shader-mode/*`, `src/components/fill-picker/shader/*` | ADR-007 |
| Statuses dialog and variations/status UI | `StatusesDialog` (`src/components/editor/EditorWorkspace.vue:253`), `src/components/DesignPanel.vue:337,339,349` | ADR-007 (data still loads/saves/renders) |
| Script section / Insert Script | `ScriptSection` (`src/components/DesignPanel.vue:340`) | ADR-004/ADR-007 |
| Prototype video dialog / export | `PrototypeVideoDialog` (`src/components/editor/EditorWorkspace.vue:252`), `src/app/shell/menu/schema.ts:176-184` | ADR-007 |
| Storybook stories and export | `*.stories.ts` files; Storybook export (`src/components/editor/EditorWorkspace.vue:111`) | ADR-006/ADR-007 |

## 2. Controls per screen

Role convention: role is the element/ReKa role of the cited line (`button` for `<button>`, `AppButton`, `IconButton`; `searchbox`/`textbox` for `AppInput`/inputs; `tab` for `AppTabsTrigger`/`TabsTrigger`; `menuitem`/`menuitemcheckbox` for menu items; `switch` for `AppSwitch`; `combobox` for `AppSelect`/`AppCombobox`; `dialog`/`alertdialog` for `AppDialogRoot`/`AppAlertDialogRoot`; `radiogroup`/`radio` for `SegmentedControl`). Labels are the exact i18n expression the Vue sets; English values live in `packages/vue/src/i18n/messages/*.ts`.

### 2.1 Home (`HomeWorkspace.vue` and children)

| Control | Role | Accessible name / label (code expression) | Citation | Slice |
|---|---|---|---|---|
| Files search | searchbox | `files.searchFiles` (placeholder `files.searchRecentAndStorageFiles`/`files.searchFiles`), English "Search files…" (`packages/vue/src/i18n/messages/files.ts:53`) | `src/components/home/recent/HomeRecentHeader.vue:60-61`; `src/components/home/search/HomeSearchActions.vue:44-45` | U1 |
| Sort files | button | `files.sortFiles({ order: labels[sort] })` ("Sort by {order}") | `src/components/home/recent/RecentFilesSortMenu.vue:46-49` | U1 |
| View grid/list | segmented control (radio) | label `files.recentFiles`; options `panels.gridView`, `panels.listView` | `src/components/home/recent/HomeRecentHeader.vue:70-83` | U1 |
| Open file | button | `menu.open` | `src/components/home/recent/HomeRecentHeader.vue:85-92`; `src/components/home/search/HomeSearchActions.vue:50-58` | U1 |
| New design / new board | button | `files[choice.label]` (`files.newDesign`) with tooltip `files.createIn({ place: destination })` | `src/components/home/recent/HomeRecentHeader.vue:101-111`; `src/components/home/search/HomeSearchActions.vue:67-78` | U1 |
| Home location tabs | tab/button | nav `t.homeLocations`; tabs `t.homeRecent`, `recovery.drafts`, `files.designSystems` | `src/components/home/HomeLocationTabs.vue:24-55` | U1 |
| Settings (Home) | button | `settings.title` | `src/components/home/HomeWorkspace.vue:348-354` | U1 |
| Prompt composer | textbox + status | label `ai.promptStartLabel`, placeholder `ai.promptStartPlaceholder`; status `role="status"` | `src/components/home/HomePromptComposer.vue:37-47,68` | U1 (AI parts dropped ADR-002) |
| Creation kinds | list/radio | `ai.creationKinds` | `src/components/home/HomeCreationKinds.vue:36-44` | U1 |
| Import from Figma | button | `ai.importFromFigma` | `src/components/home/HomeImportCards.vue:38-46` | U6 |
| Import from browser | button | `ai.importFromBrowser` | `src/components/home/HomeImportCards.vue:48-57` | U7 |
| Recreate screenshot | button | `ai.recreateScreenshot` | `src/components/home/HomeImportCards.vue:59-67` | U1 (AI) |
| Document entry | button | `label` (aria-label = document name + status) | `src/components/home/document/DocumentEntry.vue:119-126` | U1 |
| Document entry actions menu | button | `menu.actions` | `src/components/home/document/DocumentEntry.vue:167-170` | U1 |
| Selection bar Open / Remove | button | text labels `openSelected` / `removeSelected` | `src/components/home/recent/RecentFilesSection.vue:99-103`; `src/components/home/drafts/DraftsSection.vue:142-146`; `src/components/home/storage/StorageWorkspaceSection.vue:146-150` | U1/U5 |
| Home open error | alert | open failure text (`role="alert"`) | `src/components/home/HomeWorkspace.vue:364-366` | U1 |
| Home loading/status | status | `files.loadingDesignSystems`, `recovery.loadingDrafts`, `storage.loadingWorkspace` | `src/components/home/design-systems/DesignSystemsSection.vue:98-99`; `src/components/home/drafts/DraftsSection.vue:155-156`; `src/components/home/storage/StorageWorkspaceSection.vue:159-160` | U1 |
| Storage retry | button | retry label (`home-storage-retry-access`) | `src/components/home/storage/StorageWorkspaceSection.vue:172-176` | U5 |

### 2.2 Top bar, tabs and shell

| Control | Role | Accessible name / label | Citation | Slice |
|---|---|---|---|---|
| Tab | tab | `tab.isHome ? files.home : undefined` (visible text = tab name / `files.newFile`) | `src/components/TabBar.vue:127-142` | U1 |
| Tab rename input | textbox | `menu.documentName` | `src/components/TabBar.vue:117-126` | U1 |
| Unsaved dot | img | `files.unsavedChanges` | `src/components/TabBar.vue:143-145` | U1 |
| Close tab | button | `files.closeTab({ name })` | `src/components/TabBar.vue:152-158` | U1 |
| New tab (+) | button | `files.newFile` | `src/components/TabBar.vue:182-190` | U1 |
| Tab overflow scroll | button (pointer only) | `aria-hidden="true"` (no accessible name) | `src/components/TabBar.vue:169-177` | U1 |
| App menu (browser) | button | brand menu trigger (visible `Pairdraw`, text `aria-hidden`) | `src/components/shell/AppMenu.vue:72-79` | U1 (native menu on desktop) |
| Preview document | button | `editor.startPreview({ shortcut })` | `src/components/editor/EditorWorkspaceTopBarActions.vue:68-80` | U2/U4 |
| Settings (editor) | button | `settings.title` | `src/components/editor/EditorWorkspaceTopBarActions.vue:90-98` | U1 |
| Toggle AI chat / Goodies / Present | button (dropped) | `editor.toggleAIChat(...)` / `editor.goodies` / `slides.present(...)` | `src/components/editor/EditorWorkspaceTopBarActions.vue:42-49,59-67,81-89` | dropped ADR-002/006/007 |
| Workspace pill Show UI | button | `editor.showUI({ shortcut })` | `src/components/editor/WorkspacePill.vue:38-46` | U1 |
| Workspace pill Reset preview / Leave | button | Reset text `editor.resetPreview`; leave label `editor.leavePreview({ shortcut })` | `src/components/editor/WorkspacePill.vue:54-64` | U2 |

### 2.3 Editor panels (layers, pages, design, code, lint)

| Control | Role | Accessible name / label | Citation | Slice |
|---|---|---|---|---|
| Left sidebar view switcher | segmented control (tab/radio) | `panels.leftPanelView`; options `panels.layers`, `panels.assets`, `slidesMessages.title` (dropped), `panels.design` | `src/components/LayersPanel.vue:43-48,68-80` | U3 |
| Pages add | button | `panels.addPage` | `src/components/PagesPanel.vue:124-127` | U3 |
| Page name input | textbox | `pageMessages.pageNameLabel` | `src/components/PagesPanel.vue:158-159` | U3 |
| Page context actions | menuitem | rename/delete test ids `pages-context-rename`, `pages-context-delete` | `src/components/PagesPanel.vue:199-207` | U3 |
| Layer tree list | tree/list | `panels.layers` | `src/components/LayerTree/LayerTree.vue:275` | U3 |
| Layer lock/unlock | button | `node.locked ? t.unlock : t.lock` | `src/components/LayerTree/LayerTreeActions.vue:26-30` | U3 |
| Layer hide/show | button | `node.visible ? t.hide : t.show` | `src/components/LayerTree/LayerTreeActions.vue:40-44` | U3 |
| Layer row | button/treeitem | `node.name` via Tip label; row `layers-item` | `src/components/LayerTree/LayerTreeNodeRow.vue:70,86` | U3 |
| Editing agent mark | img | `editingAgent.name` | `src/components/LayerTree/LayerTreeNodeRow.vue:113-114` | U4 (presence kept ADR-002) |
| Layer rename input | textbox | `rename.layerName` | `src/components/LayerTree/LayerTreeRenameRow.vue:63` | U3 |
| Layer disclosure | button | `label` (expand/collapse) | `src/components/LayerTree/LayerTreeDisclosure.vue:17` | U3 |
| Properties tabs | tab | `panels.design` (`properties-tab-design`), `panels.code` (`properties-tab-code`), Lint `checkMessages.tab` / `checkMessages.tabCount` (`properties-tab-lint`) | `src/components/PropertiesPanel.vue:60-79` | U3/U6 |
| Layer name input (design panel) | textbox | `renameMessages.layerName` | `src/components/DesignPanel.vue:244-249` | U3 |
| Combine as variants | button | `panels.combineAsVariants` | `src/components/DesignPanel.vue:188-191` | U4 |
| Add variant | button | `panels.addVariant` | `src/components/DesignPanel.vue:257-260` | U4 |
| Restore component layer | button | `panels.restoreComponentLayer` | `src/components/DesignPanel.vue:276-279` | U4 |
| Reset layer changes | button | `resetLayerOverrides.label` | `src/components/DesignPanel.vue:294-298` | U4 |
| Push overrides to main | button | `pushInstanceOverrides.label` | `src/components/DesignPanel.vue:303-307` | U4 |
| Reset all instance overrides | button | `resetInstanceOverrides.label` | `src/components/DesignPanel.vue:311-315` | U4 |
| Go to main component | button | `goToMainComponent.label` | `src/components/DesignPanel.vue:319-323` | U4 |
| Detach instance | button | `detachInstance.label` | `src/components/DesignPanel.vue:326-330` | U4 |
| Selection header (multi) | heading | `panels.selectedCount({ count })` | `src/components/DesignPanel.vue:180-186` | U3 |
| Node type icon | img | `node.type` | `src/components/DesignPanel.vue:235-237` | U3 |
| Layer type menu | button/menu | `panels.layerType` | `src/components/properties/LayerTypeMenu.vue:63-66` | U3 |
| Boolean operations | button/menu | `commands.booleanOperations`; items `role="menuitemradio"` | `src/components/properties/BooleanOperationsControl.vue:57-77` | U2 |
| More alignment actions | button/menu | `panels.moreAlignmentActions` | `src/components/properties/AlignmentActionsMenu.vue:47` | U2 |
| Mask toggle | button | `maskCommand.label` | `src/components/properties/SelectionActionsControl.vue:18` | U2 |
| Fill section | section + buttons | `panels.fill`; add fill `panels.addFill`; fill style `panels.fillStyle`; create style `panels.createStyle`; style name placeholder `panels.createStyleName`; blend mode `panels.blendMode`; variable search `common.search`; variable name placeholder `panels.variableName` | `src/components/properties/FillSection.vue:134-167,269-308` | U3 |
| Appearance section | section + fields | `panels.appearance`; visibility `panels.layerVisibility`; blend mode `panels.blendMode`; opacity `panels.opacity`; radius `panels.radius`; independent corners `panels.independentCornerRadii` | `src/components/properties/AppearanceSection.vue:71-229` | U3 |
| Typography section | section + fields | `panels.typography`; shared text style `panels.textStyle`; font settings `fonts.settingsTitle`; weight label `panels.fontWeight`, placeholder `panels.mixed`; size aria-label `panels.fontSize`; axis labels `axis.name` | `src/components/properties/TypographySection.vue:114-188` | U3 |
| Export section | section + buttons | `panels.export`; add `panels.addExport`; scale `panels.exportScale`; format `panels.exportFormat`; quality `panels.exportQuality`; remove `panels.removeExport`; preview tip `panels.toggleExportPreview` | `src/components/properties/ExportSection.vue:195-275` | U3/U6 |
| Page section | section | `panels.page`; background `panels.pageBackground` | `src/components/properties/PageSection.vue:40-63` | U3 |
| Variables section | section + button | `panels.variables`; open `panels.openVariables` | `src/components/properties/VariablesSection.vue:27-29` | U4 |
| Code panel | tabs + buttons | `code-panel-source`, `code-panel-styling`; copy ref label `code.copyJSXReference`; copy/export/reset buttons | `src/components/CodePanel.vue:463-597` | U6 |
| Lint panel | section + controls | section aria-label `messages.tab`; scope control `messages.scope`; empty `emptyState.label`; rules button `messages.rules`; severity filter `messages.filterSeverities`, option labels `filterBySeverity({ severity })` and `${labels[severity]}: ${counts[severity]}` | `src/components/design-check/DesignCheckPanel.vue:67-87`; `src/components/design-check/DesignCheckRulesMenu.vue:44`; `src/components/design-check/SeverityFilters.vue:40-52` | U3/U4 |
| Comments panel | section + controls | `messages.comments`; AI fix button `messages.applyOpenWithAI` (dropped ADR-002); filter `messages.filterAndSort`; search `messages.searchComments`; more actions `messages.moreActions`; resolve/reopen `messages.resolve`/`messages.reopen` | `src/components/comments/CommentsPanel.vue:87-194` | U4 |
| Comment composer | textbox + button | input aria-label/placeholder `label`; send `messages.send` | `src/components/comments/CommentComposer.vue:98-111` | U4 |
| Comment thread card | article + buttons | `messages.comment`; more actions `messages.moreActions`; resolve/reopen; close `common.close`; delete reply `messages.deleteReply`; reply `messages.reply` | `src/components/comments/CommentThreadCard.vue:65-132` | U4 |
| Comment delete dialog | alertdialog | heading `messages.deleteComment` | `src/components/comments/CommentDeleteDialog.vue:36` | U4 |
| Assets panel | section + controls | search (`assets-search`), manage libraries `panels.manageLibraries` / `panels.reviewLibraryUpdates`, view toggle `panels.assetView`, asset item `role="button"` | `src/components/assets-panel/AssetsPanel.vue:346-395` | U4/U9 |

### 2.4 Toolbar, canvas, zoom and canvas overlays

| Control | Role | Accessible name / label | Citation | Slice |
|---|---|---|---|---|
| Tool buttons | button | `label` prop (tool label: Move, Frame, Rectangle, Pen, Slice, Text, Sticky note, Shape, Connector, Hand, Comment from `EDITOR_TOOLS`) | `src/components/toolbar/ToolButton.vue:32`; `packages/core/src/editor/tool-registry.ts:10-32` | U2 |
| Tool flyout choices | button | `editor.toolOptions({ tool: toolLabels[tool.key] })` | `src/components/toolbar/ToolFlyout.vue:78,93` | U2 |
| Shape tool button | button | `toolbarToolTestId('SHAPE_WITH_TEXT', mobile)` | `src/components/toolbar/ShapeToolButton.vue:39` | U2 |
| Toolbar action group | button | `item.label` | `src/components/toolbar/ToolbarActionGroup.vue:25` | U2 |
| Toggle layers panel | button | `editor.toggleLayersPanel` (`aria-controls="editor-layers-panel"`) | `src/components/toolbar/EditorToolbar.vue:92-99` | U3 |
| Toolbar actions | menu items | Insert icon (`insert-icon`), Place image (`place-image`), Shortcut sheet (`ShortcutSheetButton`) | `src/components/toolbar/EditorToolbar.vue:104-115` | U2/U1 |
| Shortcut sheet button | button | `commands.shortcutSheet` (tooltip includes `SHORTCUT_SHEET_SHORTCUT`) | `src/components/shortcuts/ShortcutSheetButton.vue:24-27` | U1 |
| Pane split menu trigger | button | `${menuText.splitRight} / ${menuText.splitDown}` | `src/components/canvas/CanvasPaneHeader.vue:61-65` | U2 |
| Pane split menu | menu | `menuText.splitMenu`; items `menuText.splitRight`, `menuText.splitDown` | `src/components/canvas/CanvasPaneHeader.vue:69-81` | U2 |
| Close pane | button | `menuText.closeView` | `src/components/canvas/CanvasPaneHeader.vue:87-92` | U2 |
| Zoom trigger | button | visible text `{zoomPercent()}%` | `src/components/editor/ZoomDropdown.vue:108-111` | U2 |
| Zoom editable value | textbox/button | `zoom-input`; trigger button shows `{zoomPercent()}%` | `src/components/editor/ZoomDropdown.vue:124-141` | U2 |
| Zoom menu items | menuitem | `menuText.zoomIn`, `menuText.zoomOut`, `commands.zoomToFit`, preset labels `commands.zoomTo50/100/200` | `src/components/editor/ZoomDropdown.vue:146-170`; presets `:86-95` | U2 |
| Canvas context menu | menu | `t.viewContextMenu`; Copy (`t.copy`), Cut (`t.cut`), Paste here (`t.pasteHere`), Paste to replace (`t.pasteToReplace`), Paste as code (`t.pasteAsCode`), Paste as text (`t.pasteAsText`), Replace inside instance (`t.replaceInInstance`), Duplicate/Delete command labels; submenu aria-label `item.label` | `src/components/canvas/CanvasMenu.vue:84-200` | U2 |
| Label editor | textbox/button | `rename.layerName` | `src/components/canvas/labels/CanvasLabelEditor.vue:77` | U2 |
| Text link editor | popover | `messages.textLink` | `src/components/canvas/links/TextLinkEditor.vue:130` | U2 |
| Text link form | textbox + buttons | address aria-label `messages.textLinkAddress`, placeholder; open `messages.openTextLink`; remove `messages.removeTextLink`; Apply `common.apply` | `src/components/canvas/links/TextLinkForm.vue:79-99` | U2 |
| Canvas AI prompt | textbox | `ai.canvasPromptTitle` / placeholder `ai.canvasPromptDescription` (dropped ADR-002) | `src/components/editor/EditorCanvasPrompt.vue:73-82` | dropped ADR-002 |
| Fill type buttons | button | `panels.fill` (`label ?? panels.fill`), solid `panels.solid`, linear gradient `panels.linearGradient`, mesh `panels.mesh`, image `panels.image`, shader `panels.shader` (shader dropped ADR-007) | `src/components/fill-picker/FillPicker.vue:149-223` | U3 |
| Image fill | fields + buttons | scale mode `panels.imageScaleMode`; tile scale `panels.imageTileScale`; crop `commands.cropImage`; rotate `panels.rotate90`; URL placeholder `panels.imageURLPlaceholder`, label `panels.imageURL` | `src/components/fill-picker/ImageFillPicker.vue:251-281`; `src/components/fill-picker/ImageFillPickerURLField.vue:54-55` | U3 |
| Gradient editor | buttons/sliders | add stop `panels.addStop`; selected stop `editor.selectGradientStop`; remove stop `editor.removeGradientStop` | `src/components/fill-picker/GradientEditor.vue:90-150` | U3 |
| Mesh editor | fields | `${panels.meshPoint} ${index + 1}` | `src/components/fill-picker/MeshEditor.vue:107` | U3 |
| Image adjustments | fields | `panels[adjustment.label]` | `src/components/fill-picker/ImageAdjustments.vue:93` | U3 |
| Color picker trigger | button | `panels.editColor` | `src/components/ColorPicker/ColorPicker.vue:56` | U3 |
| Eyedropper sample | button | `tools.eyedropperSample` | `src/components/color-picker-panel/EyedropperButton.vue:46` | U3 |
| Number fields | spinbutton/textbox | `accessibleLabel` from `aria-label` attr; placeholder `panels.mixed` | `src/components/inputs/NumberField.vue:107-108` | U3 |
| Font picker search | searchbox | placeholder `panels.searchFonts`; field aria-label `label` | `src/components/font-picker/FontPicker.vue:71-81` | U3 |

### 2.5 Dialogs and pickers

| Control | Role | Accessible name / label | Citation | Slice |
|---|---|---|---|---|
| Settings dialog | dialog | title/description `settings.title`/`settings.description`, close `common.close` | `src/components/settings/SettingsDialog.vue:141-153` | U1 |
| Settings section picker (mobile) | combobox | `settings.title`; groups/options from `groups` | `src/components/settings/SettingsDialog.vue:171-178` | U1 |
| Settings section tabs | tablist/tab | `settings.title`; trigger text `section.label` (`settings.general`, `settings.editor`, `settings.fonts`, `settings.storage`, `settings.notifications`, `settings.diagnostics`, `settings.imageServices`, `settings.mcp`) | `src/components/settings/SettingsDialog.vue:180-193` | U1 |
| Settings Done | button | `common.done` | `src/components/settings/SettingsDialog.vue:247-253` | U1 |
| Settings discard alert | alertdialog | `settings.discardChanges` / `settings.discardChangesDescription`; `settings.keepEditing`, `settings.discard` | `src/components/settings/SettingsDialog.vue:255-268` | U1 |
| Language select | combobox | `menu.language` | `src/components/settings/general/GeneralSettingsPanel.vue:71-78` | U1 |
| Theme select | combobox | `menu.theme`; options `menu.themeAuto`, `menu.themeLight`, `menu.themeDark` | `src/components/settings/general/GeneralSettingsPanel.vue:86-101` | U1 |
| Accent color | radio group + input | `messages.accentColor`; preset labels `presetLabels[preset]`; custom `messages.accentCustom` | `src/components/settings/general/AccentColorPicker.vue:65-100` | U1 |
| Animations select | combobox | `settings.animations`; options `settings.animationsSystem`, `settings.animationsOff` | `src/components/settings/general/GeneralSettingsPanel.vue:113-127` | U1 |
| Preserve unsaved work | switch | `recovery.preserveUnsavedWork` | `src/components/settings/general/GeneralSettingsPanel.vue:138-149` | U5 |
| Recent files limit | number field | `settings.recentFilesLimit`; custom `settings.recentFilesLimitCustom` | `src/components/settings/general/GeneralSettingsPanel.vue:154-173` | U1 |
| Collaboration name | textbox | `messages.nameSettingTitle`, placeholder `messages.enterYourName` | `src/components/settings/general/CollaborationNameSection.vue:29-32` | dropped ADR-003 |
| Snapping switches | switch | `settings.snapToGeometry`, `settings.snapToObjects`, `settings.snapToPixelGrid`, `settings.snapToHalfPixel` | `src/components/settings/editor/SnappingSettingsSection.vue:52-99` | U2 |
| Nudge fields | number field | `settings.smallNudge`, `settings.bigNudge` | `src/components/settings/editor/NudgeSettingsSection.vue:45-79` | U2 |
| Navigation fields | number/toggle | `settings.zoomSpeed`, `settings.wheelZoom`, `settings.invertZoom` | `src/components/settings/editor/NavigationSettingsSection.vue:54-90` | U2 |
| Toolbar layout | reorderable list | `settings.toolbarReorder`, `settings.toolbarOptions`, `settings.toolbarShow` per tool label | `src/components/settings/toolbar/ToolbarLayoutRow.vue:97,111,159`; `src/components/settings/toolbar/ToolbarLayoutEditor.vue:140` | U1/U2 |
| Toolbar reset | button | reset button (text) | `src/components/settings/toolbar/ToolbarSettingsPanel.vue:25-30` | U1 |
| Rendering switches | switch | `rendering.progressiveTiled` (dropped ADR-006 tiled renderer), `rendering.ultralight` | `src/components/settings/editor/RenderingSettingsSection.vue:69-85` | U2 |
| Font access request | button | `fonts.systemFontAccess` | `src/components/settings/fonts/FontSettingsPanel.vue:61-69` | U5 |
| Online fonts | switch | `fonts.onlineFonts` | `src/components/settings/fonts/FontSettingsPanel.vue:85-88` | U3 |
| Font cache refresh | button | `fonts.cachedFontCount`, refresh cache | `src/components/settings/fonts/FontSettingsPanel.vue:113-125` | U3 |
| Storage provider fields | textbox/password | `preferenceLabel(field.id)`, `credentialLabel(field.id)`, placeholders `field.placeholder` / `credentials.savedReplace` | `src/components/settings/storage/StorageSettingsPanel.vue:128-176` | U5 |
| Storage test connection | button | `common.testConnection` / `common.testingConnection` | `src/components/settings/storage/StorageSettingsPanel.vue:179-189` | U5 |
| Storage save/cancel | button | `common.save`, `common.cancel` | `src/components/settings/storage/StorageSettingsPanel.vue:202-209` | U5 |
| Notification allow | button | `ai.notificationsAllow` | `src/components/settings/notifications/NotificationSettingsSection.vue:35-41` | U1 |
| Notification switches | switch | `ai.notifyNeedsInput`, `ai.notifyFinished`, `ai.notifyFailed` | `src/components/settings/notifications/NotificationSettingsSection.vue:43-50` | U1 (AI prefs ADR-002) |
| Diagnostics switch | switch | `diagnosticMessages.localDiagnostics` | `src/components/settings/diagnostics/DiagnosticsSettingsPanel.vue:82-87` | U1 |
| Diagnostics retention | number field | `diagnosticMessages.retention` | `src/components/settings/diagnostics/DiagnosticsSettingsPanel.vue:90-101` | U1 |
| Diagnostics actions | button | export/save/clear (`diagnosticMessages.clear` for clear) | `src/components/settings/diagnostics/DiagnosticsSettingsPanel.vue:123-147` | U1 |
| Diagnostics list filters | combobox | `messages.filterLevel`, `messages.filterCategory`; show more button | `src/components/settings/diagnostics/DiagnosticsEventList.vue:65-118` | U1 |
| Media action rows | button/row | stock service names, `media.vectorization` + `settings.edit`, `media.imageAI` + `settings.edit`, `media.backgroundRemoval` + `settings.edit` | `src/components/settings/media/MediaSettingsPanel.vue:64-111` | U8 |
| Image AI editor | fields | `media.imageAIProvider`, `media.imageAIBaseURL` (placeholder `https://example.com/v1`), `media.imageAIModel`, `credentials.apiKey` | `src/components/settings/media/MediaImageAIEditor.vue:92-142` | U8 |
| Background editor | fields | `media.backgroundService`, `credentials.apiKey`, cancel/submit | `src/components/settings/media/MediaBackgroundEditor.vue:66-97` | U8 |
| Vectorize credential editor | fields | `media.vectorizeProvider`, `keyLabel`, cancel/submit | `src/components/settings/media/MediaCredentialEditor.vue:95-132` | U8 |
| MCP local server | section + button | title `automation.localServer`; restart `automation.restart` / `automation.externallyManaged`; endpoint copy field `common.copy`/`common.copied` | `src/components/settings/mcp/MCPSettingsPanel.vue:86-127` | U1 |
| MCP auth/scope | switch | `automation.authentication`, `automation.selectionScope` | `src/components/settings/mcp/MCPSettingsPanel.vue:131-149` | U1 |
| MCP root directory | buttons | `automation.useDefaultRoot`, `automation.chooseRootDirectory` (`settings-mcp-root-directory`) | `src/components/settings/mcp/MCPSettingsPanel.vue:151-175` | U1 |
| MCP tool access | button | `settings.toolAccess` row, `settings.edit` (`settings-mcp-tool-access`) | `src/components/settings/mcp/MCPSettingsPanel.vue:178-187` | U1 |
| MCP clients (installer) | buttons/toggles | `client.name`, `automation.mcpClientToggle({ client })`; heading from alert | `src/components/settings/mcp/MCPClientsSection.vue:122-163` | U5 |
| MCP connections (dropped) | buttons/dialog | `automation.noConnections`, `automation.deleteConnection`, cancel/remove | `src/components/settings/mcp/MCPConnectionsSection.vue:152-192` | dropped ADR-002 |
| MCP connection editor (dropped) | fields | `automation.connectionName`, `automation.enableConnection`, cancel/save | `src/components/settings/mcp/MCPConnectionEditor.vue:117-190` | dropped ADR-002 |
| MCP transport fields (dropped) | fields | `automation.transportType`, `automation.serverURL` (`https://example.com/mcp`), `automation.command` (`npx`), `automation.commandArguments`, `automation.environment` (`API_KEY=…`) | `src/components/settings/mcp/MCPConnectionTransportFields.vue:57-138` | dropped ADR-002 |
| WebMCP settings (dropped) | select/status | `automation.browserAccess`, `automation.status` | `src/components/settings/mcp/WebMCPSettingsPanel.vue:82-87` | dropped ADR-003 |
| Command palette | dialog + search | title `commands.paletteAriaLabel`; close `common.close` | `src/components/commands/CommandPalette.vue:74-82` | U1 |
| Shortcut sheet | dialog + search | heading `commands.shortcutSheet`; search label/placeholder `commands.shortcutSheetSearch`; empty `commands.shortcutSheetEmpty`; section lists `aria-labelledby="shortcut-sheet-{id}"` | `src/components/shortcuts/ShortcutSheet.vue:32`; `src/components/shortcuts/ShortcutSheetBody.vue:40-80` | U1 |
| Find Layers | dialog + input | title `commands.findLayersTitle`, description `commands.findLayersDescription`, close `common.close`, empty `commands.findLayersEmpty` | `src/components/layers/FindLayersDialog.vue:71-91` | U3 |
| Rename selection | dialog | heading `title`, close `common.close`; inputs labelled `rename.match`, `rename.to`; token buttons `rename.currentName`, `rename.numberAscending`, `rename.numberDescending`; invalid `rename.invalidPattern`; cancel `common.cancel`, submit `rename.title`; preview list `rename.preview` | `src/components/selection/RenameSelectionDialog.vue:66-129` | U3 |
| Component to frame | alertdialog | heading `panels.convertToFrameHeading` | `src/components/selection/ComponentToFrameDialog.vue:46` | U4 |
| Variables dialog | dialog | title `variables.localVariables`; import label `variables.importDesignTokens`; expand/collapse `variables.expand`/`variables.collapse` | `src/components/variables/VariablesDialog.vue:138-156` | U4 |
| Variables panel | panel + controls | empty `messages.noVariableCollections`; create collection `messages.createCollection`; search `common.search`; collection settings `messages.collectionSettings`; stylesheet `messages.stylesheet`; tabs label `messages.collection`; add variable `panels.createVariable` | `src/components/variables/TokensPanel.vue:360-511`; `src/components/variables/TokenAddMenu.vue:55-63` | U4 |
| Design memory dialog | dialog | heading `messages.designMemory`; tablist label `messages.designMemory`; delete button (`deleteMemory`); Done button | `src/components/design-memory/DesignMemoryDialog.vue:52-74` | U4 |
| Image AI prompt dialog | dialog | prompt placeholder `copy.placeholder`; orientation `media.imageOrientation`; transparent toggle; submit (`image-ai-prompt-submit`) | `src/components/image-ai/ImageAIPromptDialog.vue:102-158` | U8 |
| Photo picker | dialog/popover | search placeholder `panels.searchPhotos`; service `panels.photoService`; key heading `panels.photoKeyHeading({ service })` | `src/components/photo-picker/PhotoPicker.vue:99-126` | U8 |
| HTML export options | popover | trigger label `panels.exportHTMLOptions`; popover aria-label `panels.exportHTMLOptions`; fields scaffold `panels.exportHTMLScaffold`, styling `code.styling`, images `panels.exportHTMLImages`, layer names `panels.exportHTMLLayerNames`, layer ids `panels.exportHTMLLayerIds` | `src/components/export/HTMLExportOptionsPopover.vue:37-52`; `src/components/export/HTMLExportFields.vue:60-102` | U6 |
| Browser toolbar | toolbar + fields | open browser `messages.openBrowser`; address label `messages.address`, placeholder `messages.addressPlaceholder`; back/forward/reload `messages.back`/`messages.forward`/`messages.reload`; Open submit; close `messages.close`; zoom out/in `messages.zoomOut`/`messages.zoomIn`; zoom value `messages.zoomValue({ percent })`; import page `browser-import-page` | `src/components/browser/BrowserToolbar.vue:227-349` | U7 |
| Save To dialog | dialog | heading `t.saveHeading`; cancel `common.cancel`; save button | `src/components/save-to/SaveToDialog.vue:72-146` | U1/U5 |
| Clipboard import | dialog | heading `files.pasteImportHeading`; conflict choice label `files.pasteImportChoiceLabel({ name: conflict.name })`; cancel (`clipboard-import-cancel`), as-is (`clipboard-import-as-is`), confirm (`clipboard-import-confirm`) | `src/components/clipboard/ClipboardImportDialog.vue:123-188` | U6 |
| Replace fonts dialog | dialog | heading `fonts.replaceFonts`; replacement list `replace-fonts-list`; cancel `common.cancel`; apply button | `src/components/fonts/ReplaceFontsDialog.vue:84-106` | U5 |
| Unsaved changes | alertdialog | heading `heading`; save/discard/cancel buttons (cancel `common.cancel`) | `src/components/document/UnsavedChangesDialog.vue:52-74` | U5 |
| Disk change | alertdialog | heading `files.fileChangedOnDisk({ name: documentName })`; reload `files.reloadFromDisk`; ignore `files.ignoreDiskChange` | `src/components/document/DiskChangeDialog.vue:49-71` | U5 |
| Recovery dialog | alertdialog | title `recovery.dialogTitle`, description `recovery.dialogDescription`; per-snapshot discard `recovery.discard` / restore `recovery.restore`; close `common.close` | `src/components/recovery/RecoveryDialog.vue:73-119` | U5 |
| Recovered changes | alertdialog | heading `recovery.recoveredChangesTitle`; buttons `recovery.discardRecovered`, `recovery.saveRecoveredAs`, `recovery.saveRecovered` | `src/components/recovery/RecoveredChangesDialog.vue:59-91` | U5 |
| Toasts | status/alert | copy button aria-label `copyLabel`/`copiedLabel`; close `closeLabel`; progressbar aria-label `progressLabel ?? message` | `src/components/ui/feedback/AppToast.vue:71-94` | U1 |
| Toast viewport | region | `${settings.notifications} (F8)` | `src/components/shell/AppToaster.vue:32-34` | U1 |
| Banners | status | banner `role="status"`; drop overlay `role="status"` label | `src/components/ui/feedback/AppBanner.vue:21`; `src/components/ui/feedback/AppDropOverlay.vue:19` | U1/U6 |
| Font status banner | status region + buttons | toggle `font-status-toggle`, replace `font-status-replace`, select `font-status-select`, retry `font-status-retry`, expand/collapse aria-label `fonts.collapseIssues`/`fonts.expandIssues` | `src/components/font-status/FontStatusBanner.vue:21-59` | U3/U5 |
| Preparation indicator | progressbar | `files.preparingDocument` | `src/components/preparation/tab/PreparationIndicator.vue:20-24` | U1 |

## 3. Menu items and shortcuts

### 3.1 `APP_MENU_SCHEMA` and `APP_MENU_APP_ITEMS` (`src/app/shell/menu/schema.ts`)

Keys shown are the schema's `shortcut`/`accelerator`, plus the command keybinding from `packages/vue/src/editor/commands/registry.ts` where the item carries `command`. "Dropped" cites the ADR that removes or postpones it; "kept" items belong to a kept feature (slice in parentheses).

| # | Menu / group | id | Label | Keys | Kept / dropped (ADR) | Proposed F25 row |
|---:|---|---|---|---|---|---|
| 1 `src/app/shell/menu/schema.ts:114` | File | `new` | New Design | MOD+N | kept (U1) | `F25.file.new` — File › New Design (MOD+N) creates a new document tab |
| 2 `src/app/shell/menu/schema.ts:115` | File | `new-tab` | New Tab | MOD+T | kept (U1) | `F25.file.new-tab` — File › New Tab (MOD+T) opens a new file tab |
| 3 `src/app/shell/menu/schema.ts:117` | File | `new-window` | New Window | — (native/shell) | kept (U1) | `F25.file.new-window` — File › New Window opens a second window |
| 4 `src/app/shell/menu/schema.ts:118` | File | `open` | Open… | MOD+O | kept (U1/U5) | `F25.file.open` — File › Open… (MOD+O) opens a `.fig`/`.pen` file |
| 5 `src/app/shell/menu/schema.ts:119` | File | `open-recent` | Open Recent | — (native) | kept (U1) | `F25.file.open-recent` — File › Open Recent lists and opens a recent file |
| 6 `src/app/shell/menu/schema.ts:122` | File | `place-image` | Place Image… | MOD+SHIFT+K | kept (U6) | `F25.file.place-image` — File › Place Image… (⇧⌘K) places an image in the view |
| 7 `src/app/shell/menu/schema.ts:127` | File | `open-tour` | Open the Tour | — (shell) | kept (U1) | `F25.file.open-tour` — File › Open the Tour opens the tour document |
| 8 `src/app/shell/menu/schema.ts:130` | File | `diagnostics` | Diagnostics… | — (shell) | kept (U1) | `F25.file.diagnostics` — File › Diagnostics… opens Settings › Diagnostics |
| 9 `src/app/shell/menu/schema.ts:135` | File | `save` | Save | MOD+S | kept (U1/U5) | `F25.file.save` — File › Save (MOD+S) writes the open file |
| 10 `src/app/shell/menu/schema.ts:136` | File | `save-as` | Save As… | MOD+SHIFT+S | kept (U1/U5) | `F25.file.save-as` — File › Save As… (⇧⌘S) writes to a new path |
| 11 `src/app/shell/menu/schema.ts:137` | File | `save-to` | Save To… | — | kept (U1/U5) | `F25.file.save-to` — File › Save To… opens the save-to dialog |
| 12 `src/app/shell/menu/schema.ts:139` | File | `save-version` | Save to Version History… | ALT+MOD+S | dropped — cloud (ADR-003) | — |
| 13 `src/app/shell/menu/schema.ts:144` | File | `version-history` | Show Version History | — | dropped — cloud (ADR-003) | — |
| 14 `src/app/shell/menu/schema.ts:147` | File | `export-selection` | Export Selection | MOD+SHIFT+E (exports PNG) | kept (U6) | `F25.file.export-selection` — File › Export Selection (⇧⌘E) exports PNG of selection |
| 15 `src/app/shell/menu/schema.ts:153` | File › Export Selection | `export-png` | PNG | — | kept (U6) | `F25.file.export-png` — File › Export Selection › PNG writes a PNG |
| 16 `src/app/shell/menu/schema.ts:158` | File › Export Selection | `export-svg` | SVG | — | kept (U6) | `F25.file.export-svg` — File › Export Selection › SVG writes an SVG |
| 17 `src/app/shell/menu/schema.ts:98` | File › Export Selection | `export-pptx` | PPTX | — | dropped — ADR-006 (`EXTRA_EXPORT_FORMATS_INCLUDED=false`, `src/constants.ts:26`) | — |
| 18 `src/app/shell/menu/schema.ts:103` | File › Export Selection | `export-drawio` | draw.io | — | dropped — ADR-006 (`EXTRA_EXPORT_FORMATS_INCLUDED=false`) | — |
| 19 `src/app/shell/menu/schema.ts:164` | File › Export Selection | `export-fig` | .fig | — | kept (U6) | `F25.file.export-fig` — File › Export Selection › .fig writes a `.fig` |
| 20 `src/app/shell/menu/schema.ts:172` | File | `export-pdf` | Export Frames to PDF… | — | kept (U6) | `F25.file.export-pdf` — File › Export Frames to PDF… writes a PDF per frame |
| 21 `src/app/shell/menu/schema.ts:178` | File | `export-video` | Export Prototype as Video… | — | dropped — later (ADR-007 prototype video) | — |
| 22 `src/app/shell/menu/schema.ts:186` | File | `autosave` | Autosave (checkbox) | — (local-file only) | kept (U5, F14) | `F25.file.autosave` — File › Autosave toggles autosave for a local file |
| 23 `src/app/shell/menu/schema.ts:187` | File | `close` | Close Tab | MOD+W | kept (U1) | `F25.file.close` — File › Close Tab (MOD+W) closes the active tab |
| 24 `src/app/shell/menu/schema.ts:189` | File | `previous-tab` | Select Previous Tab | Ctrl+Shift+Tab | kept (U1) | `F25.file.previous-tab` — File › Select Previous Tab (Ctrl+Shift+Tab) |
| 25 `src/app/shell/menu/schema.ts:190` | File | `next-tab` | Select Next Tab | Ctrl+Tab | kept (U1) | `F25.file.next-tab` — File › Select Next Tab (Ctrl+Tab) |
| 26 `src/app/shell/menu/schema.ts:193` | File | `settings` | Settings… | MOD+, | kept (U1) | `F25.file.settings` — File › Settings… (MOD+,) opens Settings |
| 27 `src/app/shell/menu/schema.ts:201` | Edit | `edit.undo` | Undo | MOD+Z (command `edit.undo`) | kept (U2) | `F25.edit.undo` — Edit › Undo (MOD+Z) undoes the last change |
| 28 `src/app/shell/menu/schema.ts:206` | Edit | `edit.redo` | Redo | MOD+SHIFT+Z, MOD+Y (command) | kept (U2) | `F25.edit.redo` — Edit › Redo (⇧⌘Z) redoes the undone change |
| 29 `src/app/shell/menu/schema.ts:211` | Edit | `copy` | Copy | MOD+C | kept (U2/U6) | `F25.edit.copy` — Edit › Copy (MOD+C) copies the selection |
| 30 `src/app/shell/menu/schema.ts:212` | Edit | `cut` | Cut | MOD+X | kept (U2/U6) | `F25.edit.cut` — Edit › Cut (MOD+X) copies and deletes the selection |
| 31 `src/app/shell/menu/schema.ts:213` | Edit | `paste` | Paste | MOD+V | kept (U2/U6) | `F25.edit.paste` — Edit › Paste (MOD+V) pastes at the copied position |
| 32 `src/app/shell/menu/schema.ts:214` | Edit | `paste-to-replace` | Paste to replace | MOD+SHIFT+R | kept (U2) | `F25.edit.paste-to-replace` — Edit › Paste to replace (⇧⌘R) |
| 33 `src/app/shell/menu/schema.ts:215` | Edit | `replace-in-instance` | Replace inside instance | ALT+SHIFT+R | kept (U4) | `F25.edit.replace-in-instance` — Edit › Replace inside instance (⌥⇧R) |
| 34 `src/app/shell/menu/schema.ts:217` | Edit | `selection.duplicate` | Duplicate | MOD+D (command) | kept (U2) | `F25.edit.duplicate` — Edit › Duplicate (MOD+D) duplicates the selection |
| 35 `src/app/shell/menu/schema.ts:222` | Edit | `selection.delete` | Delete | ⌫ / Delete (command) | kept (U2) | `F25.edit.delete` — Edit › Delete removes the selection |
| 36 `src/app/shell/menu/schema.ts:226` | Edit | `selection.rename` | Rename Selection… | MOD+R | kept (U3/U4) | `F25.edit.rename` — Edit › Rename Selection… (MOD+R) renames the selected layer |
| 37 `src/app/shell/menu/schema.ts:229` | Edit | `selection.selectAll` | Select All | MOD+A (command) | kept (U2) | `F25.edit.select-all` — Edit › Select All (MOD+A) selects every layer |
| 38 `src/app/shell/menu/schema.ts:234` | Edit | `selection.selectInverse` | Select Inverse | MOD+SHIFT+A (command) | kept (U2) | `F25.edit.select-inverse` — Edit › Select Inverse (⇧⌘A) |
| 39 `src/app/shell/menu/schema.ts:239` | Edit | `find-layers` | Find Layers… | MOD+F | kept (U3) | `F25.edit.find-layers` — Edit › Find Layers… (MOD+F) searches layers |
| 40 `src/app/shell/menu/schema.ts:251` | View | `view.zoom100` | Zoom to 100% | MOD+0, Shift+0 (command) | kept (U2) | `F25.view.zoom100` — View › Zoom to 100% |
| 41 `src/app/shell/menu/schema.ts:256` | View | `view.zoomFit` | Zoom to Fit | MOD+1, Shift+1 (command) | kept (U2) | `F25.view.zoom-fit` — View › Zoom to Fit |
| 42 `src/app/shell/menu/schema.ts:261` | View | `view.zoomSelection` | Zoom to Selection | MOD+2, Shift+2 (command) | kept (U2) | `F25.view.zoom-selection` — View › Zoom to Selection |
| 43 `src/app/shell/menu/schema.ts:265` | View | `zoom-in` | Zoom In | MOD+= | kept (U2) | `F25.view.zoom-in` — View › Zoom In (MOD+=) |
| 44 `src/app/shell/menu/schema.ts:266` | View | `zoom-out` | Zoom Out | MOD+- | kept (U2) | `F25.view.zoom-out` — View › Zoom Out (MOD+-) |
| 45 `src/app/shell/menu/schema.ts:269` | View | `view-zoom-tool` | Zoom Tool | Z (keymap) | kept (U2) | `F25.view.zoom-tool` — View › Zoom Tool picks the zoom tool |
| 46 `src/app/shell/menu/schema.ts:272` | View | `view.zoomPreviousFrame` | Zoom to Previous Frame | SHIFT+N (command) | kept (U2) | `F25.view.zoom-previous-frame` — View › Zoom to Previous Frame |
| 47 `src/app/shell/menu/schema.ts:276` | View | `view.zoomNextFrame` | Zoom to Next Frame | N (command) | kept (U2) | `F25.view.zoom-next-frame` — View › Zoom to Next Frame |
| 48 `src/app/shell/menu/schema.ts:277` | View | `view.previousPage` | Previous Page | PageUp (command) | kept (U3) | `F25.view.previous-page` — View › Previous Page (PageUp) |
| 49 `src/app/shell/menu/schema.ts:278` | View | `view.nextPage` | Next Page | PageDown (command) | kept (U3) | `F25.view.next-page` — View › Next Page (PageDown) |
| 50 `src/app/shell/menu/schema.ts:280` | View | `view-split-right` | Split Right | — | kept (U2) | `F25.view.split-right` — View › Split Right adds a pane to the right |
| 51 `src/app/shell/menu/schema.ts:281` | View | `view-split-down` | Split Down | — | kept (U2) | `F25.view.split-down` — View › Split Down adds a pane below |
| 52 `src/app/shell/menu/schema.ts:284` | View | `variables` | Variables… | — | kept (U4) | `F25.view.variables` — View › Variables… opens the variables dialog |
| 53 `src/app/shell/menu/schema.ts:292` | View | `view-rulers` | Rulers (checkbox) | SHIFT+R | kept (U2) | `F25.view.rulers` — View › Rulers (⇧R) toggles canvas rulers |
| 54 `src/app/shell/menu/schema.ts:294` | View | `view-annotations` | Annotations (checkbox) | — | kept (U2) | `F25.view.annotations` — View › Annotations toggles annotations |
| 55 `src/app/shell/menu/schema.ts:297` | View | `view-layout-grids` | Layout Grids (checkbox) | CTRL+SHIFT+4 / mac CTRL+G | kept (U2) | `F25.view.layout-grids` — View › Layout Grids toggles all layout grids |
| 56 `src/app/shell/menu/schema.ts:305` | View | `view-pixel-grid` | Pixel Grid (checkbox) | SHIFT+' | kept (U2) | `F25.view.pixel-grid` — View › Pixel Grid toggles the pixel grid |
| 57 `src/app/shell/menu/schema.ts:307` | View | `view-multiplayer-cursors` | Multiplayer Cursors (checkbox) | ALT+MOD+\ | kept — presence/agent cursors kept by ADR-002 (rooms P2P dropped ADR-003) | `F25.view.multiplayer-cursors` — View › Multiplayer Cursors toggles remote cursors |
| 58 `src/app/shell/menu/schema.ts:312` | View | `view-comments` | Comments (checkbox) | SHIFT+C | kept (U4) | `F25.view.comments` — View › Comments toggles comment pins |
| 59 `src/app/shell/menu/schema.ts:315` | View | `view-layers-panel` | Layers Panel (checkbox) | — (shell) | kept (U3) | `F25.view.layers-panel` — View › Layers Panel toggles the left sidebar |
| 60 `src/app/shell/menu/schema.ts:316` | View | `view-properties-panel` | Design Panel (checkbox) | — (shell) | kept (U3) | `F25.view.design-panel` — View › Design Panel toggles the properties panel |
| 61 `src/app/shell/menu/schema.ts:319` | View › Theme | `theme` | Theme | — (submenu) | kept (U1) | `F25.view.theme` — View › Theme opens the light/dark/auto submenu |
| 62 `src/app/shell/menu/schema.ts:322` | View › Theme | `theme-light` | Light (checkbox) | — (shell) | kept (U1) | `F25.view.theme-light` — View › Theme › Light sets the light theme |
| 63 `src/app/shell/menu/schema.ts:323` | View › Theme | `theme-dark` | Dark (checkbox) | — (shell) | kept (U1) | `F25.view.theme-dark` — View › Theme › Dark sets the dark theme |
| 64 `src/app/shell/menu/schema.ts:324` | View › Theme | `theme-auto` | Auto (checkbox) | — (shell) | kept (U1) | `F25.view.theme-auto` — View › Theme › Auto follows the OS theme |
| 65 | View | `language` | Language | — | dropped for native — browser-only target (`target: 'browser'`), web build dropped (ADR-003) | — | `src/app/shell/menu/schema.ts:327` |
| 66 `src/app/shell/menu/schema.ts:330` | View › Preferences | `preferences` | Preferences | — (submenu) | kept (U1) | `F25.view.preferences` — View › Preferences opens the snap submenu |
| 67 `src/app/shell/menu/schema.ts:334` | View › Preferences | `snap-geometry` | Snap to Geometry (checkbox) | — (shell) | kept (U2) | `F25.view.snap-geometry` — View › Preferences › Snap to Geometry |
| 68 `src/app/shell/menu/schema.ts:340` | View › Preferences | `snap-objects` | Snap to Objects (checkbox) | — (shell) | kept (U2) | `F25.view.snap-objects` — View › Preferences › Snap to Objects |
| 69 `src/app/shell/menu/schema.ts:346` | View › Preferences | `snap-pixel-grid` | Snap to Pixel Grid (checkbox) | MOD+SHIFT+' | kept (U2) | `F25.view.snap-pixel-grid` — View › Preferences › Snap to Pixel Grid |
| 70 `src/app/shell/menu/schema.ts:355` | View | `toggle-ui` | Toggle UI | MOD+\ | kept (U1) | `F25.view.toggle-ui` — View › Toggle UI (MOD+\) hides/shows the chrome |
| 71 `src/app/shell/menu/schema.ts:356` | View | `toggle-preview` | Preview | MOD+ALT+↩ | kept (U2/U4, F11) | `F25.view.preview` — View › Preview enters play/preview mode |
| 72 `src/app/shell/menu/schema.ts:357` | View | `present` | Present | MOD+↩ | dropped — later (ADR-007 Slides/Present) | — |
| 73 `src/app/shell/menu/schema.ts:359` | View | `view-shader-mode` | Shader Mode | — | dropped — later (ADR-007 GLSL shader editor) | — |
| 74 `src/app/shell/menu/schema.ts:366` | View | `keyboard-shortcuts` | Keyboard Shortcuts | — (`?` also) | kept (U1) | `F25.view.keyboard-shortcuts` — View › Keyboard Shortcuts opens the shortcut sheet |
| 75 `src/app/shell/menu/schema.ts:368` | View | `profiler` | Profiler (checkbox) | — | dropped for native — browser-only target, web build dropped (ADR-003) | — |
| 76 `src/app/shell/menu/schema.ts:370` | View | `dev-tools` | Developer Tools | CmdOrCtrl+Alt+I (native) | kept (U1, native target) | `F25.view.dev-tools` — View › Developer Tools opens the web inspector |
| 77 `src/app/shell/menu/schema.ts:381` | Object | `selection.group` | Group Selection | MOD+G (command) | kept (U2) | `F25.object.group` — Object › Group Selection (MOD+G) |
| 78 `src/app/shell/menu/schema.ts:383` | Object | `selection.frameSelection` | Frame Selection | MOD+ALT+G (command) | kept (U2) | `F25.object.frame-selection` — Object › Frame Selection (⌥⌘G) |
| 79 `src/app/shell/menu/schema.ts:387` | Object | `selection.ungroup` | Ungroup Selection | MOD+SHIFT+G (command) | kept (U2) | `F25.object.ungroup` — Object › Ungroup Selection (⇧⌘G) |
| 80 `src/app/shell/menu/schema.ts:390` | Object | `insert-icon` | Insert Icon… | — | kept (U4/U3) | `F25.object.insert-icon` — Object › Insert Icon… opens the icon picker |
| 81 `src/app/shell/menu/schema.ts:395` | Object | `insert-script` | Insert Script… | — | dropped — later (ADR-004 no JS v1, ADR-007 script layers) | — |
| 82 `src/app/shell/menu/schema.ts:400` | Object | `goodies` | Goodies… | — | dropped — ADR-006 | — |
| 83 `src/app/shell/menu/schema.ts:406` | Object | `selection.toggleMask` | Use as Mask | Control+Meta+M, MOD+ALT+M (command) | kept (U2) | `F25.object.toggle-mask` — Object › Use as Mask (⌥⌘M) |
| 84 `src/app/shell/menu/schema.ts:411` | Object | `selection.toggleVisibility` | Show/Hide | MOD+SHIFT+H (command) | kept (U2/U3) | `F25.object.toggle-visibility` — Object › Show/Hide (⇧⌘H) |
| 85 `src/app/shell/menu/schema.ts:416` | Object | `selection.toggleLock` | Lock/Unlock | MOD+SHIFT+L (command) | kept (U2/U3) | `F25.object.toggle-lock` — Object › Lock/Unlock (⇧⌘L) |
| 86 `src/app/shell/menu/schema.ts:422` | Object | `selection.flipHorizontal` | Flip Horizontal | SHIFT+H (command) | kept (U2) | `F25.object.flip-horizontal` — Object › Flip Horizontal (⇧H) |
| 87 `src/app/shell/menu/schema.ts:427` | Object | `selection.flipVertical` | Flip Vertical | SHIFT+V (command) | kept (U2) | `F25.object.flip-vertical` — Object › Flip Vertical (⇧V) |
| 88 `src/app/shell/menu/schema.ts:433` | Object | `selection.booleanUnion` | Union selection | ALT+SHIFT+U (command) | kept (U2) | `F25.object.union` — Object › Union selection (⌥⇧U) |
| 89 `src/app/shell/menu/schema.ts:438` | Object | `selection.booleanSubtract` | Subtract selection | ALT+SHIFT+S (command) | kept (U2) | `F25.object.subtract` — Object › Subtract selection (⌥⇧S) |
| 90 `src/app/shell/menu/schema.ts:443` | Object | `selection.booleanIntersect` | Intersect selection | ALT+SHIFT+I (command) | kept (U2) | `F25.object.intersect` — Object › Intersect selection (⌥⇧I) |
| 91 `src/app/shell/menu/schema.ts:448` | Object | `selection.booleanExclude` | Exclude selection | ALT+SHIFT+E (command) | kept (U2) | `F25.object.exclude` — Object › Exclude selection (⌥⇧E) |
| 92 `src/app/shell/menu/schema.ts:452` | Object | `selection.flatten` | Flatten | ALT+SHIFT+F (command) | kept (U2) | `F25.object.flatten` — Object › Flatten (⌥⇧F) |
| 93 `src/app/shell/menu/schema.ts:454` | Object | `selection.outlineText` | Outline text | — | kept (U2) | `F25.object.outline-text` — Object › Outline text turns text into vectors |
| 94 `src/app/shell/menu/schema.ts:459` | Object | `selection.outlineStroke` | Outline stroke | — | kept (U2) | `F25.object.outline-stroke` — Object › Outline stroke |
| 95 `src/app/shell/menu/schema.ts:465` | Object | `selection.createComponent` | Create Component | MOD+ALT+K (command) | kept (U4) | `F25.object.create-component` — Object › Create Component (⌥⌘K) |
| 96 `src/app/shell/menu/schema.ts:470` | Object | `selection.createComponentSet` | Combine as variants | — (context) | kept (U4) | `F25.object.create-component-set` — Object › Combine as variants |
| 97 `src/app/shell/menu/schema.ts:475` | Object | `selection.createInstance` | Create Instance | — | kept (U4) | `F25.object.create-instance` — Object › Create Instance |
| 98 `src/app/shell/menu/schema.ts:480` | Object | `selection.createSlot` | Create Slot | — | kept (U4) | `F25.object.create-slot` — Object › Create Slot |
| 99 `src/app/shell/menu/schema.ts:485` | Object | `selection.convertToFrame` | Convert to Frame | — | kept (U4) | `F25.object.convert-to-frame` — Object › Convert to Frame |
| 100 `src/app/shell/menu/schema.ts:490` | Object | `selection.goToMainComponent` | Go to Main Component | — | kept (U4) | `F25.object.go-to-main-component` — Object › Go to Main Component |
| 101 `src/app/shell/menu/schema.ts:495` | Object | `selection.detachInstance` | Detach Instance | MOD+ALT+B (command) | kept (U4) | `F25.object.detach-instance` — Object › Detach Instance (⌥⌘B) |
| 102 `src/app/shell/menu/schema.ts:500` | Object | `selection.pushInstanceOverrides` | Push Changes to Main Component | — | kept (U4) | `F25.object.push-overrides` — Object › Push Changes to Main Component |
| 103 `src/app/shell/menu/schema.ts:505` | Object | `selection.resetInstanceOverrides` | Reset All Changes | — | kept (U4) | `F25.object.reset-overrides` — Object › Reset All Changes |
| 104 `src/app/shell/menu/schema.ts:510` | Object | `selection.detachIcon` | Detach Icon | — | kept (U4) | `F25.object.detach-icon` — Object › Detach Icon |
| 105 | Object | `selection.moveToPage` | Move to Page | — | kept — editor command; native menu omits browser-target item (`target: 'browser'`) | `F25.object.move-to-page` — Object › Move to Page (command palette); `src/app/shell/menu/schema.ts:516` |
| 106 `src/app/shell/menu/schema.ts:522` | Object | `selection.bringForward` | Bring Forward | MOD+] (command) | kept (U2) | `F25.object.bring-forward` — Object › Bring Forward (⌘]) |
| 107 `src/app/shell/menu/schema.ts:527` | Object | `selection.bringToFront` | Bring to Front | ] (command) | kept (U2) | `F25.object.bring-to-front` — Object › Bring to Front (]) |
| 108 `src/app/shell/menu/schema.ts:532` | Object | `selection.sendBackward` | Send Backward | MOD+[ (command) | kept (U2) | `F25.object.send-backward` — Object › Send Backward (⌘[) |
| 109 `src/app/shell/menu/schema.ts:537` | Object | `selection.sendToBack` | Send to Back | [ (command) | kept (U2) | `F25.object.send-to-back` — Object › Send to Back ([) |
| 110 `src/app/shell/menu/schema.ts:547` | Text | `text.bold` | Bold | MOD+B | kept (U2/U3) | `F25.text.bold` — Text › Bold (MOD+B) |
| 111 `src/app/shell/menu/schema.ts:548` | Text | `text.italic` | Italic | MOD+I | kept (U2/U3) | `F25.text.italic` — Text › Italic (MOD+I) |
| 112 `src/app/shell/menu/schema.ts:549` | Text | `text.underline` | Underline | MOD+U | kept (U2/U3) | `F25.text.underline` — Text › Underline (MOD+U) |
| 113 `src/app/shell/menu/schema.ts:553` | Text | `text-add-link` | Add Link | — | kept — editor command; native menu omits browser-target item | `F25.text.add-link` — Text › Add Link (command palette) |
| 114 `src/app/shell/menu/schema.ts:565` | Arrange | `selection.wrapInAutoLayout` | Wrap in Auto Layout | SHIFT+A (command) | kept (U3) | `F25.arrange.wrap-auto-layout` — Arrange › Wrap in Auto Layout (⇧A) |
| 115 `src/app/shell/menu/schema.ts:571` | Arrange | `remove-auto-layout` | Remove Auto Layout | SHIFT+ALT+A | kept (U3) | `F25.arrange.remove-auto-layout` — Arrange › Remove Auto Layout (⌥⇧A) |
| 116 `src/app/shell/menu/schema.ts:576` | Arrange | `arrange.align-left` | Align Left | ALT+A | kept (U2) | `F25.arrange.align-left` — Arrange › Align Left (⌥A) |
| 117 `src/app/shell/menu/schema.ts:577` | Arrange | `arrange.align-center` | Align Center | ALT+H | kept (U2) | `F25.arrange.align-center` — Arrange › Align Center (⌥H) |
| 118 `src/app/shell/menu/schema.ts:578` | Arrange | `arrange.align-right` | Align Right | ALT+D | kept (U2) | `F25.arrange.align-right` — Arrange › Align Right (⌥D) |
| 119 `src/app/shell/menu/schema.ts:580` | Arrange | `arrange.align-top` | Align Top | ALT+W | kept (U2) | `F25.arrange.align-top` — Arrange › Align Top (⌥W) |
| 120 `src/app/shell/menu/schema.ts:581` | Arrange | `arrange.align-middle` | Align Middle | ALT+V | kept (U2) | `F25.arrange.align-middle` — Arrange › Align Middle (⌥V) |
| 121 `src/app/shell/menu/schema.ts:582` | Arrange | `arrange.align-bottom` | Align Bottom | ALT+S | kept (U2) | `F25.arrange.align-bottom` — Arrange › Align Bottom (⌥S) |
| 122 `src/app/shell/menu/schema.ts:585` | Arrange | `selection.distributeHorizontal` | Distribute Horizontal Spacing | CTRL+ALT+H (command) | kept (U2) | `F25.arrange.distribute-h` — Arrange › Distribute Horizontal Spacing (⌃⌥H) |
| 123 `src/app/shell/menu/schema.ts:590` | Arrange | `selection.distributeVertical` | Distribute Vertical Spacing | CTRL+ALT+V (command) | kept (U2) | `F25.arrange.distribute-v` — Arrange › Distribute Vertical Spacing (⌃⌥V) |
| 124 `src/app/shell/menu/schema.ts:595` | Arrange | `selection.tidyUp` | Tidy Up | CTRL+ALT+T (command) | kept (U2) | `F25.arrange.tidy-up` — Arrange › Tidy Up (⌃⌥T) |
| 125 `src/app/shell/menu/schema.ts:597` | Arrange | `selection.packHorizontal` | Pack Horizontal | — | kept (U2) | `F25.arrange.pack-h` — Arrange › Pack Horizontal |
| 126 `src/app/shell/menu/schema.ts:601` | Arrange | `selection.packVertical` | Pack Vertical | — | kept (U2) | `F25.arrange.pack-v` — Arrange › Pack Vertical |
| 127 `src/app/shell/menu/schema.ts:603` | Arrange | `arrange-layout` | Auto Arrange | — (submenu) | kept (U2) | `F25.arrange.auto-arrange` — Arrange › Auto Arrange opens the submenu |
| 128 `src/app/shell/menu/schema.ts:607` | Arrange › Auto Arrange | `selection.arrangeSpread` | Spread Apart | — | kept (U2) | `F25.arrange.spread-apart` — Arrange › Auto Arrange › Spread Apart |
| 129 `src/app/shell/menu/schema.ts:612` | Arrange › Auto Arrange | `selection.arrangeCompact` | Spread and Compact | — | kept (U2) | `F25.arrange.spread-compact` — Arrange › Auto Arrange › Spread and Compact |
| 130 `src/app/shell/menu/schema.ts:617` | Arrange › Auto Arrange | `selection.arrangePack` | Pack into Rows | — | kept (U2) | `F25.arrange.pack-rows` — Arrange › Auto Arrange › Pack into Rows |
| 131 `src/app/shell/menu/schema.ts:623` | Arrange › Auto Arrange | `selection.arrangeFlowDown` | Flow, Top to Bottom | — | kept (U2) | `F25.arrange.flow-down` — Arrange › Auto Arrange › Flow, Top to Bottom |
| 132 `src/app/shell/menu/schema.ts:628` | Arrange › Auto Arrange | `selection.arrangeFlowRight` | Flow, Left to Right | — | kept (U2) | `F25.arrange.flow-right` — Arrange › Auto Arrange › Flow, Left to Right |
| 133 `src/app/shell/menu/schema.ts:633` | Arrange › Auto Arrange | `selection.arrangeTreeDown` | Tree, Top to Bottom | — | kept (U2) | `F25.arrange.tree-down` — Arrange › Auto Arrange › Tree, Top to Bottom |
| 134 `src/app/shell/menu/schema.ts:638` | Arrange › Auto Arrange | `selection.arrangeTreeRight` | Tree, Left to Right | — | kept (U2) | `F25.arrange.tree-right` — Arrange › Auto Arrange › Tree, Left to Right |
| 135 `src/app/shell/menu/schema.ts:643` | Arrange › Auto Arrange | `selection.arrangeRadial` | Radial Map | — | kept (U2) | `F25.arrange.radial` — Arrange › Auto Arrange › Radial Map |
| 136 `src/app/shell/menu/schema.ts:647` | Arrange › Auto Arrange | `selection.arrangeNetwork` | Network | — | kept (U2) | `F25.arrange.network` — Arrange › Auto Arrange › Network |
| 137 `src/app/shell/menu/schema.ts:657` | Help | `check-updates` | Check for Updates… | — (shell) | kept (U1, native) | `F25.help.check-updates` — Help › Check for Updates… |
| 138 `src/app/shell/menu/schema.ts:659` | Help | `about` | About Pairdraw | — | kept (U1, native) | `F25.help.about` — Help › About Pairdraw opens the About panel |
| 139 `src/app/shell/menu/schema.ts:671` | App menu (macOS) | `about` | About Pairdraw | — | kept (U1) | `F25.app.about` — App menu › About Pairdraw |
| 140 `src/app/shell/menu/schema.ts:672` | App menu (macOS) | `check-updates` | Check for Updates… | — | kept (U1) | `F25.app.check-updates` — App menu › Check for Updates… |
| 141 `src/app/shell/menu/schema.ts:673` | App menu (macOS) | `settings` | Settings… | MOD+, | kept (U1) | `F25.app.settings` — App menu › Settings… |
| 142 `src/app/shell/menu/schema.ts:674` | App menu (macOS) | `quit` | Quit Pairdraw | MOD+Q | kept (U1) | `F25.app.quit` — App menu › Quit Pairdraw (MOD+Q) |

Citations: `src/app/shell/menu/schema.ts:109-662` (schema), `:670-675` (app items), `:78-107` (settings/about/updates/extra items); command keys `packages/vue/src/editor/commands/registry.ts:9-150`; feature flag `src/constants.ts:26`; menu feature gating `src/app/shell/menu/features.ts:11-16`.

### 3.2 Keyboard registry shortcuts (`src/app/shell/keyboard/registry.ts`, `:337-544`)

Command shortcuts pull keys from `EDITOR_COMMAND_METADATA` (`packages/vue/src/editor/commands/registry.ts:9-150`).

| Shortcut id | Label / action | Keys | Kept / dropped (ADR) | Proposed F25 row |
|---|---|---|---|---|
| `selection.createComponent` | Create Component | MOD+ALT+K | kept (U4) | `F25.key.create-component` `src/app/shell/keyboard/registry.ts:339` |
| `selection.detachInstance` | Detach Instance | MOD+ALT+B | kept (U4) | `F25.key.detach-instance` `src/app/shell/keyboard/registry.ts:340` |
| `selection.createComponentSet` | Combine as variants | — (no keybinding) | kept (U4) | — `src/app/shell/keyboard/registry.ts:341` |
| `selection.toggleMask` | Use as Mask | Control+Meta+M, MOD+ALT+M | kept (U2) | `F25.key.toggle-mask` `src/app/shell/keyboard/registry.ts:342` |
| `selection.toggleVisibility` | Show/Hide | MOD+SHIFT+H | kept (U2) | `F25.key.toggle-visibility` `src/app/shell/keyboard/registry.ts:343` |
| `selection.toggleLock` | Lock/Unlock | MOD+SHIFT+L | kept (U2) | `F25.key.toggle-lock` `src/app/shell/keyboard/registry.ts:344` |
| `selection.flipHorizontal` | Flip Horizontal | SHIFT+H | kept (U2) | `F25.key.flip-h` `src/app/shell/keyboard/registry.ts:345` |
| `selection.flipVertical` | Flip Vertical | SHIFT+V | kept (U2) | `F25.key.flip-v` `src/app/shell/keyboard/registry.ts:346` |
| `selection.tidyUp` | Tidy Up | CTRL+ALT+T | kept (U2) | `F25.key.tidy-up` `src/app/shell/keyboard/registry.ts:347` |
| `selection.distributeHorizontal` | Distribute Horizontal Spacing | CTRL+ALT+H | kept (U2) | `F25.key.distribute-h` `src/app/shell/keyboard/registry.ts:348` |
| `selection.distributeVertical` | Distribute Vertical Spacing | CTRL+ALT+V | kept (U2) | `F25.key.distribute-v` `src/app/shell/keyboard/registry.ts:349` |
| `copy-properties` `src/app/shell/keyboard/registry.ts:352` | Copy Properties | MOD+ALT+C | kept (U2) | `F25.key.copy-properties` |
| `paste-properties` `src/app/shell/keyboard/registry.ts:357` | Paste Properties | MOD+ALT+V | kept (U2) | `F25.key.paste-properties` |
| `export-selection-png` `src/app/shell/keyboard/registry.ts:362` | Export Selection as PNG | MOD+SHIFT+E | kept (U6) | `F25.key.export-selection-png` |
| `save-as` | Save As… | MOD+SHIFT+S (global) | kept (U5) | `F25.key.save-as` `src/app/shell/keyboard/registry.ts:367` |
| `save-version` | Save to Version History… | MOD+ALT+S | dropped — cloud (ADR-003) | — `src/app/shell/keyboard/registry.ts:373` |
| `selection.ungroup` | Ungroup Selection | MOD+SHIFT+G | kept (U2) | `F25.key.ungroup` `src/app/shell/keyboard/registry.ts:379` |
| `edit.redo` | Redo | MOD+SHIFT+Z, MOD+Y | kept (U2) | `F25.key.redo` `src/app/shell/keyboard/registry.ts:379` |
| `toggle-preview` | Preview | MOD+ALT+Enter | kept (U2) | `F25.key.toggle-preview` `src/app/shell/keyboard/registry.ts:381` |
| `present` | Present | MOD+Enter | dropped — later (ADR-007) | — `src/app/shell/keyboard/registry.ts:171` |
| `toggle-rulers` `src/app/shell/keyboard/registry.ts:388` | Toggle Rulers | SHIFT+R | kept (U2) | `F25.key.toggle-rulers` |
| `toggle-multiplayer-cursors` `src/app/shell/keyboard/registry.ts:396` | Toggle Multiplayer Cursors | MOD+ALT+\ | kept — presence kept (ADR-002) | `F25.key.toggle-multiplayer-cursors` |
| `toggle-layout-grids` `src/app/shell/keyboard/registry.ts:294` | Toggle Layout Grids | mac Control+G, else Control+Shift+Digit4 | kept (U2) | `F25.key.toggle-layout-grids` |
| `toggle-pixel-grid` `src/app/shell/keyboard/registry.ts:403` | Toggle Pixel Grid | Shift+Quote | kept (U2) | `F25.key.toggle-pixel-grid` |
| `toggle-pixel-grid-snap` `src/app/shell/keyboard/registry.ts:408` | Toggle Snap to Pixel Grid | MOD+SHIFT+Quote | kept (U2) | `F25.key.toggle-pixel-grid-snap` |
| `toggle-ui` | Toggle UI | MOD+\ | kept (U1) | `F25.key.toggle-ui` `src/app/shell/keyboard/registry.ts:414` |
| `toggle-ai` `src/app/shell/keyboard/registry.ts:419` | Toggle AI Chat | MOD+J (`CHAT_COLUMN_SHORTCUT` fallback) | dropped — ADR-002 | — |
| `toggle-comments` `src/app/shell/keyboard/registry.ts:424` | Toggle Comments on Canvas | SHIFT+C | kept (U4) | `F25.key.toggle-comments` |
| `open-settings` `src/app/shell/keyboard/registry.ts:429` | Open Settings | MOD+, (global) | kept (U1) | `F25.key.open-settings` |
| `zoom-in` | Zoom In | MOD+=, MOD+SHIFT+= (global) | kept (U2) | `F25.key.zoom-in` `src/app/shell/keyboard/registry.ts:435` |
| `zoom-out` | Zoom Out | MOD+- (global) | kept (U2) | `F25.key.zoom-out` `src/app/shell/keyboard/registry.ts:441` |
| `zoom-in-unmodified` `src/app/shell/keyboard/registry.ts:447` | Zoom In | SHIFT+= | kept (U2) | `F25.key.zoom-in-unmodified` |
| `zoom-out-unmodified` `src/app/shell/keyboard/registry.ts:452` | Zoom Out | - | kept (U2) | `F25.key.zoom-out-unmodified` |
| `close-tab` `src/app/shell/keyboard/registry.ts:457` | Close Tab | MOD+W | kept (U1) | `F25.key.close-tab` |
| `new-design` `src/app/shell/keyboard/registry.ts:462` | New Design | MOD+N | kept (U1) | `F25.key.new-design` |
| `new-tab` | New Tab | MOD+T | kept (U1) | `F25.key.new-tab` `src/app/shell/keyboard/registry.ts:467` |
| `next-tab` | Select Next Tab | Control+Tab (global) | kept (U1) | `F25.key.next-tab` `src/app/shell/keyboard/registry.ts:472` |
| `previous-tab` | Select Previous Tab | Control+Shift+Tab (global) | kept (U1) | `F25.key.previous-tab` `src/app/shell/keyboard/registry.ts:478` |
| `rename-selection` `src/app/shell/keyboard/registry.ts:484` | Rename Selection… | MOD+R | kept (U3) | `F25.key.rename-selection` |
| `edit.undo` | Undo | MOD+Z | kept (U2) | `F25.key.undo` `src/app/shell/keyboard/registry.ts:488` |
| `view.zoom100` | Zoom to 100% | MOD+0, Shift+0 | kept (U2) | `F25.key.zoom100` `src/app/shell/keyboard/registry.ts:488` |
| `view.zoomFit` | Zoom to Fit | MOD+1, Shift+1 | kept (U2) | `F25.key.zoom-fit` `src/app/shell/keyboard/registry.ts:488` |
| `view.zoomSelection` | Zoom to Selection | MOD+2, Shift+2 | kept (U2) | `F25.key.zoom-selection` `src/app/shell/keyboard/registry.ts:488` |
| `view.zoomNextFrame` | Zoom to Next Frame | N | kept (U2) | `F25.key.zoom-next-frame` `src/app/shell/keyboard/registry.ts:488` |
| `view.zoomPreviousFrame` | Zoom to Previous Frame | SHIFT+N | kept (U2) | `F25.key.zoom-previous-frame` `src/app/shell/keyboard/registry.ts:488` |
| `view.nextPage` | Next Page | PageDown | kept (U3) | `F25.key.next-page` `src/app/shell/keyboard/registry.ts:488` |
| `view.previousPage` | Previous Page | PageUp | kept (U3) | `F25.key.previous-page` `src/app/shell/keyboard/registry.ts:488` |
| `selection.selectParent` | Select Parent | Shift+Enter, Backslash | kept (U2) | `F25.key.select-parent` `src/app/shell/keyboard/registry.ts:488` |
| `selection.duplicate` | Duplicate | MOD+D | kept (U2) | `F25.key.duplicate` `src/app/shell/keyboard/registry.ts:488` |
| `selection.selectAll` | Select All | MOD+A | kept (U2) | `F25.key.select-all` `src/app/shell/keyboard/registry.ts:488` |
| `selection.selectInverse` | Select Inverse | MOD+SHIFT+A | kept (U2) | `F25.key.select-inverse` `src/app/shell/keyboard/registry.ts:488` |
| `save` | Save | MOD+S (global) | kept (U5) | `F25.key.save` `src/app/shell/keyboard/registry.ts:503` |
| `open-file` | Open… | MOD+O | kept (U1/U5) | `F25.key.open-file` `src/app/shell/keyboard/registry.ts:509` |
| `place-image` | Place Image… | MOD+SHIFT+K | kept (U6) | `F25.key.place-image` `src/app/shell/keyboard/registry.ts:514` |
| `selection.group` | Group Selection | MOD+G | kept (U2) | `F25.key.group` `src/app/shell/keyboard/registry.ts:518` |
| `toggle-auto-layout` | Toggle Auto Layout | Shift+KeyA | kept (U3) | `F25.key.toggle-auto-layout` `src/app/shell/keyboard/registry.ts:520` |
| `selection.bringForward` | Bring Forward | MOD+] | kept (U2) | `F25.key.bring-forward` `src/app/shell/keyboard/registry.ts:524` |
| `selection.bringToFront` | Bring to Front | ] | kept (U2) | `F25.key.bring-to-front` `src/app/shell/keyboard/registry.ts:524` |
| `selection.sendBackward` | Send Backward | MOD+[ | kept (U2) | `F25.key.send-backward` `src/app/shell/keyboard/registry.ts:524` |
| `selection.sendToBack` | Send to Back | [ | kept (U2) | `F25.key.send-to-back` `src/app/shell/keyboard/registry.ts:524` |
| `delete-backspace` | Delete (Backspace) | Backspace | kept (U2) | `F25.key.delete-backspace` `src/app/shell/keyboard/registry.ts:530` |
| `delete` | Delete | Delete | kept (U2) | `F25.key.delete` `src/app/shell/keyboard/registry.ts:531` |
| `delete-alt` | Break/delete at vertex | Alt+Delete | kept (U2 vector edit) | `F25.key.delete-alt` `src/app/shell/keyboard/registry.ts:532` |
| `enter` | Confirm or edit selection | Enter | kept (U2) | `F25.key.enter` `src/app/shell/keyboard/registry.ts:533` |
| `escape` | Escape or deselect | Escape (view) | kept (U2) | `F25.key.escape` `src/app/shell/keyboard/registry.ts:535` |
| `selection.selectNextSibling` | Select Next Sibling | Tab (canvas focus only) | kept (U2) | `F25.key.select-next-sibling` `src/app/shell/keyboard/registry.ts:540` |
| `selection.selectPreviousSibling` | Select Previous Sibling | Shift+Tab (canvas focus only) | kept (U2) | `F25.key.select-prev-sibling` `src/app/shell/keyboard/registry.ts:541` |
| `selection-opacity-0`…`selection-opacity-9` | Set opacity 0–9 (two/three digits) | 0–9 (no modifiers) | kept (U2) | `F25.key.opacity-digits` `src/app/shell/keyboard/registry.ts:187` |
| `find-layers` | Find Layers… | MOD+F (fallback) | kept (U3) | `F25.key.find-layers` `src/app/shell/keyboard/registry.ts:124` |
| `selection.frameSelection` | Frame Selection | MOD+ALT+G | kept (U2) | `F25.key.frame-selection` `src/app/shell/keyboard/registry.ts:129` |
| `selection.booleanUnion` | Union selection | ALT+SHIFT+U | kept (U2) | `F25.key.boolean-union` `src/app/shell/keyboard/registry.ts:130` |
| `selection.booleanSubtract` | Subtract selection | ALT+SHIFT+S | kept (U2) | `F25.key.boolean-subtract` `src/app/shell/keyboard/registry.ts:131` |
| `selection.booleanIntersect` | Intersect selection | ALT+SHIFT+I | kept (U2) | `F25.key.boolean-intersect` `src/app/shell/keyboard/registry.ts:132` |
| `selection.booleanExclude` | Exclude selection | ALT+SHIFT+E | kept (U2) | `F25.key.boolean-exclude` `src/app/shell/keyboard/registry.ts:133` |
| `selection.flatten` | Flatten | ALT+SHIFT+F | kept (U2) | `F25.key.flatten` `src/app/shell/keyboard/registry.ts:134` |
| `arrange.align-left` | Align Left | ALT+A | kept (U2) | `F25.key.align-left` `src/app/shell/keyboard/registry.ts:89` |
| `arrange.align-center` | Align Center | ALT+H | kept (U2) | `F25.key.align-center` `src/app/shell/keyboard/registry.ts:90` |
| `arrange.align-right` | Align Right | ALT+D | kept (U2) | `F25.key.align-right` `src/app/shell/keyboard/registry.ts:91` |
| `arrange.align-top` | Align Top | ALT+W | kept (U2) | `F25.key.align-top` `src/app/shell/keyboard/registry.ts:92` |
| `arrange.align-middle` | Align Middle | ALT+V | kept (U2) | `F25.key.align-middle` `src/app/shell/keyboard/registry.ts:93` |
| `arrange.align-bottom` | Align Bottom | ALT+S | kept (U2) | `F25.key.align-bottom` `src/app/shell/keyboard/registry.ts:94` |
| `paste-to-replace` | Paste to replace | MOD+SHIFT+R | kept (U2) | `F25.key.paste-to-replace` `src/app/shell/keyboard/registry.ts:139` |
| `replace-in-instance` | Replace inside instance | Shift+Alt+R | kept (U4) | `F25.key.replace-in-instance` `src/app/shell/keyboard/registry.ts:145` |
| `copy-as-png` | Copy as PNG | MOD+SHIFT+C (`COPY_AS_PNG_SHORTCUT` fallback) | kept (U6) | `F25.key.copy-as-png` `src/app/shell/keyboard/registry.ts:150` |
| `remove-auto-layout` | Remove Auto Layout | SHIFT+ALT+A (`REMOVE_AUTO_LAYOUT_SHORTCUT`) | kept (U3) | `F25.key.remove-auto-layout` `src/app/shell/keyboard/registry.ts:155` |
| `shortcut-sheet` | Open Keyboard Shortcuts | `Shift+?` (`SHORTCUT_SHEET_KEYBINDINGS`) | kept (U1) | `F25.key.shortcut-sheet` `src/app/shell/keyboard/registry.ts:160` |

Citations: `src/app/shell/keyboard/registry.ts:121-166` (browserMenuShortcuts), `:168-176` (present), `:185-196` (opacity), `:209-220` (sibling), `:264-272` (app-level), `:292-298` (layout grid), `:337-544` (registration list), `src/app/shell/keyboard/auto-layout.ts:4` (remove auto layout shortcut), `src/app/shell/keyboard/sheet.ts:6-12` (sheet key), `src/app/editor/canvas/menu/registry.ts` (`COPY_AS_PNG_SHORTCUT`).

### 3.3 Tool, nudge, vector-edit and spring keys

| Source | id / key | Label | Keys | Kept / dropped | Proposed F25 row |
|---|---|---|---|---|---|
| `packages/core/src/editor/tool-registry.ts:34-51` (`TOOL_SHORTCUTS`) | `KeyV` | Move/Select | V | kept (U2) | `F25.tool.select` |
| `packages/core/src/editor/tool-registry.ts:48` | `KeyK` | Scale | K | kept (U2) | `F25.tool.scale` |
| `packages/core/src/editor/tool-registry.ts:46` | `KeyH` | Hand | H | kept (U2) | `F25.tool.hand` |
| `packages/core/src/editor/tool-registry.ts:36-37` | `KeyF`, `KeyA` | Frame | F or A | kept (U2) | `F25.tool.frame` |
| `packages/core/src/editor/tool-registry.ts:38` | `Shift+KeyS` | Section | ⇧S | kept (U2) | `F25.tool.section` |
| `packages/core/src/editor/tool-registry.ts:40` | `KeyS` | Slice | S | kept (U2) | `F25.tool.slice` |
| `packages/core/src/editor/tool-registry.ts:39` | `KeyR` | Rectangle | R | kept (U2) | `F25.tool.rectangle` |
| `packages/core/src/editor/tool-registry.ts:41` | `KeyO` | Ellipse | O | kept (U2) | `F25.tool.ellipse` |
| `packages/core/src/editor/tool-registry.ts:42` | `KeyL` | Line | L | kept (U2) | `F25.tool.line` |
| `packages/core/src/editor/tool-registry.ts:44` | `KeyP` | Pen | P | kept (U2) | `F25.tool.pen` |
| `packages/core/src/editor/tool-registry.ts:45` | `Shift+KeyP` | Pencil | ⇧P | kept (U2) | `F25.tool.pencil` |
| `packages/core/src/editor/tool-registry.ts:43` | `KeyT` | Text | T | kept (U2) | `F25.tool.text` |
| `packages/core/src/editor/tool-registry.ts:47` | `KeyC` | Comment | C | kept (U4) | `F25.tool.comment` |
| `packages/core/src/editor/tool-registry.ts:50` | `KeyI` | Eyedropper | I | kept (U2) | `F25.tool.eyedropper` |
| `packages/core/src/editor/tool-registry.ts:49` | `KeyZ` | Zoom (spring-loaded) | Z hold/tap | kept (U2) | `F25.tool.zoom` |
| `packages/core/src/editor/tool-registry.ts:57-80` (`BOARD_TOOLS`, `BOARD_TOOL_SHORTCUTS`) | board keys | Board tools: Sticky (S), Shape (R), Connector (X), Section (⇧S), Hand (H), Text (T), Comment (C), Zoom (Z) | per board profile | kept for board documents (`BOARD_INCLUDED=false` only affects Home entry, boards still open) | `F25.tool.board-*` |
| `packages/core/src/editor/tool-registry.ts:24-28` (`EDITOR_TOOLS`) | sticky/shape/connector | Sticky note, Shape, Connector (no default key in design) | — | kept (U2, FigJam/board) | `F25.tool.*` |
| `src/app/shell/keyboard/space-tool.ts:41-58` | `space-hand` | Hold Space pans (Hand tool spring) | Space hold | kept (U2) | `F25.key.space-pan` |
| `src/app/shell/keyboard/zoom-tool.ts:106-135` | `zoom-spring` | Z held ≥250 ms or after zooming returns to previous tool; tap keeps zoom | Z hold/release | kept (U2) | `F25.key.zoom-spring` |
| `src/app/shell/keyboard/nudging.ts:11-61` | `nudge` | Arrow keys nudge by small (1 px) / Shift large (10 px) from Settings › Editor | Arrow keys, Shift+Arrow | kept (U2, F04) | `F25.key.nudge` |
| `src/app/shell/keyboard/node-edit.ts:46-84` | `node-edit` | X cut tool, ⌘/Ctrl+J join endpoints, arrows nudge points, Escape puts cut tool down | X, ⌘J, arrows, Escape | kept (U2 vector edit mode) | `F25.key.node-edit` |

## 4. Pure interaction logic to port and prove by `diff`

| Domain | File / function | What it computes | Slice |
|---|---|---|---|
| Snapping (scene graph) | `packages/scene-graph/src/snap.ts:43` `computeSnap`, `:133` `computeSelectionBounds`, `:206` `spacingTargets`, `:301` `computeSpacingSnap`, `:354` `computeSpacingGuides` | object/geometry snapping, selection bounds, equal-spacing guides | U2 |
| Snapping (Vue input) | `packages/vue/src/shared/input/snap.ts:33` `computePixelGridSnap`, `:49` `snapGridStep`, `:55` `gridRounding`, `:189` `resolveObjectPixelSnap`, `:272` `worldDeltaToParentLocal` | pixel-grid snap, grid step per document kind, object snap resolution | U2 |
| Snap application | `packages/vue/src/shared/input/move/snap.ts:50` `applyMoveSnap`; `packages/vue/src/shared/input/resize/snap.ts:78` `applyResizeSnap`; `packages/vue/src/shared/input/vector/snap.ts:68` `applyNodeEditSnap`; `packages/vue/src/shared/input/explicit-snap-targets.ts:68` `explicitSnapTargets` | move/resize/vector-edit snap application | U2 |
| Resize geometry | `packages/scene-graph/src/resize.ts:111` `resizedChildRect`, `:276` `createResizeSnapshot`, `:328` `scaledGeometryChanges`; `packages/vue/src/shared/input/resize.ts:183` `applyResize`, `:349` `cancelResizePreview`, `:370` `commitResizePreview`, `:178` `ignoresConstraints`; `packages/vue/src/shared/input/resize/start.ts:10` `tryStartResize` | constrained child resize, snapshots, resize drag apply/commit | U2 |
| Handle hit-testing | `packages/vue/src/shared/input/geometry.ts:120` `getHitHandleByMatrix`, `:137` `hitTestTopRotationHandleByMatrix`, `:155` `hitTestCornerRotationByMatrix`, `:169` `buildRotationCursor`, `:202` `buildResizeCursor`; `packages/vue/src/shared/input/shape-handles.ts:48` `resolveShapeHandleHover`, `:119` `tryStartShapeHandleDrag`; `packages/vue/src/shared/input/select/hit.ts:8` `hitTestLabel`, `:21` `tinySelectionAt`, `:33` `resolveHit`; `packages/scene-graph/src/hit-test.ts:229` `hitTest`, `:239` `hitTestDeep`, `:324` `hitTestSelectable`; `packages/core/src/editor/selection/hit-test.ts:7` `createSelectionHitTestActions` | resize/rotate handles, shape handles, canvas hit-testing, selection hit test | U2 |
| Vector edit hit-testing | `packages/vue/src/shared/input/vector/hit-test.ts:28` `NODE_HIT_THRESHOLD`, `:31` `isEndpoint`, `:39` `hitTestEditVertex`, `:51` `hitTestEditSegment`, `:67` `hitTestEditRegion`, `:81` `editVerticesInRect`, `:112` `hitTestEditHandle` | vertex/segment/handle hit tests and marquee selection | U2 |
| Tool geometry (draw/move/line/connector) | `packages/vue/src/shared/input/draw.ts:76` `handleDrawMove`; `packages/vue/src/shared/input/geometry.ts:25` `getPointerCoords`, `:34` `canvasToLocalPoint`; `packages/vue/src/shared/input/line/end.ts:11` `lineEndAt`, `:31` `tryStartLineEndDrag`; `packages/vue/src/shared/input/connector/draw.ts:14` `startConnectorDraw`, `:38` `handleConnectorDrawMove`, `:61` `refreshConnectorDrag`; `packages/vue/src/shared/input/connector/line.ts:58` `connectorLineCursor`, `:67` `tryStartConnectorLineDrag`; `packages/vue/src/shared/input/sticky/draw.ts:23` `startStickyDraw`; `packages/vue/src/shared/input/gradient.ts:17` `tryStartGradientDrag`; `packages/vue/src/shared/input/image-crop.ts:37` `tryStartImageCropDrag`; `packages/vue/src/shared/input/move/drag.ts:170` `handleMoveMove`, `:315` `cancelMove`, `:347` `handleMoveUp`; `packages/vue/src/shared/input/duplicate-drag.ts:5` `duplicateAndDrag`; `packages/vue/src/shared/input/auto-layout/drag.ts:41` `tryStartAutoLayoutHandleDrag` | tool drawing geometry, connector lines, sticky, gradient, image crop, move/duplicate drag, auto-layout handle drag | U2 |
| Pen / scale / transform | `packages/vue/src/canvas/pen/drag.ts:10` `createPenDrag`, `:123` `handlePenDragMove`; `packages/vue/src/canvas/pen/input.ts:46` `startPenInput`, `:84` `updatePenHover`; `packages/vue/src/canvas/scale/input.ts:35` `scaleFrame`, `:83` `scaleOrigin`, `:93` `scaleFactorFromDrag`, `:115` `tryStartScaleDrag`, `:146` `scaleHoverCursor`, `:159` `onSelectionHandle`; `packages/vue/src/canvas/transform/rotation.ts:18` `tryStartRotation`, `:59` `handleRotateMove`; `packages/vue/src/canvas/transform/marquee.ts:48` `handleMarqueeMove`, `:76` `finishMarquee`; `packages/vue/src/canvas/transform/pan.ts:5` `handlePanMove`; `packages/vue/src/shared/input/vector/transform.ts:100` `tryStartPointsTransform`, `:127` `tryStartSegmentBend`, `:159` `handleNodeEditTransformMove`; `packages/vue/src/canvas/vector-input/bend.ts:92` `handleBendHandleMove`; `packages/vue/src/canvas/vector-input/double-click.ts:19` `handleNodeEditDoubleClick` | pen drag/hover, scale tool math, rotation/curve drag, marquee, pan, vector point transform and bend | U2 |
| Nudging | `src/app/shell/keyboard/nudging.ts:22` `nudgeDistance`, `:37` `nudgeForKey`, `:50` `bindNudgeKeys`; `packages/core/src/editor/nudge.ts:51` `createNudgeActions`; `src/app/shell/keyboard/node-edit.ts:46` `runNodeEditKey` | arrow-key nudge distances (Settings small/large), nudge commands, vector-edit key handling | U2 |
| Zoom steps / viewport | `packages/vue/src/canvas/zoom/input.ts:9` `ZOOM_TOOL_STEP`, `:29` `startZoomDrag`; `src/components/editor/ZoomDropdown.vue:86-95` `ZOOM_PRESETS` (50/100/200%); `packages/vue/src/shared/input/wheel.ts:42` `PINCH_SCALE_EXPONENT`, `:99` `isWheelZoom`, `:108` `wheelPanDelta`, `:170` `createWheelSteps`; `packages/vue/src/canvas/viewport/tween.ts:5` `VIEWPORT_TWEEN_MS`, `:19` `easeViewport`, `:34` `interpolateViewport`, `:110` `animateViewport`; `src/app/editor/viewport/motion.ts:11` `bindViewportMotion`; `src/app/shell/keyboard/zoom-tool.ts:12` `ZOOM_TOOL_HOLD_MS`, `:15` `toolAfterZoomKey`, `:36` `createZoomKeySpring` | zoom tool step (2×), zoom presets, wheel/pinch zoom and pan deltas, viewport tween, spring-loaded Z | U2 |
| Pane split math | `src/app/editor/panes/split-tree.ts:2` `MAX_VISIBLE_CANVAS_PANES`, `:16` `paneCount`, `:20` `leafPaneIds`, `:30` `normalizeSplitSizes`, `:43` `splitPaneNode`, `:70` `closePaneNode`, `:80` `updateSplitSizes` | split-pane tree geometry and size normalization | U2 |
| Number formatting | `src/app/i18n/number.ts:6` `formatNumber`, `:19` `formatCompactNumber`; `packages/vue/src/controls/number-expression/evaluate.ts:100` `evaluateNumberExpression`, `:125` `clampNumberValue`, `:129` `normalizeNumberValue`, `:133` `stepNumberValue` | locale number/compact formatting; number field expression evaluation, clamping, stepping | U3 |
| Opacity digits | `src/app/shell/keyboard/actions.ts:168-182` `opacityDigit` (buffer, 800 ms reset, `opacityFromBuffer`); `src/app/shell/keyboard/nudging.ts:22-25` nudge defaults | typed opacity buffer (e.g. `5` → 50%, `25` → 25%) | U2 |
| Toolbar layout | `src/app/editor/toolbar/layout.ts:6` `TOOLBAR_ACTIONS`, `:29` `DEFAULT_TOOLBAR_LAYOUT`, `:78` `normalizeToolbarLayout`, `:117` `toolbarLayoutFor`, `:131` `toolbarItems` | toolbar item ordering, visibility, flyout layout | U1/U2 |
| Menu/shortcut resolution | `src/app/shell/menu/shortcut.ts:14` `platformShortcut`, `:68` `appMenuShortcuts`, `:74` `appMenuShortcut`, `:89` `shortcutTokenToTinykeys`, `:100` `shortcutTokenToAccelerator`, `:110` `appMenuShortcutLabel`; `src/app/shell/keyboard/layout.ts:8` `shortcutCode` | menu shortcut tokens, platform formatting, keyboard layout key codes | U1a |
| Clipboard paste point | `src/app/editor/clipboard/paste/point.ts:5` `pastePoint` | paste position at cursor vs copied position | U6/U2 |
| Prototype viewport | `src/app/editor/prototype/viewport.ts:10` `playFitArea`, `:32` `revealPan` | prototype fit/reveal math | U4 |

## 5. E2E specs → slice

Counts are `*.spec.ts` files under `tests/e2e/<folder>` (including nested subfolders). Slice assignment follows `docs/specs/rust-native-ui.md` U1–U9 and `rust/parity/flows.md` "Flow sources in the TS suite".

| Folder / specs | Specs | Slice / use |
|---|---:|---|
| `tests/e2e/canvas/` `rust/parity/flows.md:51` | 104 | U2 canvas interaction flows (F01–F07, F24); visual specs become render fixtures (milestone 3), not flows |
| `tests/e2e/properties/` `rust/parity/flows.md:52` | 38 | U3 panels (F08, F20, F21; many are render/visual snapshots) |
| `tests/e2e/app/` `rust/parity/flows.md:53` | 27 | U1 shell/home/tabs/menu/command palette/recent files; `disk-change`, `unsaved-changes`, `recovered-changes`, `automation-*`, `open-during-agent`, `canvas-failure` → U5; `webmcp` dropped (ADR-003); `model-picker`, `support-gate` dropped/postponed (ADR-002/003) |
| `tests/e2e/settings/` | 23 | U1 kept sections: `general`, `editor-preferences`, `diagnostics`, `theme`, `motion`, `tabs`, `polish`, `feedback`, `reset`; U5: `credentials` (keychain), `mcp/` (installer); dropped/not carried: `ai-setup*`, `chat`, `model-editor`, `model-status`, `cloud-platform-models`, `skills`, `tool-access`, `mobile` (`rust/parity/flows.md:54`) |
| `tests/e2e/native/` `rust/parity/flows.md:55` | 15 | U9 native acceptance set (the 15 specs); `browser.spec.ts` → U7, `clipboard.spec.ts` → U6, `credentials.spec.ts`/`fs-scope.spec.ts`/`recent-files.spec.ts`/`settings.spec.ts`/`windows.spec.ts`/`mcp/` → U5/U1 |
| `tests/e2e/editor/` `rust/parity/flows.md:56` | 13 | U2 (`create-shapes`, `move-live`, `duplicate-undo`, `preview-chrome`, `canvas-chrome-fit`, `drag-performance`, `resize-performance`); U3 (`auto-layout/*` → F08); U6 (`background-export`) |
| `tests/e2e/design/` `rust/parity/flows.md:57` | 11 | U3 properties/design panel (icons, image fill, photos); `shader-gallery`, `shader-mode` dropped (ADR-007) |
| `tests/e2e/components/` `rust/parity/flows.md:57` | 11 | U4 components/instances/variants/libraries (F09) |
| `tests/e2e/keyboard/` | 10 | U1/U2: `menu-bindings`, `shortcuts`, `shortcut-sheet`, `field-shortcuts`, `navigation`, `history`, `nudge`, `nudging`, `space-pan`, `save-typing` (F04, F25) (`rust/parity/flows.md:58`) |
| `tests/e2e/fonts/` `rust/parity/flows.md:58` | 10 | U3 font picker (F21) + U5 system fonts; visual specs render fixtures |
| `tests/e2e/clipboard/` `rust/parity/flows.md:58` | 10 | U6 clipboard/paste (F19); `tauri-plugin-routing` U5; `web-paste*`, `browser-rich-copy` web-only but our Rust app keeps styled HTML paste via core E3 |
| `tests/e2e/code/` | 9 | U6 static code panel (ADR-008): `panel`, `layer-links`, `diagnostics`; `plugin-*`, `script-*`, `sandbox`, `mobile-panel` dropped (ADR-004/006/007) (`rust/parity/flows.md:59`) |
| `tests/e2e/text/` `rust/parity/flows.md:60` | 8 | U2 text editing (F06); `hyperlink` → U2; visual fixtures |
| `tests/e2e/layers/` | 8 | U3/U4 layers panel (F21): rename, reorder, find, large tree, scroll, sticky, canvas-scope (`rust/parity/flows.md:60`) |
| `tests/e2e/color-picker/` `rust/parity/flows.md:60` | 8 | U3 color picker |
| `tests/e2e/collab/` `rust/parity/flows.md:69` | 8 | dropped — rooms/voice (ADR-003) |
| `tests/e2e/panels/` `rust/parity/flows.md:61` | 7 | U3 panels + U1 side panels; `chat-column` dropped (ADR-002) |
| `tests/e2e/variables/` `rust/parity/flows.md:62` | 6 | U4 variables (F10) |
| `tests/e2e/tools/` | 6 | U2 tools: connector, eyedropper, scale, section, shape-with-text, sticky (`rust/parity/flows.md:62`) |
| `tests/e2e/dom-css/` `rust/parity/flows.md:62` | 6 | U7 DOM/CSS browser runtime; `tokens`, `letter-spacing`, `generated-components` U3/U4 |
| `tests/e2e/toolbar/` `rust/parity/flows.md:63` | 5 | U2 toolbar; `mobile`, `hud` dropped (ADR-006); `customize` U1 settings toolbar |
| `tests/e2e/comments/` `rust/parity/flows.md:64` | 4 | U4 comments (F12); `fix-agent` dropped (ADR-002 AI chat) |
| `tests/e2e/viewport/` | 3 | U2 viewport: pan, tool, motion (F24) (`rust/parity/flows.md:65`) |
| `tests/e2e/prototype/` `rust/parity/flows.md:65` | 3 | U4 prototype panel/play (F11) |
| `tests/e2e/perf/` | 3 | measured separately (not flows; flows.md "perf: measured separately") (`rust/parity/flows.md:65`) |
| `tests/e2e/pages/` `rust/parity/flows.md:65` | 3 | U3 pages (F20) |
| `tests/e2e/export/` `rust/parity/flows.md:65` | 3 | U6 export dialog (F18) |
| `tests/e2e/ui/` `rust/parity/flows.md:66` | 2 | U1 theme/tooltips |
| `tests/e2e/stroke-picker/` `rust/parity/flows.md:66` | 2 | U3 stroke picker |
| `tests/e2e/storage/` `rust/parity/flows.md:66` | 2 | U5 storage/workspace |
| `tests/e2e/snap/` `rust/parity/flows.md:66` | 2 | U2 snapping guides/spacing (F04) |
| `tests/e2e/slides/` `rust/parity/flows.md:69` | 2 | dropped — later (ADR-007 Slides/Present) |
| `tests/e2e/context-menu/` `rust/parity/flows.md:66` | 2 | U2 canvas context menu |
| `tests/e2e/cloud/` `rust/parity/flows.md:69` | 2 | dropped — cloud (ADR-003) |
| `tests/e2e/vectorize/` `rust/parity/flows.md:67` | 1 | U8 vectorize (F23) |
| `tests/e2e/scene/` `rust/parity/flows.md:67` | 1 | U2 scene cache (render fixture) |
| `tests/e2e/image-ai/` `rust/parity/flows.md:67` | 1 | U8 image AI (F23) |
| `tests/e2e/goodies/` `rust/parity/flows.md:69` | 1 | dropped — ADR-006 |
| `tests/e2e/embed/` `rust/parity/flows.md:69` | 1 | dropped — embed (ADR-003) |
| `tests/e2e/design-check/` `rust/parity/flows.md:67` | 1 | U4 design check/lint panel |
| `tests/e2e/brand/` `rust/parity/flows.md:69` | 1 | not carried (brand) |
| `tests/e2e/chat/` `rust/parity/flows.md:69` | 44 | dropped — AI chat (ADR-002) |
| `tests/e2e/storybook/` `rust/parity/flows.md:69` | 21 | dropped — Storybook stories (ADR-006) |
| `tests/e2e/autosave.spec.ts` `rust/parity/flows.md:68` | 1 | U5, F14 |
| `tests/e2e/recovery.spec.ts` `rust/parity/flows.md:68` | 1 | U5, F15 |
| `tests/e2e/components.spec.ts` `rust/parity/flows.md:57` | 1 | U4 components (F09) |

## 6. MCP host app-only commands still `Unported`

The Rust MCP server sends `tool` requests with the tool name in `args.name` (`rust/mcp/server/src/handler.rs:531-547`), except `list_documents` and `history` (mapped to the `undo`/`redo` commands at `:429-456`). The host handles `undo`, `redo`, `list_documents` and `tree` directly and returns `Unported: <command>` for any other non-`tool` command (`rust/mcp/host/src/host.rs:994-1007`). For `tool` requests it resolves consolidated or core schemas; anything else returns `Unported: <tool_name>` (`rust/mcp/host/src/host.rs:1078-1083`) or falls through to `Unported` in the consolidated dispatch (`rust/mcp/host/src/host.rs:1231`).

| App-only command / tool | Actions | Where it becomes `Unported` | Slice to implement |
|---|---|---|---|
| `list_documents` (handled directly today; no longer unported) | — | `rust/mcp/host/src/host.rs:998-1000`, `rust/mcp-cases/manifest.json:23` | U1 (re-record on Rust app) |
| `document` (manifest tool) | `open`, `new`, `close`, `save`, `activate`, `recent` | `rust/mcp-cases/manifest.json:2187`; `rust/mcp/host/src/host.rs:1082` (not in `consolidated_schema`, not a core tool) | U1 document registry (`open`/`new`/`close`/`activate`/`recent`); file writes `save` also U5 |
| `save_file` (direct command) | save the targeted document | `rust/mcp/host/src/host.rs:1005-1006` (not `tool`) | U1 + U5 |
| `open_file` (direct command) | open a path as a tab | `rust/mcp/host/src/host.rs:1005-1006` | U1 + U5 |
| `new_document` (direct command) | new document tab | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `close_file` (direct command) | close a document/tab | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `activate_document` (direct command) | switch the active tab | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `list_recent_files` (direct command) | recent files list | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `get_settings` / `update_settings` (direct commands) | read/update app settings | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `agent_session_opened` / `agent_session_closed` (direct commands) | MCP session -> document binding | `rust/mcp/host/src/host.rs:1005-1006` | U1 |
| `browser` (manifest tool) | `load`, `screenshot`, `element`, `read_element`, `read_outline`, `screenshot_to_canvas`, `snapshot` | `rust/mcp-cases/manifest.json:3490`; `rust/mcp/host/src/host.rs:1082` | U7 (built-in browser, wry webview, screenshot to canvas) |
| `browser_snapshot` and `browser_*` tool commands (direct commands) | browser tool bridge | `rust/mcp/host/src/host.rs:1005-1006`; TS routing `src/app/automation/bridge/handlers.ts:202-221` | U7 |
| `image_ai` (manifest tool) | `generate`, `generate_svg`, `remove_background`, `replace_background`, `vectorize`, `stock_photo` | `rust/mcp-cases/manifest.json:3558`; `rust/mcp/host/src/host.rs:1082` | U8 (image AI, stock, vectorize) |
| `export` / `export_jsx` (direct commands if sent directly) | app export commands | `rust/mcp/host/src/host.rs:1005-1006`; TS handlers `src/app/automation/bridge/handlers.ts:147-148` | U6 (export UI/JSX export) |

Citations opened: `rust/mcp/host/src/host.rs:988-1010`, `:1078-1090`, `:1231`, `rust/mcp/server/src/handler.rs:429-456`, `:531-547`, `src/app/automation/bridge/handlers.ts:131-157`, `:186-206`, `rust/mcp-cases/manifest.json:23,2187,3490,3558`.

## Notes and edge checks

- `src/app/shell/menu/app-menu.ts:91-92` hides `target: 'native'` items from the browser menu; the native app builds its menus from the same schema, so `target: 'browser'` items are not in the native menu (kept as editor commands where the command exists: `selection.moveToPage`, `text-add-link`).
- Kept feature flags in the TS reference: `COLLABORATION_INCLUDED=false` (`src/constants.ts:17`), `BOARD_INCLUDED=false` (`:20`, boards still open), `EXTRA_EXPORT_FORMATS_INCLUDED=false` (`:26`).
- Controls whose only purpose is dropped AI chat are marked in section 2; the remaining settings sections follow ADR-002/003/006/007.
- Every `path:line` citation in this file was read from the file at that line during this lane.

