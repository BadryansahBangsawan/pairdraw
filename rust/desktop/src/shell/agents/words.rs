//! What the agents' parts say, in the language of the app.

use app_agent_steps::{Step, Subject, Verb};
use app_presence::agents::{Agent, State};
use app_presence::brand::Brand;
use chrono::{DateTime, Local, TimeZone as _};

use crate::shell::dates;
use crate::shell::language::{fill, native, tr_count};
use crate::shell::locale;

/// The id `Agents` of `theme.slint` knows a brand by; empty for the plug.
pub(super) fn brand_id(brand: Brand) -> &'static str {
    match brand {
        Brand::ClaudeCode => "claude",
        Brand::Codex => "codex",
        Brand::Gemini => "gemini",
        Brand::Cursor => "cursor",
        Brand::Omp => "omp",
        Brand::Other => "",
    }
}

/// A time of the day as the language writes it; `at` is in milliseconds of the calendar.
pub(super) fn time(at: f64) -> String {
    let moment: Option<DateTime<Local>> = Local.timestamp_millis_opt(at as i64).single();
    moment.map_or_else(String::new, |moment| {
        dates::clock(&moment.format("%H:%M").to_string(), &locale())
    })
}

/// Minutes and seconds since something began: `0.42`.
pub(super) fn since(ms: f64) -> String {
    let seconds = (ms.max(0.0) / 1000.0) as u64;
    format!("{}.{:02}", seconds / 60, seconds % 60)
}

/// How long a run of steps took.
pub(super) fn span(ms: f64) -> String {
    let minutes = ((ms / 60_000.0).round() as usize).max(1);
    fill(native("minutesShort"), &[("count", &minutes.to_string())])
}

pub(super) fn steps(count: usize) -> String {
    tr_count("native", "agentSteps", count, "1 step", "{count} steps")
}

/// "4 of 6" when the agent said how many it will make, else "4 steps": a total is never made up.
fn progress(agent: &Agent) -> String {
    match agent.steps_planned {
        Some(total) if total > 0 => fill(
            native("agentStepOf"),
            &[
                ("done", &agent.steps_done.min(total).to_string()),
                ("count", &total.to_string()),
            ],
        ),
        _ => steps(agent.steps_done),
    }
}

/// The word at an agent's pointer.
pub(super) fn work(state: State) -> &'static str {
    match state {
        State::Planning => native("workPlanning"),
        State::Drawing => native("workDrawing"),
        State::Writing => native("workWriting"),
        State::Reading => native("workReading"),
        State::Placing => native("workPlacing"),
        _ => "",
    }
}

/// The word at the end of its row.
pub(super) fn state(agent: &Agent, paused: bool) -> &'static str {
    if paused {
        return native("statePaused");
    }
    match agent.state {
        State::Planning => native("statePlanning"),
        State::Drawing => native("stateDrawing"),
        State::Writing => native("stateWriting"),
        State::Reading => native("stateReading"),
        State::Placing => native("statePlacing"),
        State::Thinking => native("stateThinking"),
        State::WaitingForAnswer => native("questionWaiting"),
        State::Resting => native("stateResting"),
        State::Disconnected => native("stateLeft"),
    }
}

/// The line under an agent's name. `place` is the frame it works in, `at` the time of its last
/// call.
pub(super) fn line(agent: &Agent, place: &str, paused: bool, at: f64) -> String {
    let with = |text: &str, slots: &[(&str, &str)]| fill(text, slots);
    match agent.state {
        _ if paused && agent.state.is_working() => native("statePaused").to_owned(),
        State::Disconnected => {
            let left = with(native("agentLostAt"), &[("time", &time(at))]);
            if agent.steps_done > 0 {
                format!("{left}, {}", progress(agent))
            } else {
                left
            }
        }
        State::WaitingForAnswer => native("questionWaiting").to_owned(),
        State::Resting if agent.steps_done == 0 => native("agentConnected").to_owned(),
        State::Resting => with(
            native("agentFinished"),
            &[("name", place), ("time", &time(at))],
        )
        .replace("  ", " "),
        State::Reading if !place.is_empty() => with(native("agentReadingIn"), &[("name", place)]),
        State::Writing if !place.is_empty() => with(native("agentWritingIn"), &[("name", place)]),
        State::Planning => native("statePlanning").to_owned(),
        _ if agent.steps_done > 0 && !place.is_empty() => {
            format!("{place}, {}", progress(agent))
        }
        _ if agent.steps_done > 0 => progress(agent),
        _ if !place.is_empty() => with(native("agentDrawingIn"), &[("name", place)]),
        _ => state(agent, false).to_owned(),
    }
}

