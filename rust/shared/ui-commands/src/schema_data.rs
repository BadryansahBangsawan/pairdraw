//! Generated menu schema data (the TS `APP_MENU_SCHEMA` and `APP_MENU_APP_ITEMS`, sorted keys).
use super::{MenuEntry, MenuGroup, PaletteMetadata};

pub(crate) fn schema_groups() -> Vec<MenuGroup> {
    vec![
        MenuGroup {
            items: vec![
                MenuEntry {
                    id: Some("new".into()),
                    label: Some("New Design".into()),
                    shortcut: Some("MOD+N".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("new-tab".into()),
                    label: Some("New Tab".into()),
                    shortcut: Some("MOD+T".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    handler: Some("shell".into()),
                    id: Some("new-window".into()),
                    label: Some("New Window".into()),
                    target: Some("native".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("open".into()),
                    label: Some("Open…".into()),
                    shortcut: Some("MOD+O".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("open-recent".into()),
                    label: Some("Open Recent".into()),
                    target: Some("native".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("place-image".into()),
                    label: Some("Place Image…".into()),
                    shortcut: Some("MOD+SHIFT+K".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "import".into(),
                            "picture".into(),
                            "photo".into(),
                            "png".into(),
                            "jpeg".into(),
                            "svg".into(),
                            "upload".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    handler: Some("shell".into()),
                    id: Some("open-tour".into()),
                    label: Some("Open the Tour".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    handler: Some("shell".into()),
                    id: Some("diagnostics".into()),
                    label: Some("Diagnostics…".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "log".into(),
                            "report".into(),
                            "bug".into(),
                            "problem".into(),
                            "troubleshoot".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("save".into()),
                    label: Some("Save".into()),
                    shortcut: Some("MOD+S".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("save-as".into()),
                    label: Some("Save As…".into()),
                    shortcut: Some("MOD+SHIFT+S".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("save-to".into()),
                    label: Some("Save To…".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    feature: Some("cloud-document".into()),
                    id: Some("save-version".into()),
                    label: Some("Save to Version History…".into()),
                    shortcut: Some("ALT+MOD+S".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    feature: Some("cloud-document".into()),
                    id: Some("version-history".into()),
                    label: Some("Show Version History".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("export-selection".into()),
                    label: Some("Export Selection".into()),
                    shortcut: Some("MOD+SHIFT+E".into()),
                    palette: Some(PaletteMetadata {
                        icon: Some("download".into()),
                        ..PaletteMetadata::default()
                    }),
                    sub: vec![
                        MenuEntry {
                            id: Some("export-png".into()),
                            label: Some("PNG".into()),
                            palette: Some(PaletteMetadata {
                                icon: Some("download".into()),
                                label: Some("exportSelectionAsPNG".into()),
                                ..PaletteMetadata::default()
                            }),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            id: Some("export-svg".into()),
                            label: Some("SVG".into()),
                            palette: Some(PaletteMetadata {
                                icon: Some("download".into()),
                                label: Some("exportSelectionAsSVG".into()),
                                ..PaletteMetadata::default()
                            }),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            id: Some("export-fig".into()),
                            label: Some(".fig".into()),
                            palette: Some(PaletteMetadata {
                                icon: Some("download".into()),
                                label: Some("exportSelectionAsFig".into()),
                                ..PaletteMetadata::default()
                            }),
                            ..MenuEntry::default()
                        },
                    ],
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("export-pdf".into()),
                    label: Some("Export Frames to PDF…".into()),
                    palette: Some(PaletteMetadata {
                        icon: Some("download".into()),
                        keywords: vec![
                            "pdf".into(),
                            "slides".into(),
                            "presentation".into(),
                            "print".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("export-video".into()),
                    label: Some("Export Prototype as Video…".into()),
                    palette: Some(PaletteMetadata {
                        icon: Some("download".into()),
                        keywords: vec![
                            "video".into(),
                            "mp4".into(),
                            "gif".into(),
                            "webm".into(),
                            "animation".into(),
                            "motion".into(),
                            "record".into(),
                            "prototype".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    feature: Some("local-file".into()),
                    id: Some("autosave".into()),
                    label: Some("Autosave".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("close".into()),
                    label: Some("Close Tab".into()),
                    shortcut: Some("MOD+W".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    accelerator: Some("Ctrl+Shift+Tab".into()),
                    id: Some("previous-tab".into()),
                    label: Some("Select Previous Tab".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    accelerator: Some("Ctrl+Tab".into()),
                    id: Some("next-tab".into()),
                    label: Some("Select Next Tab".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    accelerator: Some("CmdOrCtrl+,".into()),
                    handler: Some("shell".into()),
                    id: Some("settings".into()),
                    label: Some("Settings…".into()),
                    shortcut: Some("MOD+,".into()),
                    ..MenuEntry::default()
                },
            ],
            label: "File".into(),
            palette_icon: Some("file".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    command: Some("edit.undo".into()),
                    id: Some("edit.undo".into()),
                    label: Some("Undo".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("edit.redo".into()),
                    id: Some("edit.redo".into()),
                    label: Some("Redo".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("copy".into()),
                    label: Some("Copy".into()),
                    shortcut: Some("MOD+C".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("cut".into()),
                    label: Some("Cut".into()),
                    shortcut: Some("MOD+X".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("paste".into()),
                    label: Some("Paste".into()),
                    shortcut: Some("MOD+V".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("paste-to-replace".into()),
                    label: Some("Paste to replace".into()),
                    shortcut: Some("MOD+SHIFT+R".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("replace-in-instance".into()),
                    label: Some("Replace inside instance".into()),
                    shortcut: Some("ALT+SHIFT+R".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.duplicate".into()),
                    id: Some("selection.duplicate".into()),
                    label: Some("Duplicate".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.delete".into()),
                    id: Some("selection.delete".into()),
                    label: Some("Delete".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("selection.rename".into()),
                    label: Some("Rename Selection…".into()),
                    shortcut: Some("MOD+R".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.selectAll".into()),
                    id: Some("selection.selectAll".into()),
                    label: Some("Select All".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.selectInverse".into()),
                    id: Some("selection.selectInverse".into()),
                    label: Some("Select Inverse".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("find-layers".into()),
                    label: Some("Find Layers…".into()),
                    shortcut: Some("MOD+F".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "search".into(),
                            "layer".into(),
                            "name".into(),
                            "go to".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
            ],
            label: "Edit".into(),
            palette_icon: Some("pencil".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    command: Some("view.zoom100".into()),
                    id: Some("view.zoom100".into()),
                    label: Some("Zoom to 100%".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.zoomFit".into()),
                    id: Some("view.zoomFit".into()),
                    label: Some("Zoom to Fit".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.zoomSelection".into()),
                    id: Some("view.zoomSelection".into()),
                    label: Some("Zoom to Selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("zoom-in".into()),
                    label: Some("Zoom In".into()),
                    shortcut: Some("MOD+=".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("zoom-out".into()),
                    label: Some("Zoom Out".into()),
                    shortcut: Some("MOD+-".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("view-zoom-tool".into()),
                    label: Some("Zoom Tool".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec!["magnifier".into(), "magnify".into()],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.zoomPreviousFrame".into()),
                    id: Some("view.zoomPreviousFrame".into()),
                    label: Some("Zoom to Previous Frame".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.zoomNextFrame".into()),
                    id: Some("view.zoomNextFrame".into()),
                    label: Some("Zoom to Next Frame".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.previousPage".into()),
                    id: Some("view.previousPage".into()),
                    label: Some("Previous Page".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("view.nextPage".into()),
                    id: Some("view.nextPage".into()),
                    label: Some("Next Page".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("view-split-right".into()),
                    label: Some("Split Right".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("view-split-down".into()),
                    label: Some("Split Down".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("variables".into()),
                    label: Some("Variables…".into()),
                    palette: Some(PaletteMetadata {
                        icon: Some("variables".into()),
                        keywords: vec![
                            "tokens".into(),
                            "design tokens".into(),
                            "css variables".into(),
                            "collections".into(),
                            "modes".into(),
                            "theme".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("view-rulers".into()),
                    label: Some("Rulers".into()),
                    shortcut: Some("SHIFT+R".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("view-annotations".into()),
                    label: Some("Annotations".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    accelerator_mac: Some("Ctrl+G".into()),
                    checkbox: true,
                    id: Some("view-layout-grids".into()),
                    label: Some("Layout Grids".into()),
                    shortcut: Some("CTRL+SHIFT+4".into()),
                    shortcut_mac: Some("CTRL+G".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("view-pixel-grid".into()),
                    label: Some("Pixel Grid".into()),
                    shortcut: Some("SHIFT+'".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("view-multiplayer-cursors".into()),
                    label: Some("Multiplayer Cursors".into()),
                    shortcut: Some("ALT+MOD+\\".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("view-comments".into()),
                    label: Some("Comments".into()),
                    shortcut: Some("SHIFT+C".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    handler: Some("shell".into()),
                    id: Some("view-layers-panel".into()),
                    label: Some("Layers Panel".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    handler: Some("shell".into()),
                    id: Some("view-properties-panel".into()),
                    label: Some("Design Panel".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("theme".into()),
                    label: Some("Theme".into()),
                    sub: vec![
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("theme-light".into()),
                            label: Some("Light".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("theme-dark".into()),
                            label: Some("Dark".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("theme-auto".into()),
                            label: Some("Auto".into()),
                            ..MenuEntry::default()
                        },
                    ],
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("language".into()),
                    label: Some("Language".into()),
                    target: Some("browser".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("preferences".into()),
                    label: Some("Preferences".into()),
                    sub: vec![
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("snap-geometry".into()),
                            label: Some("Snap to Geometry".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("snap-objects".into()),
                            label: Some("Snap to Objects".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            checkbox: true,
                            handler: Some("shell".into()),
                            id: Some("snap-pixel-grid".into()),
                            label: Some("Snap to Pixel Grid".into()),
                            shortcut: Some("MOD+SHIFT+'".into()),
                            ..MenuEntry::default()
                        },
                    ],
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("toggle-ui".into()),
                    label: Some("Toggle UI".into()),
                    shortcut: Some("MOD+\\".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("toggle-preview".into()),
                    label: Some("Preview".into()),
                    shortcut: Some("MOD+ALT+↩".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("present".into()),
                    label: Some("Present".into()),
                    shortcut: Some("MOD+↩".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec!["slides".into()],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("view-shader-mode".into()),
                    label: Some("Shader Mode".into()),
                    target: Some("browser".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "glsl".into(),
                            "effect".into(),
                            "animation".into(),
                            "play".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    handler: Some("shell".into()),
                    id: Some("keyboard-shortcuts".into()),
                    label: Some("Keyboard Shortcuts".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    checkbox: true,
                    id: Some("profiler".into()),
                    label: Some("Profiler".into()),
                    target: Some("browser".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    accelerator: Some("CmdOrCtrl+Alt+I".into()),
                    id: Some("dev-tools".into()),
                    label: Some("Developer Tools".into()),
                    target: Some("native".into()),
                    ..MenuEntry::default()
                },
            ],
            label: "View".into(),
            palette_icon: Some("eye".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    command: Some("selection.group".into()),
                    id: Some("selection.group".into()),
                    label: Some("Group Selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.frameSelection".into()),
                    id: Some("selection.frameSelection".into()),
                    label: Some("Frame Selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.ungroup".into()),
                    id: Some("selection.ungroup".into()),
                    label: Some("Ungroup Selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("insert-icon".into()),
                    label: Some("Insert Icon…".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "iconify".into(),
                            "symbol".into(),
                            "glyph".into(),
                            "lucide".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("insert-script".into()),
                    label: Some("Insert Script…".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "code".into(),
                            "script".into(),
                            "javascript".into(),
                            "canvas".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("goodies".into()),
                    label: Some("Goodies…".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec![
                            "styles".into(),
                            "design systems".into(),
                            "scripts".into(),
                            "shaders".into(),
                            "gallery".into(),
                        ],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.toggleMask".into()),
                    id: Some("selection.toggleMask".into()),
                    label: Some("Use as Mask".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.toggleVisibility".into()),
                    id: Some("selection.toggleVisibility".into()),
                    label: Some("Show/Hide".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.toggleLock".into()),
                    id: Some("selection.toggleLock".into()),
                    label: Some("Lock/Unlock".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.flipHorizontal".into()),
                    id: Some("selection.flipHorizontal".into()),
                    label: Some("Flip Horizontal".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.flipVertical".into()),
                    id: Some("selection.flipVertical".into()),
                    label: Some("Flip Vertical".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.booleanUnion".into()),
                    id: Some("selection.booleanUnion".into()),
                    label: Some("Union selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.booleanSubtract".into()),
                    id: Some("selection.booleanSubtract".into()),
                    label: Some("Subtract selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.booleanIntersect".into()),
                    id: Some("selection.booleanIntersect".into()),
                    label: Some("Intersect selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.booleanExclude".into()),
                    id: Some("selection.booleanExclude".into()),
                    label: Some("Exclude selection".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.flatten".into()),
                    id: Some("selection.flatten".into()),
                    label: Some("Flatten".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.outlineText".into()),
                    id: Some("selection.outlineText".into()),
                    label: Some("Outline text".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.outlineStroke".into()),
                    id: Some("selection.outlineStroke".into()),
                    label: Some("Outline stroke".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.createComponent".into()),
                    id: Some("selection.createComponent".into()),
                    label: Some("Create Component".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.createComponentSet".into()),
                    id: Some("selection.createComponentSet".into()),
                    label: Some("Combine as variants".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.createInstance".into()),
                    id: Some("selection.createInstance".into()),
                    label: Some("Create Instance".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.createSlot".into()),
                    id: Some("selection.createSlot".into()),
                    label: Some("Create Slot".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.convertToFrame".into()),
                    id: Some("selection.convertToFrame".into()),
                    label: Some("Convert to Frame".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.goToMainComponent".into()),
                    id: Some("selection.goToMainComponent".into()),
                    label: Some("Go to Main Component".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.detachInstance".into()),
                    id: Some("selection.detachInstance".into()),
                    label: Some("Detach Instance".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.pushInstanceOverrides".into()),
                    id: Some("selection.pushInstanceOverrides".into()),
                    label: Some("Push Changes to Main Component".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.resetInstanceOverrides".into()),
                    id: Some("selection.resetInstanceOverrides".into()),
                    label: Some("Reset All Changes".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.detachIcon".into()),
                    id: Some("selection.detachIcon".into()),
                    label: Some("Detach Icon".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.moveToPage".into()),
                    id: Some("selection.moveToPage".into()),
                    label: Some("Move to Page".into()),
                    target: Some("browser".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.bringForward".into()),
                    id: Some("selection.bringForward".into()),
                    label: Some("Bring Forward".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.bringToFront".into()),
                    id: Some("selection.bringToFront".into()),
                    label: Some("Bring to Front".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.sendBackward".into()),
                    id: Some("selection.sendBackward".into()),
                    label: Some("Send Backward".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.sendToBack".into()),
                    id: Some("selection.sendToBack".into()),
                    label: Some("Send to Back".into()),
                    ..MenuEntry::default()
                },
            ],
            label: "Object".into(),
            palette_icon: Some("layers".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    id: Some("text.bold".into()),
                    label: Some("Bold".into()),
                    shortcut: Some("MOD+B".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("text.italic".into()),
                    label: Some("Italic".into()),
                    shortcut: Some("MOD+I".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("text.underline".into()),
                    label: Some("Underline".into()),
                    shortcut: Some("MOD+U".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("text-add-link".into()),
                    label: Some("Add Link".into()),
                    target: Some("browser".into()),
                    palette: Some(PaletteMetadata {
                        keywords: vec!["hyperlink".into(), "url".into()],
                        ..PaletteMetadata::default()
                    }),
                    ..MenuEntry::default()
                },
            ],
            label: "Text".into(),
            palette_icon: Some("type".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    command: Some("selection.wrapInAutoLayout".into()),
                    id: Some("selection.wrapInAutoLayout".into()),
                    label: Some("Wrap in Auto Layout".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("remove-auto-layout".into()),
                    label: Some("Remove Auto Layout".into()),
                    shortcut: Some("SHIFT+ALT+A".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-left".into()),
                    label: Some("Align Left".into()),
                    shortcut: Some("ALT+A".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-center".into()),
                    label: Some("Align Center".into()),
                    shortcut: Some("ALT+H".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-right".into()),
                    label: Some("Align Right".into()),
                    shortcut: Some("ALT+D".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-top".into()),
                    label: Some("Align Top".into()),
                    shortcut: Some("ALT+W".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-middle".into()),
                    label: Some("Align Middle".into()),
                    shortcut: Some("ALT+V".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange.align-bottom".into()),
                    label: Some("Align Bottom".into()),
                    shortcut: Some("ALT+S".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.distributeHorizontal".into()),
                    id: Some("selection.distributeHorizontal".into()),
                    label: Some("Distribute Horizontal Spacing".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.distributeVertical".into()),
                    id: Some("selection.distributeVertical".into()),
                    label: Some("Distribute Vertical Spacing".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.tidyUp".into()),
                    id: Some("selection.tidyUp".into()),
                    label: Some("Tidy Up".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.packHorizontal".into()),
                    id: Some("selection.packHorizontal".into()),
                    label: Some("Pack Horizontal".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    command: Some("selection.packVertical".into()),
                    id: Some("selection.packVertical".into()),
                    label: Some("Pack Vertical".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("arrange-layout".into()),
                    label: Some("Auto Arrange".into()),
                    sub: vec![
                        MenuEntry {
                            command: Some("selection.arrangeSpread".into()),
                            id: Some("selection.arrangeSpread".into()),
                            label: Some("Spread Apart".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeCompact".into()),
                            id: Some("selection.arrangeCompact".into()),
                            label: Some("Spread and Compact".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangePack".into()),
                            id: Some("selection.arrangePack".into()),
                            label: Some("Pack into Rows".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            entry_type: Some("separator".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeFlowDown".into()),
                            id: Some("selection.arrangeFlowDown".into()),
                            label: Some("Flow, Top to Bottom".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeFlowRight".into()),
                            id: Some("selection.arrangeFlowRight".into()),
                            label: Some("Flow, Left to Right".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeTreeDown".into()),
                            id: Some("selection.arrangeTreeDown".into()),
                            label: Some("Tree, Top to Bottom".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeTreeRight".into()),
                            id: Some("selection.arrangeTreeRight".into()),
                            label: Some("Tree, Left to Right".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeRadial".into()),
                            id: Some("selection.arrangeRadial".into()),
                            label: Some("Radial Map".into()),
                            ..MenuEntry::default()
                        },
                        MenuEntry {
                            command: Some("selection.arrangeNetwork".into()),
                            id: Some("selection.arrangeNetwork".into()),
                            label: Some("Network".into()),
                            ..MenuEntry::default()
                        },
                    ],
                    ..MenuEntry::default()
                },
            ],
            label: "Arrange".into(),
            palette_icon: Some("layers".into()),
            ..MenuGroup::default()
        },
        MenuGroup {
            items: vec![
                MenuEntry {
                    handler: Some("shell".into()),
                    id: Some("check-updates".into()),
                    label: Some("Check for Updates…".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    entry_type: Some("separator".into()),
                    ..MenuEntry::default()
                },
                MenuEntry {
                    id: Some("about".into()),
                    label: Some("About Pairdraw".into()),
                    ..MenuEntry::default()
                },
            ],
            label: "Help".into(),
            target: Some("native".into()),
            ..MenuGroup::default()
        },
    ]
}

pub(crate) fn app_items() -> Vec<MenuEntry> {
    vec![
        MenuEntry {
            id: Some("about".into()),
            label: Some("About Pairdraw".into()),
            ..MenuEntry::default()
        },
        MenuEntry {
            id: Some("check-updates".into()),
            label: Some("Check for Updates…".into()),
            ..MenuEntry::default()
        },
        MenuEntry {
            accelerator: Some("CmdOrCtrl+,".into()),
            id: Some("settings".into()),
            label: Some("Settings…".into()),
            shortcut: Some("MOD+,".into()),
            ..MenuEntry::default()
        },
        MenuEntry {
            id: Some("quit".into()),
            label: Some("Quit Pairdraw".into()),
            shortcut: Some("MOD+Q".into()),
            ..MenuEntry::default()
        },
    ]
}
