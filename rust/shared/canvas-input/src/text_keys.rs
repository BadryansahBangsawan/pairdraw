//! `packages/vue/src/canvas/text-edit/keyboard.ts` and `navigation.ts`: the key decisions of the
//! text editor (list shortcuts, indentation, deletion, navigation, meta shortcuts).

/// One key event of `KeyboardEvent`, in the fields the handlers read.
#[derive(Debug, Default, Clone)]
pub struct KeyEvent {
    pub code: String,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub ctrl: bool,
    pub is_composing: bool,
}

/// `extendSelectionForDeletion(event, editor)` (navigation.ts:19): actions on the text editor.
pub fn extend_selection_for_deletion(event: &KeyEvent, actions: &mut Vec<String>) {
    let is_meta = event.meta || event.ctrl;
    let forward = event.code == "Delete";
    if forward {
        if is_meta {
            actions.push("moveToLineEnd(true)".into());
        } else if event.alt {
            actions.push("moveWordRight(true)".into());
        }
    } else if is_meta {
        actions.push("moveToLineStart(true)".into());
    } else if event.alt {
        actions.push("moveWordLeft(true)".into());
    }
}

fn handle_horizontal_arrow(event: &KeyEvent, actions: &mut Vec<String>) {
    let select = event.shift;
    let is_meta = event.meta || event.ctrl;
    if event.code == "ArrowLeft" {
        if is_meta {
            actions.push(format!("moveToLineStart({select})"));
        } else if event.alt {
            actions.push(format!("moveWordLeft({select})"));
        } else {
            actions.push(format!("moveLeft({select})"));
        }
    } else if event.code == "ArrowRight" {
        if is_meta {
            actions.push(format!("moveToLineEnd({select})"));
        } else if event.alt {
            actions.push(format!("moveWordRight({select})"));
        } else {
            actions.push(format!("moveRight({select})"));
        }
    }
}

/// `handleNavigationKey(event, editor)` (navigation.ts:31): whether the key was a navigation key.
pub fn handle_navigation_key(event: &KeyEvent, actions: &mut Vec<String>) -> bool {
    match event.code.as_str() {
        "ArrowLeft" | "ArrowRight" => {
            handle_horizontal_arrow(event, actions);
            true
        }
        "ArrowUp" => {
            actions.push(format!("moveUp({})", event.shift));
            true
        }
        "ArrowDown" => {
            actions.push(format!("moveDown({})", event.shift));
            true
        }
        "Home" => {
            actions.push(format!("moveToLineStart({})", event.shift));
            true
        }
        "End" => {
            actions.push(format!("moveToLineEnd({})", event.shift));
            true
        }
        _ => false,
    }
}

/// The options `createTextKeyDownHandler` reads, with the text node's id.
#[derive(Debug, Clone)]
pub struct TextKeyOptions {
    pub has_editor: bool,
    pub has_node: bool,
    pub has_canvas: bool,
    pub node_id: String,
    pub indentation_result: bool,
}

impl Default for TextKeyOptions {
    fn default() -> Self {
        Self {
            has_editor: true,
            has_node: true,
            has_canvas: true,
            node_id: String::new(),
            indentation_result: true,
        }
    }
}

/// The action list `createTextKeyDownHandler`'s returned `onKeyDown` performs on the editor and
/// the text editing callbacks, in call order (`keyboard.ts:70`).
pub fn text_key_down(options: &TextKeyOptions, event: &KeyEvent) -> Vec<String> {
    let mut actions = Vec::new();
    if event.is_composing {
        return actions;
    }
    if !options.has_editor || !options.has_node {
        return actions;
    }
    let is_meta = event.meta || event.ctrl;
    let mut text_changed = false;
    let node = &options.node_id;

    if event.code == "Escape" {
        actions.push("commitTextEdit".into());
        if options.has_canvas {
            actions.push("canvasFocus".into());
        }
        actions.push("preventDefault".into());
        return actions;
    }

    if event.code == "Enter" {
        actions.push("insertText:\"\\n\"".into());
        text_changed = true;
    } else if event.code == "Tab" && !is_meta {
        let delta = if event.shift { -1 } else { 1 };
        actions.push(format!(
            "changeIndentation({delta},{})",
            options.indentation_result
        ));
        if !options.indentation_result {
            return actions;
        }
    } else if event.code == "Backspace" || event.code == "Delete" {
        extend_selection_for_deletion(event, &mut actions);
        actions.push(format!("deleteText({})", event.code == "Delete"));
        text_changed = true;
    } else if !handle_navigation_key(event, &mut actions) {
        if !is_meta {
            return actions;
        }
        let handled = if event.shift {
            match event.code.as_str() {
                "KeyZ" => {
                    actions.push("redoInEdit".into());
                    actions.push("textSelectionChanged".into());
                    true
                }
                "Digit8" => {
                    actions.push(format!("toggleListType:UNORDERED:{node}"));
                    true
                }
                "Digit7" => {
                    actions.push(format!("toggleListType:ORDERED:{node}"));
                    true
                }
                _ => false,
            }
        } else {
            match event.code.as_str() {
                "KeyA" => {
                    actions.push("selectAll".into());
                    actions.push("textSelectionChanged".into());
                    true
                }
                "KeyC" => {
                    actions.push("handleCopy".into());
                    true
                }
                "KeyX" => {
                    actions.push(format!("handleCut:{node}"));
                    true
                }
                "KeyV" => {
                    actions.push(format!("handlePaste:{node}"));
                    true
                }
                "KeyZ" => {
                    actions.push("undoInEdit".into());
                    actions.push("textSelectionChanged".into());
                    true
                }
                "KeyY" => {
                    actions.push("redoInEdit".into());
                    actions.push("textSelectionChanged".into());
                    true
                }
                "KeyB" => {
                    actions.push(format!("toggleBold:{node}"));
                    true
                }
                "KeyI" => {
                    actions.push(format!("toggleItalic:{node}"));
                    true
                }
                "KeyU" => {
                    actions.push(format!("toggleUnderline:{node}"));
                    true
                }
                _ => false,
            }
        };
        if handled {
            actions.push("preventDefault".into());
        }
        return actions;
    }

    if !text_changed {
        actions.push("textSelectionChanged".into());
    }
    actions.push("resetBlink".into());
    actions.push("preventDefault".into());
    actions
}
