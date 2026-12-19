//! The spring-loaded zoom tool key: `src/app/shell/keyboard/zoom-tool.ts`.

/// How long Z is held before its release goes back to the tool before it.
pub const ZOOM_TOOL_HOLD_MS: f64 = 250.0;

/// `toolAfterZoomKey(toolBefore, activeTool, heldMs, zoomed)`.
pub fn tool_after_zoom_key(
    tool_before: Option<&str>,
    active_tool: &str,
    held_ms: f64,
    zoomed: bool,
) -> Option<String> {
    let tool_before = tool_before?;
    if tool_before == "ZOOM" || active_tool != "ZOOM" {
        return None;
    }
    if zoomed || held_ms >= ZOOM_TOOL_HOLD_MS {
        Some(tool_before.to_owned())
    } else {
        None
    }
}

fn number_text(value: f64) -> String {
    crate::js_number_text(value)
}

fn view_key(pan_x: f64, pan_y: f64, zoom: f64) -> String {
    format!(
        "{},{},{}",
        number_text(pan_x),
        number_text(pan_y),
        number_text(zoom)
    )
}

/// `createZoomKeySpring`: press and release follow Z, pointer down and up the mouse button.
/// Releasing Z while the button is down waits for the button; a view change while Z was held
/// means Z zoomed.
#[derive(Clone, Debug, Default)]
pub struct ZoomKeySpring {
    tool_before: Option<String>,
    pressed_at_ms: f64,
    view_at_press: String,
    pressed_while_held: bool,
    button_down: bool,
    pending: Option<String>,
}

impl ZoomKeySpring {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn press(&mut self, active_tool: &str, pan_x: f64, pan_y: f64, zoom: f64, now_ms: f64) {
        self.pending = None;
        self.tool_before = Some(active_tool.to_owned());
        self.pressed_at_ms = now_ms;
        self.view_at_press = view_key(pan_x, pan_y, zoom);
        self.pressed_while_held = self.button_down;
    }

    /// Release Z: returns the tool to restore through `setTool`, when the spring restores one now.
    pub fn release(
        &mut self,
        active_tool: &str,
        pan_x: f64,
        pan_y: f64,
        zoom: f64,
        now_ms: f64,
    ) -> Option<String> {
        let tool_before = self.tool_before.take()?;
        let zoomed = self.pressed_while_held || view_key(pan_x, pan_y, zoom) != self.view_at_press;
        let tool = tool_after_zoom_key(
            Some(&tool_before),
            active_tool,
            now_ms - self.pressed_at_ms,
            zoomed,
        )?;
        if self.button_down {
            self.pending = Some(tool);
            None
        } else if active_tool == "ZOOM" {
            Some(tool)
        } else {
            None
        }
    }

    pub fn pointer_down(&mut self) {
        self.button_down = true;
        if self.tool_before.is_some() {
            self.pressed_while_held = true;
        }
    }

    /// Pointer up: returns the pending tool to restore through `setTool`.
    pub fn pointer_up(&mut self, active_tool: &str) -> Option<String> {
        self.button_down = false;
        let tool = self.pending.take()?;
        if active_tool == "ZOOM" {
            Some(tool)
        } else {
            None
        }
    }

    /// The window lost focus: Z and the button are both up.
    pub fn reset(
        &mut self,
        active_tool: &str,
        pan_x: f64,
        pan_y: f64,
        zoom: f64,
        now_ms: f64,
    ) -> Vec<String> {
        let mut restored = Vec::new();
        if let Some(tool) = self.release(active_tool, pan_x, pan_y, zoom, now_ms) {
            restored.push(tool);
        }
        if let Some(tool) = self.pointer_up(active_tool) {
            restored.push(tool);
        }
        restored
    }
}
