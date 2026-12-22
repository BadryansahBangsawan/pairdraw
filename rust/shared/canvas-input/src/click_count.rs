//! `packages/vue/src/shared/input/click-count.ts`: multi-click count within 500 ms and 5 px.

const MULTI_CLICK_DELAY: f64 = 500.0;
const MULTI_CLICK_RADIUS: f64 = 5.0;

/// `createClickCounter`: the count of clicks in one multi-click sequence.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClickCounter {
    last_click_time: f64,
    last_click_x: f64,
    last_click_y: f64,
    click_count: i32,
}

impl ClickCounter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `recordClick(sx, sy)` with `now` as `performance.now()`.
    pub fn record_click(&mut self, now: f64, sx: f64, sy: f64) -> i32 {
        if now - self.last_click_time < MULTI_CLICK_DELAY
            && (sx - self.last_click_x).abs() < MULTI_CLICK_RADIUS
            && (sy - self.last_click_y).abs() < MULTI_CLICK_RADIUS
        {
            self.click_count += 1;
        } else {
            self.click_count = 1;
        }
        self.last_click_time = now;
        self.last_click_x = sx;
        self.last_click_y = sy;
        self.click_count
    }

    /// `getClickCount()`.
    pub fn get_click_count(&self) -> i32 {
        self.click_count
    }
}
