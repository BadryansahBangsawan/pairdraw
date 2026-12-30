//! What Home shows of a file beyond its name: its first frames drawn one by one, and the words of its layers and notes
//! with their places, for the search. A single worker reads one file after another, so many files cost the window
//! nothing and the memory of one document at a time. A file that is large keeps the preview it carries.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use slint::ComponentHandle as _;

use super::Shell;
use super::home_layout::Rect;
use super::thumbnails::{Key, Pixels, decode};
use crate::UI5;
use crate::document::Document;

/// A file above this is not opened for its frames.
const LARGEST: u64 = 24 * 1024 * 1024;
/// How many frames a file shows, and how many pixels each gets on its longer side: the newest file, and any other.
const LARGE: (usize, f64) = (3, 1040.0);
const SMALL: (usize, f64) = (1, 680.0);
/// Layers read per file.
const MOST_WORDS: usize = 4000;

/// A layer or a note the search can find.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    /// The layer's id; empty for a note.
    pub id: String,
    pub text: String,
    pub note: bool,
    /// The shown frame it is in, and its place there as parts of the frame's width and height.
    pub frame: usize,
    pub place: Rect,
}

#[derive(Clone, Debug, Default)]
struct Read {
    missing: bool,
    /// The size of each shown frame, with its picture.
    frames: Vec<(f32, f32, Pixels)>,
    /// How many frames the first page has.
    count: usize,
    words: Vec<Word>,
}

pub(super) struct Look {
    pub missing: bool,
    pub frames: Vec<(f32, f32, slint::Image)>,
    pub count: usize,
    pub words: Vec<Word>,
}

/// What the worker reads: a file, and whether as the large one, or a draft that carries no preview.
enum Job {
    File(String, bool),
    Draft(Vec<u8>),
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<(Key, Job)>,
    running: bool,
    read: Vec<(Key, Read)>,
}

#[derive(Default)]
pub struct Looks {
    known: HashMap<Key, Rc<Look>>,
    /// What was asked for, and whether as the large one.
    asked: HashSet<(Key, bool)>,
    queue: Arc<Mutex<Queue>>,
}

impl Looks {
    /// Keeps what `key` shows in place of what the same file showed before: every save gives a file a new time.
    fn keep(&mut self, key: Key, look: Look) {
        self.known.retain(|(path, _), _| *path != key.0);
        self.asked
            .retain(|(asked, _)| asked.0 != key.0 || *asked == key);
        self.known.insert(key, Rc::new(look));
    }
}

impl Shell {
    pub(super) fn home_look(&self, key: &Key) -> Option<Rc<Look>> {
        self.home_looks.borrow().known.get(key).cloned()
    }

    /// Whether files are still being read, so a search may find more.
    pub(super) fn home_looks_reading(&self) -> bool {
        self.home_looks
            .borrow()
            .queue
            .lock()
            .is_ok_and(|queue| queue.running)
    }

    /// Takes what was read since, and has those of `files` read that nobody asked for yet, in this order, the first
    /// `large` of them with more frames and more detail.
    pub(super) fn load_home_looks(&self, files: &[Key], large: usize) {
        self.take_home_looks();
        let new = files
            .iter()
            .enumerate()
            .filter_map(|(at, key)| {
                let mut looks = self.home_looks.borrow_mut();
                let large = at < large;
                // What was read large serves small too.
                let new = (large || !looks.asked.contains(&(key.clone(), true)))
                    && looks.asked.insert((key.clone(), large));
                new.then(|| (key.clone(), Job::File(key.0.clone(), large)))
            })
            .collect();
        self.read_home_looks(new);
    }

    /// Has the page of a draft drawn. A draft is written while the person draws, so it goes without a preview: that
    /// would hold up the window, here it costs it nothing.
    pub(super) fn draw_draft(&self, key: &Key, bytes: Vec<u8>) {
        let asked = (key.clone(), false);
        if bytes.len() as u64 <= LARGEST && self.home_looks.borrow_mut().asked.insert(asked) {
            self.read_home_looks(vec![(key.clone(), Job::Draft(bytes))]);
        }
    }

    pub(super) fn drawn_draft(&self, key: &Key) -> Option<slint::Image> {
        self.take_home_looks();
        let look = self.home_look(key)?;
        look.frames.first().map(|(_, _, picture)| picture.clone())
    }

