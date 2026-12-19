//! JS bindings for `driver.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `menuSchema`.
#[napi(js_name = "menuSchema")]
pub fn menu_schema() -> napi::Result<String> {
    run(move || {
        let out = port::menu_schema()?;
        Ok(out)
    })
}

/// `appMenuShortcuts`.
#[napi(js_name = "appMenuShortcuts")]
pub fn app_menu_shortcuts(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_menu_shortcuts(script)?;
        Ok(out)
    })
}

/// `appMenuShortcut`.
#[napi(js_name = "appMenuShortcut")]
pub fn app_menu_shortcut(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_menu_shortcut(script)?;
        Ok(out)
    })
}

/// `platformShortcut`.
#[napi(js_name = "platformShortcut")]
pub fn platform_shortcut(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::platform_shortcut(script)?;
        Ok(out)
    })
}

/// `shortcutTokenToTinykeys`.
#[napi(js_name = "shortcutTokenToTinykeys")]
pub fn shortcut_token_to_tinykeys(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_token_to_tinykeys(script)?;
        Ok(out)
    })
}

/// `shortcutTokenToAccelerator`.
#[napi(js_name = "shortcutTokenToAccelerator")]
pub fn shortcut_token_to_accelerator(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_token_to_accelerator(script)?;
        Ok(out)
    })
}

/// `formatShortcut`.
#[napi(js_name = "formatShortcut")]
pub fn format_shortcut(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::format_shortcut(script)?;
        Ok(out)
    })
}

/// `shortcutPlatform`.
#[napi(js_name = "shortcutPlatform")]
pub fn shortcut_platform(user_agent: String) -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_platform(user_agent)?;
        Ok(out)
    })
}

/// `appMenuShortcutLabel`.
#[napi(js_name = "appMenuShortcutLabel")]
pub fn app_menu_shortcut_label(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_menu_shortcut_label(script)?;
        Ok(out)
    })
}

/// `appMenuTinykeysShortcut`.
#[napi(js_name = "appMenuTinykeysShortcut")]
pub fn app_menu_tinykeys_shortcut(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_menu_tinykeys_shortcut(script)?;
        Ok(out)
    })
}

/// `appMenuAccelerator`.
#[napi(js_name = "appMenuAccelerator")]
pub fn app_menu_accelerator(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::app_menu_accelerator(script)?;
        Ok(out)
    })
}

/// `editorCommandMetadata`.
#[napi(js_name = "editorCommandMetadata")]
pub fn editor_command_metadata(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::editor_command_metadata(script)?;
        Ok(out)
    })
}

/// `editorCommandMetadataAll`.
#[napi(js_name = "editorCommandMetadataAll")]
pub fn editor_command_metadata_all() -> napi::Result<String> {
    run(move || {
        let out = port::editor_command_metadata_all()?;
        Ok(out)
    })
}

/// `menuItemsNeedingSelection`.
#[napi(js_name = "menuItemsNeedingSelection")]
pub fn menu_items_needing_selection() -> napi::Result<String> {
    run(move || {
        let out = port::menu_items_needing_selection()?;
        Ok(out)
    })
}

/// `shortcutConstants`.
#[napi(js_name = "shortcutConstants")]
pub fn shortcut_constants() -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_constants()?;
        Ok(out)
    })
}

/// `shortcutCode`.
#[napi(js_name = "shortcutCode")]
pub fn shortcut_code(key: String, code: String) -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_code(key, code)?;
        Ok(out)
    })
}

/// `isReservedModShortcut`.
#[napi(js_name = "isReservedModShortcut")]
pub fn is_reserved_mod_shortcut(script: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_reserved_mod_shortcut(script)?;
        Ok(out)
    })
}

/// `nudgeDistance`.
#[napi(js_name = "nudgeDistance")]
pub fn nudge_distance(script: String) -> napi::Result<f64> {
    run(move || {
        let out = port::nudge_distance(script)?;
        Ok(out)
    })
}

/// `nudgeForKey`.
#[napi(js_name = "nudgeForKey")]
pub fn nudge_for_key(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::nudge_for_key(script)?;
        Ok(out)
    })
}

/// `toolAfterZoomKey`.
#[napi(js_name = "toolAfterZoomKey")]
pub fn tool_after_zoom_key(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::tool_after_zoom_key(script)?;
        Ok(out)
    })
}

/// `runNodeEditKey`.
#[napi(js_name = "runNodeEditKey")]
pub fn run_node_edit_key(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::run_node_edit_key(script)?;
        Ok(out)
    })
}

/// `shortcutSheet`.
#[napi(js_name = "shortcutSheet")]
pub fn shortcut_sheet(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::shortcut_sheet(script)?;
        Ok(out)
    })
}

/// `menuState`.
#[napi(js_name = "menuState")]
pub fn menu_state(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::menu_state(script)?;
        Ok(out)
    })
}