/// What the island says of an agent at work.
pub(super) fn headline(agent: &Agent, place: &str) -> String {
    let text = match agent.state {
        State::Planning => native("islandPlanning"),
        State::Reading if !place.is_empty() => native("islandReading"),
        State::Writing if !place.is_empty() => native("islandWriting"),
        _ if place.is_empty() => native("islandWorking"),
        _ => native("islandBuilding"),
    };
    fill(text, &[("name", &agent.name), ("place", place)])
}

fn what(subject: &Subject) -> String {
    match (subject.names.as_slice(), subject.count) {
        ([one], 1) => one.clone(),
        ([one, two], 2) => fill(native("andTwo"), &[("a", one), ("b", two)]),
        (_, count) => tr_count("native", "agentLayers", count, "1 layer", "{count} layers"),
    }
}

/// A step's line: "Placed 2 layers", "Made the frame Checkout".
pub(super) fn step(step: &Step) -> String {
    let frame = step.subject.kind == Some("FRAME") && step.subject.count == 1;
    let text = match step.verb {
        _ if step.subject.count == 0 => return native("stepSettings").to_owned(),
        Verb::Made if frame => native("stepMadeFrame"),
        Verb::Made => native("stepMade"),
        Verb::Placed => native("stepPlaced"),
        Verb::Wrote => native("stepWrote"),
        Verb::Changed => native("stepChanged"),
        Verb::Moved => native("stepMoved"),
        Verb::Removed => native("stepRemoved"),
        Verb::Read => native("stepRead"),
    };
    fill(text, &[("name", &what(&step.subject))])
}

/// The same in a word or two, for a node of the playback bar.
pub(super) fn step_short(step: &Step) -> String {
    if step.subject.count == 0 {
        native("stepSettings").to_owned()
    } else {
        what(&step.subject)
    }
}

pub(super) fn step_kind(step: &Step) -> &'static str {
    match step.verb {
        Verb::Made if step.subject.kind == Some("FRAME") => "frame",
        Verb::Made => "made",
        Verb::Placed => "placed",
        Verb::Wrote => "wrote",
        Verb::Changed => "changed",
        Verb::Moved => "moved",
        Verb::Removed => "removed",
        Verb::Read => "read",
    }
}

/// Where and when a step was made.
pub(super) fn step_detail(step: &Step) -> String {
    match step.detail() {
        Some(place) => format!("{place}, {}", time(step.at)),
        None => time(step.at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_presence::agents::Agents;
    use serde_json::json;

    #[test]
    fn a_count_names_a_total_only_when_the_agent_gave_one() {
        let mut agents = Agents::default();
        for at in 0..4 {
            let call = agents.call_started("a", "claude-code", None, "render", &json!({}), 0.0);
            agents.call_finished("a", call, true, None, f64::from(at));
        }
        let line_of = |agents: &Agents| line(&agents.list()[0], "Checkout", false, 0.0);
        assert_eq!(line_of(&agents), "Checkout, 4 steps");
        agents.planned("a", Some(6));
        assert_eq!(line_of(&agents), "Checkout, 4 of 6");
    }

    #[test]
    fn time_since_something_began() {
        assert_eq!(since(42_400.0), "0.42");
        assert_eq!(since(80_000.0), "1.20");
        assert_eq!(since(-5.0), "0.00");
    }
}