    fn take_home_looks(&self) {
        let mut looks = self.home_looks.borrow_mut();
        let queue = Arc::clone(&looks.queue);
        let Ok(mut queue) = queue.lock() else {
            return;
        };
        for (key, read) in queue.read.drain(..) {
            let look = Look {
                missing: read.missing,
                frames: read
                    .frames
                    .into_iter()
                    .map(|(w, h, pixels)| (w, h, slint::Image::from_rgba8(pixels)))
                    .collect(),
                count: read.count,
                words: read.words,
            };
            looks.keep(key, look);
        }
    }

    fn read_home_looks(&self, new: Vec<(Key, Job)>) {
        let shared = Arc::clone(&self.home_looks.borrow().queue);
        let Ok(mut queue) = shared.lock() else {
            return;
        };
        queue.waiting.extend(new);
        if queue.running || queue.waiting.is_empty() {
            return;
        }
        queue.running = true;
        drop(queue);
        let queue = Arc::clone(&shared);
        let window = self.window.clone();
        let work = move || {
            while let Some((key, job)) = next(&queue) {
                let read = match job {
                    Job::File(path, large) => read(&path, if large { LARGE } else { SMALL }),
                    Job::Draft(bytes) => page_of(&bytes).unwrap_or_default(),
                };
                let Ok(mut queue) = queue.lock() else {
                    return;
                };
                queue.read.push((key, read));
                // The last one tells the window that nothing more comes.
                queue.running = !queue.waiting.is_empty();
                let done = !queue.running;
                drop(queue);
                tell(&window);
                if done {
                    return;
                }
            }
        };
        if crate::end::spawn_drawing(work).is_err()
            && let Ok(mut queue) = shared.lock()
        {
            queue.running = false;
        }
    }
}

/// The next file to read; without one the worker has stopped.
fn next(queue: &Mutex<Queue>) -> Option<(Key, Job)> {
    let mut queue = queue.lock().ok()?;
    let next = queue.waiting.pop_front().filter(|_| !crate::end::ending());
    queue.running = next.is_some();
    next
}

fn tell(window: &slint::Weak<crate::MainWindow>) {
    let window = window.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(window) = window.upgrade() {
            window.global::<UI5>().invoke_thumbnails_read();
        }
    });
}

fn read(path: &str, detail: (usize, f64)) -> Read {
    if let Some(sample) = super::home_files::sample(path) {
        return look_at(|| Document::open_pen(sample.name, sample.text), detail)
            .unwrap_or_default();
    }
    let Ok(file) = std::fs::metadata(path) else {
        return Read {
            missing: true,
            ..Read::default()
        };
    };
    if file.len() > LARGEST {
        return Read::default();
    }
    look_at(|| Document::open(path), detail).unwrap_or_default()
}

/// The first page of a draft as one picture, the one a saved file carries.
fn page_of(bytes: &[u8]) -> Option<Read> {
    let mut document = Document::open_fig(bytes).ok()?;
    let page = document.first_page()?;
    let (drawn, _) = core_export::fig_thumbnail(document.graph_mut(), &page);
    let picture = decode(&drawn?.png)?;
    Some(Read {
        frames: vec![(picture.width() as f32, picture.height() as f32, picture)],
        ..Read::default()
    })
}

/// How many faces the process has registered so far.
fn faces() -> u64 {
    core_font_host::process_host().map_or(0, |host| host.borrow().generation())
}

