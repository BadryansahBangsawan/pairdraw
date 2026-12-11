//! `profiler/phase-timer.ts`: the phase timer the renderer's profiler keeps, timing named phases
//! on a clock and marking each finished one for the browser's performance panel.

use std::collections::HashMap;
use std::time::Instant;

use indexmap::IndexMap;

/// The performance panel's colour for a phase (`colorForPhase`).
pub fn color_for_phase(name: &[u16]) -> &'static str {
    let name = String::from_utf16_lossy(name);
    match name.as_str() {
        "frame" => "primary",
        "render:flush" => "tertiary-dark",
        "render:recordPicture" => "tertiary",
        _ if name.starts_with("render:") => "secondary",
        _ if name.starts_with("layout:") => "secondary-dark",
        _ => "secondary-light",
    }
}

/// The weight of a phase's newest duration in its running average (`SMOOTH`).
const SMOOTH: f64 = 0.05;

/// One `performance.measure` entry: the phase and its colour on the `Pairdraw` / `Renderer` track.
pub struct Measure {
    pub name: Vec<u16>,
    pub color: &'static str,
}

/// `PhaseTimer`: off until `enabled`; the running average of each phase's duration, in the order
/// the phases were first timed, and the measures it made.
pub struct PhaseTimer {
    pub enabled: bool,
    pub averages: IndexMap<Vec<u16>, f64>,
    pub measures: Vec<Measure>,
    starts: HashMap<Vec<u16>, f64>,
    origin: Instant,
}

impl Default for PhaseTimer {
    fn default() -> Self {
        Self {
            enabled: false,
            averages: IndexMap::new(),
            measures: Vec::new(),
            starts: HashMap::new(),
            origin: Instant::now(),
        }
    }
}

impl PhaseTimer {
    /// `performance.now()`: milliseconds since the timer was made.
    fn now(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
    }

    /// `beginPhase(name)`.
    pub fn begin_phase(&mut self, name: &[u16]) {
        if !self.enabled {
            return;
        }
        let now = self.now();
        self.starts.insert(name.to_vec(), now);
    }

    /// `endPhase(name)`.
    pub fn end_phase(&mut self, name: &[u16]) {
        if !self.enabled {
            return;
        }
        let Some(start) = self.starts.remove(name) else {
            return;
        };
        let duration = self.now() - start;
        let average = match self.averages.get(name) {
            None => duration,
            Some(prev) => prev + (duration - prev) * SMOOTH,
        };
        self.averages.insert(name.to_vec(), average);
        self.measures.push(Measure {
            name: name.to_vec(),
            color: color_for_phase(name),
        });
    }

    /// `clearPhases()`.
    pub fn clear_phases(&mut self) {
        self.starts.clear();
        self.averages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_only_while_enabled() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let mut timer = PhaseTimer::default();
        timer.begin_phase(&units("frame"));
        timer.end_phase(&units("frame"));
        assert!(timer.measures.is_empty());
        timer.enabled = true;
        timer.begin_phase(&units("render:flush"));
        timer.end_phase(&units("render:flush"));
        timer.end_phase(&units("render:flush"));
        assert_eq!(timer.measures.len(), 1);
        assert_eq!(timer.measures[0].color, "tertiary-dark");
        assert_eq!(
            timer.averages.keys().cloned().collect::<Vec<_>>(),
            vec![units("render:flush")]
        );
    }
}
