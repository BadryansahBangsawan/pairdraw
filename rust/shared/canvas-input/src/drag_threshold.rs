//! `packages/vue/src/shared/input/drag-threshold.ts`: the 3 px pointer drag threshold.

/// `POINTER_DRAG_START_THRESHOLD_PX`.
pub const POINTER_DRAG_START_THRESHOLD_PX: f64 = 3.0;

/// `isPastPointerDragThreshold(startX, startY, currentX, currentY, threshold)`.
pub fn is_past_pointer_drag_threshold(
    start_x: f64,
    start_y: f64,
    current_x: f64,
    current_y: f64,
    threshold: f64,
) -> bool {
    let dx = current_x - start_x;
    let dy = current_y - start_y;
    dx * dx + dy * dy >= threshold * threshold
}