/// The frames of the first page from left to right, with their places.
fn frames_of(document: &mut Document) -> Option<Vec<(JsString, [f64; 4])>> {
    let page = document.first_page()?;
    let graph = document.graph_mut();
    let mut frames: Vec<(JsString, [f64; 4])> = Vec::new();
    for id in graph.get_children(&page) {
        let framed = graph.node(&id).is_some_and(|node| {
            node.visible.value().copied().unwrap_or(true)
                && node.type_.value().is_some_and(|kind| {
                    matches!(
                        kind.as_str(),
                        "FRAME" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
                    )
                })
        });
        let bounds = graph.get_absolute_bounds(&id);
        if framed && bounds[2] >= 1.0 && bounds[3] >= 1.0 {
            frames.push((id, bounds));
        }
    }
    frames.sort_by(|(_, a), (_, b)| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    Some(frames)
}

/// The frames of the first page, drawn, with the words in them.
fn look_at(
    open: impl Fn() -> Result<Document, String>,
    (most, pixels): (usize, f64),
) -> Option<Read> {
    let before = faces();
    let mut document = open().ok()?;
    let frames = frames_of(&mut document)?;
    let page = &document.first_page()?;
    let graph = document.graph_mut();
    let mut read = Read {
        count: frames.len(),
        ..Read::default()
    };
    for (id, bounds) in frames.into_iter().take(most) {
        let options = pairdraw_renderer::export::RenderOptions {
            scale: (pixels / bounds[2].max(bounds[3])).min(2.0),
            ..pairdraw_renderer::export::RenderOptions::default()
        };
        let drawn =
            core_export::render_nodes(graph, page, Some(&id), std::slice::from_ref(&id), &options);
        let Some(mut pixels) = drawn.ok().flatten().and_then(|png| decode(&png)) else {
            break;
        };
        // A frame without a fill and with nothing in it would be a gap on Home: it stands there as an empty sheet.
        let seen = pixels.as_slice().iter().any(|pixel| pixel.a != 0);
        // One with something in it lies on the colour of its page, as in the design: dark words would be lost on a
        // dark Home.
        if seen && is_clear(graph, &id) {
            lay_on(
                &mut pixels,
                &pairdraw_renderer::export::page_color(graph, page),
            );
        }
        let picture = if seen { pixels } else { Pixels::new(0, 0) };
        read.frames
            .push((bounds[2] as f32, bounds[3] as f32, picture));
    }
    // A text is measured as its file is read. When drawing brought its fonts in, only a second reading knows how
    // wide it is.
    if faces() != before {
        document = open().ok()?;
    }
    let frames = frames_of(&mut document)?;
    let graph = document.graph_mut();
    for (at, (id, bounds)) in frames.iter().take(LARGE.0).enumerate() {
        words_in(graph, id, at, *bounds, &mut read.words);
    }
    read.words.extend(notes(graph));
    Some(read)
}

/// Whether the frame has no fill that shows.
fn is_clear(graph: &Graph, frame: &JsString) -> bool {
    let fills = graph.node(frame).and_then(|node| node.fills.value());
    !fills.is_some_and(|fills| fills.iter().any(|fill| fill.visible && fill.opacity > 0.0))
}

fn lay_on(pixels: &mut Pixels, color: &scene_graph::types::Color) {
    let part = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    let (r, g, b) = (part(color.r), part(color.g), part(color.b));
    for pixel in pixels.make_mut_slice() {
        let alpha = u32::from(pixel.a);
        let over = |top: u8, below: u32| {
            ((u32::from(top) * alpha + below * (255 - alpha) + 127) / 255) as u8
        };
        *pixel = slint::Rgba8Pixel::new(over(pixel.r, r), over(pixel.g, g), over(pixel.b, b), 255);
    }
}

fn words_in(graph: &mut Graph, frame: &JsString, at: usize, bounds: [f64; 4], out: &mut Vec<Word>) {
    let mut waiting = graph.get_children(frame);
    waiting.reverse();
    while let Some(id) = waiting.pop() {
        if out.len() >= MOST_WORDS {
            return;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if node.visible.value() == Some(&false) {
            continue;
        }
        let name = node
            .name
            .value()
            .map(ToString::to_string)
            .unwrap_or_default();
        let text = node
            .text
            .value()
            .map(ToString::to_string)
            .unwrap_or_default();
        let inner = graph.get_absolute_bounds(&id);
        let part = |from: f64, start: f64, whole: f64| ((from - start) / whole) as f32;
        out.push(Word {
            id: id.spelled(),
            text: if text.trim().is_empty() || name.contains(&text) {
                name
            } else {
                text
            },
            note: false,
            frame: at,
            place: Rect {
                x: part(inner[0], bounds[0], bounds[2]),
                y: part(inner[1], bounds[1], bounds[3]),
                width: (inner[2] / bounds[2]) as f32,
                height: (inner[3] / bounds[3]) as f32,
            },
        });
        let mut inside = graph.get_children(&id);
        inside.reverse();
        waiting.extend(inside);
    }
}

/// The first words of each note that is not deleted.
fn notes(graph: &Graph) -> Vec<Word> {
    let JsValue::Array(threads) = graph.read_comments() else {
        return Vec::new();
    };
    threads
        .iter()
        .filter_map(|thread| match thread {
            JsValue::Object(thread) if thread.get("deleted") != Some(&JsValue::Bool(true)) => {
                match thread.get("text") {
                    Some(JsValue::String(text)) => Some(String::from_utf16_lossy(text)),
                    _ => None,
                }
            }
            _ => None,
        })
        .map(|text| Word {
            id: String::new(),
            text,
            note: true,
            frame: usize::MAX,
            place: Rect::default(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KOPI: &str = r##"{"version":"2.8","children":[
        {"type":"frame","id":"b","name":"Detail","x":300,"y":0,"width":250,"height":520,"fill":"#1F3D2E","layout":"none","children":[
            {"type":"text","id":"t","name":"Title","x":25,"y":52,"content":"Palm sugar latte","fontSize":20,"fill":"#F6EFE2"}]},
        {"type":"frame","id":"a","name":"Home","x":0,"y":0,"width":250,"height":520,"fill":"#F6EFE2","layout":"none","children":[]},
        {"type":"rectangle","id":"r","name":"Loose","x":900,"y":0,"width":10,"height":10,"fill":"#ff0000"}
    ]}"##;

    #[test]
    fn a_frame_with_nothing_to_see_has_no_picture() {
        let clear = r#"{"version":"2.8","children":[
            {"type":"frame","id":"a","name":"Clear","x":0,"y":0,"width":250,"height":520,"layout":"none","children":[]}]}"#;
        let look = |text: &str| look_at(|| Document::open_pen("Clear", text), SMALL).expect("read");
        assert_eq!(look(clear).frames[0].2.width(), 0);
        // With something in it, it lies on its page.
        let dot = r##""children":[{"type":"rectangle","id":"r","x":0,"y":0,"width":9,"height":9,"fill":"#000000"}]"##;
        let drawn = look(&clear.replace(r#""children":[]"#, dot));
        let last = drawn.frames[0].2.as_slice().last().copied().expect("pixel");
        assert_eq!((last.r, last.g, last.b, last.a), (245, 245, 245, 255));
        assert!(look(KOPI).frames[0].2.width() > 0);
    }

    #[test]
    fn only_the_latest_look_of_a_file_is_kept() {
        let mut looks = Looks::default();
        let looked = || Look {
            missing: false,
            frames: Vec::new(),
            count: 0,
            words: Vec::new(),
        };
        let saved = |time: &str| ("a.fig".to_owned(), time.to_owned());
        for time in ["1", "2", "3"] {
            looks.asked.insert((saved(time), true));
            looks.keep(saved(time), looked());
        }
        assert_eq!(looks.known.keys().collect::<Vec<_>>(), [&saved("3")]);
        assert_eq!(looks.asked, HashSet::from([(saved("3"), true)]));
    }

    #[test]
    fn a_file_shows_its_frames_from_the_left_and_knows_its_layers() {
        let read = look_at(|| Document::open_pen("kopi.pen", KOPI), LARGE).expect("a page");
        assert_eq!(read.count, 2);
        assert_eq!(read.frames.len(), 2);
        let (width, height, pixels) = &read.frames[0];
        assert_eq!((*width, *height), (250.0, 520.0));
        // The cream of Home comes first, though Detail is the first in the file.
        assert_eq!(&pixels.as_bytes()[..3], [0xF6, 0xEF, 0xE2]);
        assert_eq!(pixels.height(), 1040);
        let [word] = &read.words[..] else {
            panic!("{:?}", read.words)
        };
        assert_eq!((word.text.as_str(), word.frame), ("Palm sugar latte", 1));
        assert!(
            word.place.width > 0.4,
            "as wide as it is drawn: {:?}",
            word.place
        );
        assert!((word.place.x - 0.1).abs() < 0.001 && (word.place.y - 0.1).abs() < 0.001);
    }

    #[test]
    fn a_file_that_is_gone_is_missing() {
        assert!(read("/nowhere/Menu lama.fig", SMALL).missing);
    }
}