/// `resolveKey`.
#[napi(js_name = "resolveKey")]
pub fn resolve_key(script: String) -> napi::Result<String> {
    run(move || {
        let out = port::resolve_key(script)?;
        Ok(out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `menuSchema` over the binary wire.
#[napi(js_name = "menuSchemaWire")]
pub fn menu_schema_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::menu_schema()?;
        w.string16(out);
        Ok(())
    })
}

/// `appMenuShortcuts` over the binary wire.
#[napi(js_name = "appMenuShortcutsWire")]
pub fn app_menu_shortcuts_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::app_menu_shortcuts(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `appMenuShortcut` over the binary wire.
#[napi(js_name = "appMenuShortcutWire")]
pub fn app_menu_shortcut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::app_menu_shortcut(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `platformShortcut` over the binary wire.
#[napi(js_name = "platformShortcutWire")]
pub fn platform_shortcut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::platform_shortcut(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutTokenToTinykeys` over the binary wire.
#[napi(js_name = "shortcutTokenToTinykeysWire")]
pub fn shortcut_token_to_tinykeys_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::shortcut_token_to_tinykeys(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutTokenToAccelerator` over the binary wire.
#[napi(js_name = "shortcutTokenToAcceleratorWire")]
pub fn shortcut_token_to_accelerator_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::shortcut_token_to_accelerator(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `formatShortcut` over the binary wire.
#[napi(js_name = "formatShortcutWire")]
pub fn format_shortcut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::format_shortcut(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutPlatform` over the binary wire.
#[napi(js_name = "shortcutPlatformWire")]
pub fn shortcut_platform_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let user_agent: String = r.string16()?;
        let out = &port::shortcut_platform(user_agent)?;
        w.string16(out);
        Ok(())
    })
}

/// `appMenuShortcutLabel` over the binary wire.
#[napi(js_name = "appMenuShortcutLabelWire")]
pub fn app_menu_shortcut_label_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::app_menu_shortcut_label(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `appMenuTinykeysShortcut` over the binary wire.
#[napi(js_name = "appMenuTinykeysShortcutWire")]
pub fn app_menu_tinykeys_shortcut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::app_menu_tinykeys_shortcut(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `appMenuAccelerator` over the binary wire.
#[napi(js_name = "appMenuAcceleratorWire")]
pub fn app_menu_accelerator_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::app_menu_accelerator(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `editorCommandMetadata` over the binary wire.
#[napi(js_name = "editorCommandMetadataWire")]
pub fn editor_command_metadata_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::editor_command_metadata(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `editorCommandMetadataAll` over the binary wire.
#[napi(js_name = "editorCommandMetadataAllWire")]
pub fn editor_command_metadata_all_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::editor_command_metadata_all()?;
        w.string16(out);
        Ok(())
    })
}

/// `menuItemsNeedingSelection` over the binary wire.
#[napi(js_name = "menuItemsNeedingSelectionWire")]
pub fn menu_items_needing_selection_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::menu_items_needing_selection()?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutConstants` over the binary wire.
#[napi(js_name = "shortcutConstantsWire")]
pub fn shortcut_constants_wire() -> napi::Result<f64> {
    wire_io(|_r, w| {
        let out = &port::shortcut_constants()?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutCode` over the binary wire.
#[napi(js_name = "shortcutCodeWire")]
pub fn shortcut_code_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let key: String = r.string16()?;
        let code: String = r.string16()?;
        let out = &port::shortcut_code(key, code)?;
        w.string16(out);
        Ok(())
    })
}

/// `isReservedModShortcut` over the binary wire.
#[napi(js_name = "isReservedModShortcutWire")]
pub fn is_reserved_mod_shortcut_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::is_reserved_mod_shortcut(script)?;
        w.bool(*out);
        Ok(())
    })
}

/// `nudgeDistance` over the binary wire.
#[napi(js_name = "nudgeDistanceWire")]
pub fn nudge_distance_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::nudge_distance(script)?;
        w.f64(*out);
        Ok(())
    })
}

/// `nudgeForKey` over the binary wire.
#[napi(js_name = "nudgeForKeyWire")]
pub fn nudge_for_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::nudge_for_key(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `toolAfterZoomKey` over the binary wire.
#[napi(js_name = "toolAfterZoomKeyWire")]
pub fn tool_after_zoom_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::tool_after_zoom_key(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `runNodeEditKey` over the binary wire.
#[napi(js_name = "runNodeEditKeyWire")]
pub fn run_node_edit_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::run_node_edit_key(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `shortcutSheet` over the binary wire.
#[napi(js_name = "shortcutSheetWire")]
pub fn shortcut_sheet_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::shortcut_sheet(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `menuState` over the binary wire.
#[napi(js_name = "menuStateWire")]
pub fn menu_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::menu_state(script)?;
        w.string16(out);
        Ok(())
    })
}

/// `resolveKey` over the binary wire.
#[napi(js_name = "resolveKeyWire")]
pub fn resolve_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let script: String = r.string16()?;
        let out = &port::resolve_key(script)?;
        w.string16(out);
        Ok(())
    })
}
