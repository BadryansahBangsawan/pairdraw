//! `profiler/phase-timer.ts`: the phase timer the renderer's profiler keeps, timing named phases
//! on a clock and marking each finished one for the browser's performance panel.

use std::collections::HashMap;
use std::time::Instant;

use indexmap::IndexMap;
use sg_script::encode::{enc_num, enc_units};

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

/// `enc_units` of a string's UTF-16 units (`encode(string)`).
fn text(s: &str) -> String {
    enc_units(&s.encode_utf16().collect::<Vec<u16>>())
}

/// `NodeProfile` (`profiler/frame/capture.ts:3`): one layer's span in the captured frame.
#[derive(Clone, Default)]
pub struct NodeProfile {
    pub node_id: String,
    pub name: String,
    pub kind: String,
    pub depth: usize,
    pub start_time: f64,
    pub end_time: f64,
    pub self_time: f64,
    pub draw_calls: f64,
    pub culled: bool,
    pub children: Vec<NodeProfile>,
}

impl NodeProfile {
    /// The profile as the driver writes it (keys sorted by the codec).
    pub fn to_json(&self) -> String {
        let children: Vec<String> = self.children.iter().map(NodeProfile::to_json).collect();
        format!(
            "{{\"children\":[{}],\"culled\":{},\"depth\":{},\"drawCalls\":{},\"endTime\":{},\"name\":{},\"nodeId\":{},\"selfTime\":{},\"startTime\":{},\"type\":{}}}",
            children.join(","),
            self.culled,
            self.depth,
            enc_num(self.draw_calls),
            enc_num(self.end_time),
            text(&self.name),
            text(&self.node_id),
            enc_num(self.self_time),
            enc_num(self.start_time),
            text(&self.kind),
        )
    }
}

/// `CaptureStack` (`profiler/frame/capture.ts:33`): the open spans and the finished roots. Times
/// come from the caller's `now` the way the TS class reads `performance.now()`, so the driver
/// supplies its clock.
#[derive(Default)]
pub struct CaptureStack {
    stack: Vec<NodeProfile>,
    roots: Vec<NodeProfile>,
    frame_start: f64,
}

impl CaptureStack {
    /// `begin(nodeId, name, type, culled)` at `now`.
    pub fn begin(&mut self, node_id: String, name: String, kind: String, culled: bool, now: f64) {
        self.stack.push(NodeProfile {
            node_id,
            name,
            kind,
            depth: self.stack.len(),
            start_time: now - self.frame_start,
            culled,
            ..NodeProfile::default()
        });
    }

    /// `end(drawCallsDelta)` at `now`; an empty stack does nothing.
    pub fn end(&mut self, draw_calls: f64, now: f64) {
        let Some(mut profile) = self.stack.pop() else {
            return;
        };
        profile.end_time = now - self.frame_start;
        profile.draw_calls = draw_calls;
        let children_time: f64 = profile
            .children
            .iter()
            .map(|child| child.end_time - child.start_time)
            .sum();
        profile.self_time = profile.end_time - profile.start_time - children_time;
        match self.stack.last_mut() {
            Some(parent) => parent.children.push(profile),
            None => self.roots.push(profile),
        }
    }

    /// `reset(frameStart)`.
    pub fn reset(&mut self, frame_start: f64) {
        self.stack.clear();
        self.roots.clear();
        self.frame_start = frame_start;
    }

    /// `getRootProfiles()`.
    pub fn root_profiles(&self) -> &[NodeProfile] {
        &self.roots
    }
}

/// `CaptureSession` (`profiler/capture-session.ts:4`).
pub struct CaptureSession {
    pub stack: CaptureStack,
    pub frame_start: f64,
}

/// `createCaptureSession(frameStart)`.
pub fn create_capture_session(frame_start: f64) -> CaptureSession {
    let mut stack = CaptureStack::default();
    stack.reset(frame_start);
    CaptureSession { stack, frame_start }
}

/// The `FrameStats` fields `createFrameCapture` reads (`profiler/frame/stats.ts`).
#[derive(Default)]
pub struct FrameStats {
    pub cpu_time: f64,
    pub total_nodes: f64,
    pub culled_nodes: f64,
    pub draw_calls: f64,
    pub scene_picture_cache_hit: bool,
    pub scene_picture_mode: String,
    pub scene_picture_miss_reason: String,
    pub scene_picture_draw_time: f64,
    pub scene_picture_record_time: f64,
    pub flush_time: f64,
}

impl FrameStats {
    /// The stats as a `FrameCapture` writes it, `rootProfiles` last, keys sorted as the codec
    /// writes objects.
    fn fields(&self, timestamp: f64, total_time: f64, gpu_time: f64, roots: &str) -> String {
        format!(
            "{{\"cpuTimeMs\":{},\"culledNodes\":{},\"drawCalls\":{},\"flushTimeMs\":{},\"gpuTimeMs\":{},\"rootProfiles\":{},\"scenePictureCacheHit\":{},\"scenePictureDrawTimeMs\":{},\"scenePictureMissReason\":{},\"scenePictureMode\":{},\"scenePictureRecordTimeMs\":{},\"timestamp\":{},\"totalNodes\":{},\"totalTimeMs\":{}}}",
            enc_num(self.cpu_time),
            enc_num(self.culled_nodes),
            enc_num(self.draw_calls),
            enc_num(self.flush_time),
            enc_num(gpu_time),
            roots,
            self.scene_picture_cache_hit,
            enc_num(self.scene_picture_draw_time),
            text(&self.scene_picture_miss_reason),
            text(&self.scene_picture_mode),
            enc_num(self.scene_picture_record_time),
            enc_num(timestamp),
            enc_num(self.total_nodes),
            enc_num(total_time),
        )
    }
}

/// `createFrameCapture(session, stats, gpuTimer, now)`: the capture as the driver writes it.
pub fn create_frame_capture(
    session: &CaptureSession,
    stats: &FrameStats,
    gpu_time_ms: f64,
    now: f64,
) -> String {
    let total_time = now - session.frame_start;
    let roots: Vec<String> = session
        .stack
        .root_profiles()
        .iter()
        .map(NodeProfile::to_json)
        .collect();
    stats.fields(
        session.frame_start,
        total_time,
        gpu_time_ms,
        &format!("[{}]", roots.join(",")),
    )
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
