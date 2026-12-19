//! Generated editor command metadata (TS `EDITOR_COMMAND_METADATA`, sorted by id).
use super::{CommandMetadata, Keybinding};

pub(crate) const EDITOR_COMMAND_METADATA: &[(&str, CommandMetadata)] = &[
    (
        "edit.redo",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::Many(&["$mod+Shift+KeyZ", "$mod+KeyY"])),
            shortcut: Some("MOD+SHIFT+Z"),
        },
    ),
    (
        "edit.undo",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("$mod+KeyZ")),
            shortcut: Some("MOD+Z"),
        },
    ),
    (
        "selection.arrangeCompact",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeFlowDown",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeFlowRight",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeNetwork",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangePack",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeRadial",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeSpread",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeTreeDown",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.arrangeTreeRight",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.booleanExclude",
        CommandMetadata {
            context_test_id: Some("context-boolean-exclude"),
            keybinding: Some(Keybinding::One("Alt+Shift+KeyE")),
            shortcut: Some("ALT+SHIFT+E"),
        },
    ),
    (
        "selection.booleanIntersect",
        CommandMetadata {
            context_test_id: Some("context-boolean-intersect"),
            keybinding: Some(Keybinding::One("Alt+Shift+KeyI")),
            shortcut: Some("ALT+SHIFT+I"),
        },
    ),
    (
        "selection.booleanSubtract",
        CommandMetadata {
            context_test_id: Some("context-boolean-subtract"),
            keybinding: Some(Keybinding::One("Alt+Shift+KeyS")),
            shortcut: Some("ALT+SHIFT+S"),
        },
    ),
    (
        "selection.booleanUnion",
        CommandMetadata {
            context_test_id: Some("context-boolean-union"),
            keybinding: Some(Keybinding::One("Alt+Shift+KeyU")),
            shortcut: Some("ALT+SHIFT+U"),
        },
    ),
    (
        "selection.bringForward",
        CommandMetadata {
            context_test_id: Some("context-bring-forward"),
            keybinding: Some(Keybinding::One("$mod+BracketRight")),
            shortcut: Some("MOD+]"),
        },
    ),
    (
        "selection.bringToFront",
        CommandMetadata {
            context_test_id: Some("context-bring-to-front"),
            keybinding: Some(Keybinding::One("BracketRight")),
            shortcut: Some("]"),
        },
    ),
    (
        "selection.convertToFrame",
        CommandMetadata {
            context_test_id: Some("context-convert-to-frame"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.createComponent",
        CommandMetadata {
            context_test_id: Some("context-create-component"),
            keybinding: Some(Keybinding::One("$mod+Alt+KeyK")),
            shortcut: Some("MOD+ALT+K"),
        },
    ),
    (
        "selection.createComponentSet",
        CommandMetadata {
            context_test_id: Some("context-create-component-set"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.createInstance",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.createSlot",
        CommandMetadata {
            context_test_id: Some("context-create-slot"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.cropImage",
        CommandMetadata {
            context_test_id: Some("context-crop-image"),
            keybinding: None,
            shortcut: Some("↵"),
        },
    ),
    (
        "selection.delete",
        CommandMetadata {
            context_test_id: Some("context-delete"),
            keybinding: None,
            shortcut: Some("⌫"),
        },
    ),
    (
        "selection.detachIcon",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.detachInstance",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("$mod+Alt+KeyB")),
            shortcut: Some("MOD+ALT+B"),
        },
    ),
    (
        "selection.distributeHorizontal",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Control+Alt+KeyH")),
            shortcut: Some("CTRL+ALT+H"),
        },
    ),
    (
        "selection.distributeVertical",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Control+Alt+KeyV")),
            shortcut: Some("CTRL+ALT+V"),
        },
    ),
    (
        "selection.duplicate",
        CommandMetadata {
            context_test_id: Some("context-duplicate"),
            keybinding: Some(Keybinding::One("$mod+KeyD")),
            shortcut: Some("MOD+D"),
        },
    ),
    (
        "selection.duplicateAsVariation",
        CommandMetadata {
            context_test_id: Some("context-duplicate-as-variation"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.flatten",
        CommandMetadata {
            context_test_id: Some("context-flatten"),
            keybinding: Some(Keybinding::One("Alt+Shift+KeyF")),
            shortcut: Some("ALT+SHIFT+F"),
        },
    ),
    (
        "selection.flipHorizontal",
        CommandMetadata {
            context_test_id: Some("context-flip-horizontal"),
            keybinding: Some(Keybinding::One("Shift+KeyH")),
            shortcut: Some("SHIFT+H"),
        },
    ),
    (
        "selection.flipVertical",
        CommandMetadata {
            context_test_id: Some("context-flip-vertical"),
            keybinding: Some(Keybinding::One("Shift+KeyV")),
            shortcut: Some("SHIFT+V"),
        },
    ),
    (
        "selection.frameSelection",
        CommandMetadata {
            context_test_id: Some("context-frame-selection"),
            keybinding: Some(Keybinding::One("$mod+Alt+KeyG")),
            shortcut: Some("MOD+ALT+G"),
        },
    ),
    (
        "selection.goToMainComponent",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.group",
        CommandMetadata {
            context_test_id: Some("context-group"),
            keybinding: Some(Keybinding::One("$mod+KeyG")),
            shortcut: Some("MOD+G"),
        },
    ),
    (
        "selection.moveToPage",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.outlineStroke",
        CommandMetadata {
            context_test_id: Some("context-outline-stroke"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.outlineText",
        CommandMetadata {
            context_test_id: Some("context-outline-text"),
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.packHorizontal",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.packVertical",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.pushInstanceOverrides",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.resetInstanceOverrides",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.resetLayerOverrides",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: None,
        },
    ),
    (
        "selection.selectAll",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("$mod+KeyA")),
            shortcut: Some("MOD+A"),
        },
    ),
    (
        "selection.selectChildren",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: Some("↵"),
        },
    ),
    (
        "selection.selectInverse",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("$mod+Shift+KeyA")),
            shortcut: Some("MOD+SHIFT+A"),
        },
    ),
    (
        "selection.selectNextSibling",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Tab")),
            shortcut: Some("⇥"),
        },
    ),
    (
        "selection.selectParent",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::Many(&["Shift+Enter", "Backslash"])),
            shortcut: Some("SHIFT+↵"),
        },
    ),
    (
        "selection.selectPreviousSibling",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Shift+Tab")),
            shortcut: Some("SHIFT+⇥"),
        },
    ),
    (
        "selection.sendBackward",
        CommandMetadata {
            context_test_id: Some("context-send-backward"),
            keybinding: Some(Keybinding::One("$mod+BracketLeft")),
            shortcut: Some("MOD+["),
        },
    ),
    (
        "selection.sendToBack",
        CommandMetadata {
            context_test_id: Some("context-send-to-back"),
            keybinding: Some(Keybinding::One("BracketLeft")),
            shortcut: Some("["),
        },
    ),
    (
        "selection.setOpacity",
        CommandMetadata {
            context_test_id: None,
            keybinding: None,
            shortcut: Some("1-9, 0"),
        },
    ),
    (
        "selection.tidyUp",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Control+Alt+KeyT")),
            shortcut: Some("CTRL+ALT+T"),
        },
    ),
    (
        "selection.toggleLock",
        CommandMetadata {
            context_test_id: Some("context-toggle-lock"),
            keybinding: Some(Keybinding::One("$mod+Shift+KeyL")),
            shortcut: Some("MOD+SHIFT+L"),
        },
    ),
    (
        "selection.toggleMask",
        CommandMetadata {
            context_test_id: Some("context-toggle-mask"),
            keybinding: Some(Keybinding::Many(&["Control+Meta+KeyM", "$mod+Alt+KeyM"])),
            shortcut: Some("MOD+ALT+M"),
        },
    ),
    (
        "selection.toggleVisibility",
        CommandMetadata {
            context_test_id: Some("context-toggle-visibility"),
            keybinding: Some(Keybinding::One("$mod+Shift+KeyH")),
            shortcut: Some("MOD+SHIFT+H"),
        },
    ),
    (
        "selection.ungroup",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("$mod+Shift+KeyG")),
            shortcut: Some("MOD+SHIFT+G"),
        },
    ),
    (
        "selection.wrapInAutoLayout",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Shift+KeyA")),
            shortcut: Some("SHIFT+A"),
        },
    ),
    (
        "view.nextPage",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("PageDown")),
            shortcut: Some("⇟"),
        },
    ),
    (
        "view.previousPage",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("PageUp")),
            shortcut: Some("⇞"),
        },
    ),
    (
        "view.zoom100",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::Many(&["$mod+Digit0", "Shift+Digit0"])),
            shortcut: Some("MOD+0"),
        },
    ),
    (
        "view.zoomFit",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::Many(&["$mod+Digit1", "Shift+Digit1"])),
            shortcut: Some("SHIFT+1"),
        },
    ),
    (
        "view.zoomNextFrame",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("KeyN")),
            shortcut: Some("N"),
        },
    ),
    (
        "view.zoomPreviousFrame",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::One("Shift+KeyN")),
            shortcut: Some("SHIFT+N"),
        },
    ),
    (
        "view.zoomSelection",
        CommandMetadata {
            context_test_id: None,
            keybinding: Some(Keybinding::Many(&["$mod+Digit2", "Shift+Digit2"])),
            shortcut: Some("SHIFT+2"),
        },
    ),
];
