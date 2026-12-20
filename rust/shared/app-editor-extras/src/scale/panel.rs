//! `src/app/editor/scale/panel.ts`: the Scale panel's fields and its scale session.

use scene_graph::types::Rect;

/// `ScaleAnchor` (`packages/core/src/editor/scale/anchor.ts`), the nine points of the anchor grid.
pub type ScaleAnchor = &'static str;

/// `DEFAULT_SCALE_ANCHOR`: where Figma's Scale tool scales from until another anchor is picked.
pub const DEFAULT_SCALE_ANCHOR: ScaleAnchor = "top-left";

/// Which value of the Scale panel a factor comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleField {
    Width,
    Height,
    Factor,
}

impl ScaleField {
    pub fn as_str(self) -> &'static str {
        match self {
            ScaleField::Width => "width",
            ScaleField::Height => "height",
            ScaleField::Factor => "factor",
        }
    }
}

/// `scaleFactorForSize(size, target)` in `packages/core/src/editor/scale/anchor.ts`, the rule the
/// width and height fields use: `rust/core-scale-rs` owns its port.
fn scale_factor_for_size(size: f64, target: f64) -> Option<f64> {
    // `!(size > 0)` is true for NaN as well.
    if size.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || !target.is_finite()
        || target.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
    {
        return None;
    }
    Some(target / size)
}

/// The factor a Scale panel value asks for, read against the selection's box as the edit found
/// it: a width or height to reach, or a factor itself, typed as a percentage when `unit` is `%`.
pub fn scale_field_factor(
    field: ScaleField,
    value: f64,
    bounds: Rect,
    unit: Option<&str>,
) -> Option<f64> {
    match field {
        ScaleField::Width => scale_factor_for_size(bounds.width, value),
        ScaleField::Height => scale_factor_for_size(bounds.height, value),
        ScaleField::Factor => {
            let factor = if unit == Some("%") {
                value / 100.0
            } else {
                value
            };
            (factor.is_finite() && factor > 0.0).then_some(factor)
        }
    }
}

/// The scale session the panel drives (`ScaleSession` in `@pairdraw/core`).
pub trait ScaleSession {
    fn bounds(&self) -> Rect;
    fn closed(&self) -> bool;
    fn update(&mut self, factor: f64, anchor: ScaleAnchor);
    fn commit(self: Box<Self>);
    fn cancel(self: Box<Self>);
}

/// What the panel needs from the store (`beginScale`, `scaleNodes`, `scaleSelectionBounds`).
pub trait ScaleStore {
    fn selected_ids(&self) -> Vec<String>;
    fn scale_selection_bounds(&self) -> Rect;
    fn begin_scale(&mut self, ids: &[String]) -> Box<dyn ScaleSession>;
    fn scale_nodes(&mut self, ids: &[String], factor: f64, anchor: ScaleAnchor);
}

/// The Scale panel's state (`useScalePanel`): the anchor stays picked while the app runs.
pub struct ScalePanel<'a> {
    store: &'a mut dyn ScaleStore,
    pub anchor: ScaleAnchor,
    session: Option<Box<dyn ScaleSession>>,
}

impl<'a> ScalePanel<'a> {
    pub fn new(store: &'a mut dyn ScaleStore) -> Self {
        Self {
            store,
            anchor: DEFAULT_SCALE_ANCHOR,
            session: None,
        }
    }

    pub fn set_anchor(&mut self, anchor: ScaleAnchor) {
        self.anchor = anchor;
    }

    pub fn bounds(&self) -> Rect {
        self.store.scale_selection_bounds()
    }

    fn live_session(&mut self) -> Option<&mut Box<dyn ScaleSession>> {
        let closed = self
            .session
            .as_ref()
            .is_some_and(|session| session.closed());
        if closed {
            self.session = None;
        }
        if self.session.is_none() {
            let ids = self.store.selected_ids();
            self.session = Some(self.store.begin_scale(&ids));
        }
        self.session.as_mut()
    }

    /// Scrubbing a field previews the selection scaled from the anchor.
    pub fn preview(&mut self, field: ScaleField, value: f64, unit: Option<&str>) {
        let anchor = self.anchor;
        let Some(session) = self.live_session() else {
            return;
        };
        let factor = scale_field_factor(field, value, session.bounds(), unit);
        if let Some(factor) = factor {
            session.update(factor, anchor);
        }
    }

    /// A commit records the scale as one undo step; a typed value with no session scales at once.
    pub fn commit(&mut self, field: ScaleField, value: f64, unit: Option<&str>) {
        let open = self.session.take().filter(|session| !session.closed());
        let from = match &open {
            Some(session) => session.bounds(),
            None => self.bounds(),
        };
        let factor = scale_field_factor(field, value, from, unit);
        let anchor = self.anchor;
        match open {
            None => {
                if let Some(factor) = factor {
                    let ids = self.store.selected_ids();
                    self.store.scale_nodes(&ids, factor, anchor);
                }
            }
            Some(mut session) => {
                if let Some(factor) = factor {
                    session.update(factor, anchor);
                }
                session.commit();
            }
        }
    }

    pub fn cancel(&mut self) {
        if let Some(session) = self.session.take() {
            session.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(width: f64, height: f64) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    #[test]
    fn reads_a_field_as_a_factor() {
        assert_eq!(
            scale_field_factor(ScaleField::Width, 20.0, bounds(10.0, 5.0), None),
            Some(2.0)
        );
        assert_eq!(
            scale_field_factor(ScaleField::Height, 10.0, bounds(10.0, 5.0), None),
            Some(2.0)
        );
        assert_eq!(
            scale_field_factor(ScaleField::Factor, 150.0, bounds(10.0, 5.0), Some("%")),
            Some(1.5)
        );
        assert_eq!(
            scale_field_factor(ScaleField::Factor, 0.0, bounds(10.0, 5.0), None),
            None
        );
        assert_eq!(
            scale_field_factor(ScaleField::Width, 20.0, bounds(0.0, 5.0), None),
            None
        );
    }
}
