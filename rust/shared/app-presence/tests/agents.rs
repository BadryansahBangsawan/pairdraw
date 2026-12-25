//! One entry per MCP session: brand, name, state, place and steps.

use app_presence::agents::{Agents, State, placement};
use app_presence::brand::{Brand, display_name};
use app_presence::{Point, Rect};
use serde_json::{Value, json};

fn names(agents: &Agents) -> Vec<&str> {
    agents
        .list()
        .iter()
        .map(|agent| agent.name.as_str())
        .collect()
}

fn call(agents: &mut Agents, session: &str, tool: &str, args: Value, now: f64) -> u64 {
    agents.call_started(session, "claude-code", Some("doc-1"), tool, &args, now)
}

fn state(agents: &Agents, session: &str) -> State {
    agents.get(session).expect("the session").state
}

#[test]
fn the_client_tells_the_brand() {
    for (client, brand, name) in [
        ("claude-code", Brand::ClaudeCode, "Claude Code"),
        ("codex-mcp-client", Brand::Codex, "Codex"),
        ("gemini-cli-mcp-client", Brand::Gemini, "Gemini"),
        ("cursor-vscode", Brand::Cursor, "Cursor"),
        ("omp-coding-agent", Brand::Omp, "omp"),
        ("Zed", Brand::Other, "Zed"),
        // Only a client that leads with the name is that brand.
        ("claude-ai", Brand::Other, "claude-ai"),
        ("my-cursor-theme", Brand::Other, "my-cursor-theme"),
        ("computer", Brand::Other, "computer"),
        ("  ", Brand::Other, "Agent"),
        ("bad\u{202e}\u{7}\nname", Brand::Other, "bad name"),
    ] {
        assert_eq!(Brand::of(client), brand, "{client:?}");
        assert_eq!(display_name(client), name, "{client:?}");
    }
    assert_eq!(display_name(&"x".repeat(90)).len(), 40);
}

#[test]
fn two_sessions_of_one_brand_stay_apart() {
    let mut agents = Agents::default();
    agents.opened("a", "claude-code", 0.0);
    agents.opened("b", "claude-code", 1.0);
    agents.opened("c", "codex-mcp-client", 2.0);
    agents.opened("d", "claude-code", 3.0);
    assert_eq!(
        names(&agents),
        ["Claude Code", "Claude Code 2", "Codex", "Claude Code 3"]
    );
    let work = call(&mut agents, "b", "render", json!({}), 5.0);
    assert_eq!(state(&agents, "a"), State::Resting);
    assert_eq!(state(&agents, "b"), State::Drawing);
    agents.call_finished("b", work, true, None, 6.0);
    assert_eq!(agents.get("a").map(|agent| agent.steps_done), Some(0));
    assert_eq!(agents.get("b").map(|agent| agent.steps_done), Some(1));
}

#[test]
fn a_call_shows_what_it_does_and_then_the_agent_thinks_and_rests() {
    let mut agents = Agents::default();
    for (tool, args, expected) in [
        ("get_style", json!({}), State::Planning),
        ("render", json!({}), State::Drawing),
        ("set_text", json!({"id": "1:2"}), State::Writing),
        ("describe", json!({}), State::Reading),
        ("set_image_fill", json!({"id": "1:2"}), State::Placing),
        ("ask_person", json!({}), State::WaitingForAnswer),
        ("something_new", json!({}), State::Thinking),
    ] {
        let id = call(&mut agents, "a", tool, args, 100.0);
        assert_eq!(state(&agents, "a"), expected, "{tool}");
        agents.call_finished("a", id, false, None, 200.0);
        assert_eq!(state(&agents, "a"), State::Thinking);
    }
    assert_eq!(agents.next_tick(1200.0), Some(19_000.0));
    assert!(!agents.tick(20_199.0));
    assert!(agents.tick(20_200.0));
    assert_eq!(state(&agents, "a"), State::Resting);
}

