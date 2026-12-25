//! Following an agent, and the arrow at the edge of the canvas that points to one out of view.

use crate::{Point, Rect};

/// The canvas's view: a point of the canvas is on the screen at `point * zoom + pan`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub pan: Point,
    pub zoom: f64,
}

impl View {
    pub fn to_screen(&self, point: Point) -> Point {
        Point {
            x: point.x * self.zoom + self.pan.x,
            y: point.y * self.zoom + self.pan.y,
        }
    }

    fn centered(at: Point, zoom: f64, area: Rect) -> View {
        let middle = area.center();
        View {
            pan: Point {
                x: middle.x - at.x * zoom,
                y: middle.y - at.y * zoom,
            },
            zoom,
        }
    }
}

/// The view that shows an agent at `at` in the middle of `area`, the part of the screen no panel
/// covers, at the zoom the person has.
pub fn view_showing(at: Point, view: View, area: Rect) -> View {
    View::centered(at, view.zoom, area)
}

/// The mark at the edge of the canvas for an agent out of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeArrow {
    /// Where the mark's middle goes, on the screen.
    pub at: Point,
    /// Where its arrow points, in radians: 0 is right, a quarter turn is down.
    pub angle: f64,
}

/// Where the mark of an agent at `at` goes when it is outside `area`, kept `inset` from the
/// edge; `None` when the agent is in view. The mark is on the line from the middle of the area to
/// the agent.
pub fn edge_arrow(at: Point, view: View, area: Rect, inset: f64) -> Option<EdgeArrow> {
    let target = view.to_screen(at);
    if !(target.x.is_finite() && target.y.is_finite()) || area.holds(target) {
        return None;
    }
    let middle = area.center();
    let (dx, dy) = (target.x - middle.x, target.y - middle.y);
    let reach_x = (area.width / 2.0 - inset).max(0.0);
    let reach_y = (area.height / 2.0 - inset).max(0.0);
    let along = |distance: f64, reach: f64| {
        if distance == 0.0 {
            f64::INFINITY
        } else {
            reach / distance.abs()
        }
    };
    let k = along(dx, reach_x).min(along(dy, reach_y));
    Some(EdgeArrow {
        at: Point {
            x: middle.x + dx * k,
            y: middle.y + dy * k,
        },
        angle: dy.atan2(dx),
    })
}

/// The agent the view follows.
#[derive(Clone, Debug, PartialEq)]
struct Following {
    session: String,
    /// The page following put the view on.
    page: String,
    /// Where following put the view last; anything else is the person's doing.
    view: View,
    /// Where the person was when they started to follow.
    back: (String, View),
    /// Started by the "Follow agents" setting, not picked by the person.
    auto: bool,
    /// Whether the agent works; one that rests is not declined by stopping.
    working: bool,
}

/// Whom the view follows. It ends at the person's first pan, zoom or change of page.
#[derive(Clone, Debug, Default)]
pub struct Follow {
    now: Option<Following>,
    /// Agents the person stopped following while they worked; the setting leaves them alone
    /// until they rest.
    declined: Vec<String>,
}

impl Follow {
    /// The session the view follows.
    pub fn session(&self) -> Option<&str> {
        self.now.as_ref().map(|one| one.session.as_str())
    }

    /// The person picked an agent to follow, from the page and view they have now.
    pub fn start(&mut self, session: &str, working: bool, page: &str, view: View) {
        self.begin(session, page, view, false, working);
    }

    /// The setting follows an agent that works. Nothing happens when the view already follows
    /// someone or the person declined this one.
    pub fn start_auto(&mut self, session: &str, page: &str, view: View) -> bool {
        if self.now.is_some() || self.declined.iter().any(|one| one == session) {
            return false;
        }
        self.begin(session, page, view, true, true);
        true
    }

    fn begin(&mut self, session: &str, page: &str, view: View, auto: bool, working: bool) {
        let back = self
            .now
            .take()
            .map_or_else(|| (page.to_owned(), view), |one| one.back);
        self.now = Some(Following {
            session: session.to_owned(),
            page: page.to_owned(),
            view,
            back,
            auto,
            working,
        });
    }

    /// Following is about to put the view there; the change that follows is not the person's.
    pub fn moved_view(&mut self, page: &str, view: View) {
        if let Some(one) = &mut self.now {
            page.clone_into(&mut one.page);
            one.view = view;
        }
    }

    /// The view is there now. A page or view that following did not make is the person's, and
    /// ends it where the view is. Whether it ended.
    pub fn view_changed(&mut self, page: &str, view: View) -> bool {
        let Some(one) = &self.now else { return false };
        if one.page == page && same_view(one.view, view) {
            return false;
        }
        self.end(true);
        true
    }

    /// The person pressed Stop following: the page and view to go back to, when the view is still
    /// on the page they came from.
    pub fn stop(&mut self) -> Option<View> {
        self.end(true)
    }

    /// The agent rests (`working` false) or went away (`present` false). The answer is the view
    /// to give back when following ends by it.
    pub fn agent_changed(&mut self, session: &str, present: bool, working: bool) -> Option<View> {
        if !present || !working {
            self.declined.retain(|one| one != session);
        }
        let one = self.now.as_mut()?;
        if one.session != session {
            return None;
        }
        one.working = working;
        if present && (working || !one.auto) {
            return None;
        }
        // An agent that only rests leaves the view where its work is.
        let back = self.end(false);
        if present { None } else { back }
    }

    fn end(&mut self, by_person: bool) -> Option<View> {
        let one = self.now.take()?;
        if by_person && one.working && !self.declined.contains(&one.session) {
            self.declined.push(one.session);
        }
        (one.back.0 == one.page).then_some(one.back.1)
    }
}

/// The same view but for the rounding of a round trip through the canvas.
fn same_view(a: View, b: View) -> bool {
    let near = |a: f64, b: f64, slack: f64| (a - b).abs() <= slack;
    near(a.pan.x, b.pan.x, 0.01)
        && near(a.pan.y, b.pan.y, 0.01)
        && near(a.zoom, b.zoom, a.zoom.abs() * 1e-6)
}
