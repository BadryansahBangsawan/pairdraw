//! Following an agent and the arrow at the edge.

use std::f64::consts::{FRAC_PI_2, PI};

use app_presence::follow::{Follow, View, edge_arrow, view_showing};
use app_presence::{Point, Rect};

const AREA: Rect = Rect {
    x: 100.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn view(x: f64, y: f64, zoom: f64) -> View {
    View {
        pan: at(x, y),
        zoom,
    }
}

#[test]
fn the_agent_comes_to_the_middle_of_what_is_visible_at_the_same_zoom() {
    let shown = view_showing(at(1000.0, -40.0), view(3.0, 4.0, 2.0), AREA);
    assert_eq!(shown.zoom, 2.0);
    assert_eq!(shown.to_screen(at(1000.0, -40.0)), at(500.0, 300.0));
}

#[test]
fn an_agent_in_view_has_no_arrow() {
    assert_eq!(
        edge_arrow(at(500.0, 300.0), view(0.0, 0.0, 1.0), AREA, 20.0),
        None
    );
    assert_eq!(
        edge_arrow(at(100.0, 0.0), view(0.0, 0.0, 1.0), AREA, 20.0),
        None
    );
    // Under the panel at the left is not in view.
    assert!(edge_arrow(at(99.0, 300.0), view(0.0, 0.0, 1.0), AREA, 20.0).is_some());
}

#[test]
fn the_arrow_sits_at_the_edge_and_points_to_the_agent() {
    for (agent, place, angle) in [
        (at(5000.0, 300.0), at(880.0, 300.0), 0.0),
        (at(-5000.0, 300.0), at(120.0, 300.0), PI),
        (at(500.0, 9000.0), at(500.0, 580.0), FRAC_PI_2),
        (at(500.0, -9000.0), at(500.0, 20.0), -FRAC_PI_2),
        // 1000 right and 700 down: the right edge is reached first, 380 right, 266 down.
        (
            at(1500.0, 1000.0),
            at(880.0, 566.0),
            (700.0f64).atan2(1000.0),
        ),
    ] {
        let arrow = edge_arrow(agent, view(0.0, 0.0, 1.0), AREA, 20.0).expect("out of view");
        assert!((arrow.at.x - place.x).abs() < 1e-9, "{agent:?}: {arrow:?}");
        assert!((arrow.at.y - place.y).abs() < 1e-9, "{agent:?}: {arrow:?}");
        assert!((arrow.angle - angle).abs() < 1e-9, "{agent:?}: {arrow:?}");
    }
    // At a zoom the same agent is elsewhere on the screen.
    assert_eq!(
        edge_arrow(at(1500.0, 1000.0), view(0.0, 0.0, 0.5), AREA, 20.0),
        None
    );
}

#[test]
fn following_ends_at_the_persons_first_pan_or_zoom() {
    let start = view(0.0, 0.0, 1.0);
    let shown = view(-300.0, 20.0, 1.0);
    for changed in [view(-301.0, 20.0, 1.0), view(-300.0, 20.0, 1.1)] {
        let mut follow = Follow::default();
        follow.start("a", true, "page-1", start);
        follow.moved_view("page-1", shown);
        assert!(!follow.view_changed("page-1", shown), "its own move");
        assert_eq!(follow.session(), Some("a"));
        assert!(follow.view_changed("page-1", changed));
        assert_eq!(follow.session(), None);
        assert!(!follow.view_changed("page-1", start), "it ended already");
    }
    let mut follow = Follow::default();
    follow.start("a", true, "page-1", start);
    assert!(
        follow.view_changed("page-2", start),
        "the person went to another page"
    );
}

#[test]
fn stop_gives_the_view_back_on_the_page_it_came_from() {
    let start = view(5.0, 6.0, 1.0);
    let mut follow = Follow::default();
    follow.start("a", true, "page-1", start);
    follow.moved_view("page-1", view(-300.0, 20.0, 1.0));
    // Another agent: the way back stays the first one.
    follow.start("b", true, "page-1", view(-300.0, 20.0, 1.0));
    assert_eq!(follow.stop(), Some(start));

    follow.start("a", true, "page-1", start);
    follow.moved_view("page-2", view(0.0, 0.0, 1.0));
    assert_eq!(follow.stop(), None);
    assert_eq!(follow.stop(), None);
}

#[test]
fn the_setting_leaves_an_agent_alone_that_the_person_stopped_following() {
    let start = view(0.0, 0.0, 1.0);
    let mut follow = Follow::default();
    assert!(follow.start_auto("a", "page-1", start));
    assert!(
        !follow.start_auto("b", "page-1", start),
        "it follows one already"
    );
    follow.stop();
    assert!(!follow.start_auto("a", "page-1", start));
    assert!(follow.start_auto("b", "page-1", start));
    // An agent the setting follows is let go when it rests, where the view is.
    assert_eq!(follow.agent_changed("b", true, false), None);
    assert_eq!(follow.session(), None);
    follow.agent_changed("a", true, false);
    assert!(follow.start_auto("a", "page-1", start));
}

#[test]
fn an_agent_the_person_picked_is_followed_while_it_rests_until_it_leaves() {
    let start = view(0.0, 0.0, 1.0);
    let mut follow = Follow::default();
    follow.start("a", true, "page-1", start);
    assert_eq!(follow.agent_changed("a", true, false), None);
    assert_eq!(follow.session(), Some("a"));
    assert_eq!(follow.agent_changed("a", false, false), Some(start));
    assert_eq!(follow.session(), None);
}