#[test]
fn an_agent_that_waits_for_an_answer_never_rests_and_shows_it_waits() {
    let mut agents = Agents::default();
    let question = call(&mut agents, "a", "ask_person", json!({}), 0.0);
    let reading = call(&mut agents, "a", "describe", json!({}), 10.0);
    assert_eq!(state(&agents, "a"), State::WaitingForAnswer);
    agents.call_finished("a", reading, false, None, 20.0);
    agents.tick(3_600_000.0);
    assert_eq!(state(&agents, "a"), State::WaitingForAnswer);
    assert_eq!(agents.next_tick(3_600_000.0), None);
    agents.call_finished("a", question, false, None, 3_600_001.0);
    assert_eq!(state(&agents, "a"), State::Thinking);
}

#[test]
fn an_agent_works_at_the_corner_of_the_layers_it_touched() {
    let at = |x: f64, y: f64| Rect {
        x,
        y,
        width: 10.0,
        height: 10.0,
    };
    let place = placement(&[
        ("1:2".into(), "page-1".into(), at(50.0, 20.0)),
        ("1:3".into(), "page-1".into(), at(30.0, 90.0)),
        ("2:1".into(), "page-2".into(), at(-900.0, -900.0)),
    ])
    .expect("a place");
    assert_eq!(place.pointer, Point { x: 30.0, y: 20.0 });
    assert_eq!((place.page.as_str(), place.layers.len()), ("page-1", 2));
    assert_eq!(placement(&[]), None);

    let mut agents = Agents::default();
    let first = call(&mut agents, "a", "render", json!({}), 0.0);
    agents.call_finished("a", first, true, Some(place.clone()), 1.0);
    // A call that touched nothing leaves the pointer where it was.
    let second = call(&mut agents, "a", "fonts", json!({"action": "list"}), 2.0);
    agents.call_finished("a", second, false, None, 3.0);
    assert_eq!(
        agents.get("a").and_then(|agent| agent.place.clone()),
        Some(place)
    );
    // Another document: that place is not in it.
    agents.call_started(
        "a",
        "claude-code",
        Some("doc-2"),
        "describe",
        &json!({}),
        4.0,
    );
    assert_eq!(agents.get("a").and_then(|agent| agent.place.clone()), None);
}

#[test]
fn a_client_that_left_is_shown_until_it_comes_back() {
    let mut agents = Agents::default();
    agents.opened("a", "claude-code", 0.0);
    agents.opened("b", "claude-code", 0.0);
    agents.planned("a", Some(6));
    let work = call(&mut agents, "a", "render", json!({}), 1.0);
    agents.call_finished("a", work, true, None, 2.0);
    let lost = call(&mut agents, "a", "render", json!({}), 3.0);
    agents.closed("a", 4.0);
    let left = agents.get("a").expect("still there");
    assert_eq!((left.state, left.since), (State::Disconnected, 4.0));
    assert_eq!((left.steps_done, left.steps_planned), (1, Some(6)));
    // The call it left behind ends without waking it.
    agents.call_finished("a", lost, true, None, 5.0);
    assert_eq!(state(&agents, "a"), State::Disconnected);

    assert_eq!(agents.opened("c", "claude-code", 9.0).as_deref(), Some("a"));
    assert_eq!(names(&agents), ["Claude Code", "Claude Code 2"]);
    agents.forget("c");
    assert_eq!(
        names(&agents).len(),
        2,
        "one that is connected cannot be put away"
    );
    agents.closed("c", 10.0);
    agents.forget("c");
    assert_eq!(names(&agents), ["Claude Code 2"]);
}

#[test]
fn a_silent_client_is_forgotten_after_ten_minutes() {
    let mut agents = Agents::default();
    agents.opened("a", "claude-code", 0.0);
    agents.tick(599_999.0);
    assert_eq!(agents.list().len(), 1);
    assert!(agents.tick(600_000.0));
    assert_eq!(agents.list().len(), 0);
}
