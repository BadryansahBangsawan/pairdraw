//! Comments (`src/app/comments/`, `src/components/comments/`): the list in the sidebar, the pins
//! and strokes over the canvas, the card with its composer, and what each action writes. Threads
//! live on the document, and as in the reference app no comment change made here is an undo step
//! (an agent's answer with the `notes` tool is one).

use std::cell::RefCell;
use std::hash::{BuildHasher as _, Hasher as _};
use std::rc::Rc;

use app_collab_extras::comments::format::{
    CommentEdit, FormatKeyEvent, comment_format_for_key, comment_preview, continue_list,
    format_comment,
};
use app_collab_extras::comments::region::{
    StrokeBox, live_stroke_box, region_stroke_box, stroke_to_comment,
};
use chrono::Utc;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::comments::NewCommentThread;
use scene_graph::scene::extra::edit_comment_thread;
use scene_graph::types::{Color, JsString};
use serde_json::Value;
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, StyledText, VecModel};

use super::context_menu::{ListPlace, MenuAction, MenuEntry};
use super::dates::relative_time;
use super::language::{fill, native, tr_count};
use super::panels::sync_rows;
use super::u4::{js_str, now_iso, read_bool, read_f64, read_str, s_of, slint_color};
use super::{Shell, ToastTone, locale, text_or};
use crate::{
    App, CommentAgentData, CommentBlockData, CommentEditData, CommentLabels, CommentPartData,
    CommentPersonData, CommentPinData, CommentReplyData, CommentStrokeData, CommentThreadRowData,
    MainWindow, PointerKind, U4,
};

/// How far a press must travel, in screen pixels, before it draws a region.
const DRAG_THRESHOLD: f64 = 4.0;
/// Screen pixels between the points kept while drawing.
const SAMPLE_DISTANCE: f64 = 1.5;
/// How far a press moves before it drags the pin instead of clicking it.
const PIN_DRAG_THRESHOLD: f64 = 3.0;
/// The avatars a row stacks before "+N".
const STACKED: usize = 3;

// `src/app/collab/guest-name.ts`
const GUEST_COLORS: &[&str] = &[
    "Amber", "Azure", "Coral", "Cobalt", "Copper", "Crimson", "Indigo", "Ivory", "Jade", "Lilac",
    "Olive", "Ruby", "Saffron", "Scarlet", "Teal", "Violet",
];

const GUEST_ANIMALS: &[&str] = &[
    "Badger", "Crane", "Dolphin", "Falcon", "Fox", "Gecko", "Heron", "Ibis", "Koala", "Lynx",
    "Marten", "Otter", "Panda", "Puffin", "Raven", "Wombat",
];

const fn rgb(r: f64, g: f64, b: f64) -> Color {
    Color { r, g, b, a: 1.0 }
}

// `src/constants.ts` `PEER_COLORS`
const PEER_COLORS: &[Color] = &[
    rgb(0.96, 0.26, 0.21),
    rgb(0.13, 0.59, 0.95),
    rgb(0.30, 0.69, 0.31),
    rgb(1.00, 0.76, 0.03),
    rgb(0.61, 0.15, 0.69),
    rgb(1.00, 0.34, 0.13),
    rgb(0.00, 0.74, 0.83),
];

/// A comment being written: its page, its place on the canvas, the layer it is about when that was
/// said (else the one at the place) and the area drawn for it.
struct Draft {
    page: String,
    at: (f64, f64),
    layer: Option<JsString>,
    region: Option<Value>,
}

/// A press of the Comment tool on the canvas, which becomes a pin or a region.
struct Stroke {
    points: Vec<(f64, f64)>,
    start_screen: (f64, f64),
}

struct PinDrag {
    id: String,
    start: (f64, f64),
    origin: (f64, f64),
    at: (f64, f64),
    moved: bool,
}

pub(super) struct CommentsState {
    query: String,
    active: Option<String>,
    draft: Option<Draft>,
    stroke: Option<Stroke>,
    drag: Option<PinDrag>,
    /// The comment the confirmation dialog asks about.
    deleting: Option<String>,
    /// The tab the state above belongs to.
    document: String,
    /// The view the pins were last placed in: its pan, zoom and canvas corner.
    view: [f64; 5],
    draft_focus: i32,
    reply_focus: i32,
    author: String,
    color: Color,
    /// Which notes the list shows: `open`, `agents` or `done`; empty for the first.
    tab: String,
    /// The agent the next note or answer is for; empty for nobody.
    agent: String,
}

/// The agents a note can be for, by the brand the interface knows them by.
const AGENTS: [(&str, &str); 5] = [
    ("claude", "Claude Code"),
    ("codex", "Codex"),
    ("gemini", "Gemini"),
    ("cursor", "Cursor"),
    ("omp", "omp"),
];

/// The brand of whoever wrote, when it is an agent: they sign with their own name, as `Claude Code`.
fn agent_of(author: &str) -> &'static str {
    let author = author.to_lowercase();
    let first = author
        .split([' ', '-', '_', '/'])
        .next()
        .unwrap_or_default();
    AGENTS
        .iter()
        .find(|(id, _)| *id == first)
        .map_or("", |(id, _)| id)
}

fn agent_name(id: &str) -> &'static str {
    AGENTS
        .iter()
        .find(|(known, _)| *known == id)
        .map_or("", |(_, name)| name)
}

impl CommentsState {
    /// The user's name, which comments and new sticky notes are signed with.
    pub(super) fn author(&self) -> &str {
        &self.author
    }
}

impl Default for CommentsState {
    fn default() -> Self {
        let (first, second) = (random_u64() as usize, random_u64() as usize);
        Self {
            query: String::new(),
            active: None,
            draft: None,
            stroke: None,
            drag: None,
            deleting: None,
            document: String::new(),
            view: [0.0; 5],
            draft_focus: 0,
            reply_focus: 0,
            author: format!(
                "{} {}",
                GUEST_COLORS[first % GUEST_COLORS.len()],
                GUEST_ANIMALS[second % GUEST_ANIMALS.len()]
            ),
            color: PEER_COLORS[first.wrapping_add(second) % PEER_COLORS.len()].clone(),
            tab: String::new(),
            agent: String::new(),
        }
    }
}

/// What an entry of a comment menu or of the list's filter menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentAction {
    GoTo(String),
    Resolve(String, bool),
    CopyText(String),
    Delete(String),
    Hide,
    Sort(&'static str),
    /// Turns a filter of the list on or off (a key of the `comments` preferences).
    Toggle(&'static str),
}

/// Where a comment's menu opens, which decides its entries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuOf {
    Row,
    Card,
    Pin,
}

fn random_u64() -> u64 {
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// `newCommentId`: `c_` or `r_` and 16 random hex digits, so comments made in two copies of a file
/// never share an id.
fn new_id(prefix: char) -> String {
    format!("{prefix}_{:016x}", random_u64())
}

/// `initials(name)`.
fn initials(name: &str) -> String {
    let letters: String = name
        .split(' ')
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() {
        "?".to_owned()
    } else {
        letters
    }
}

/// `readableForeground`: black or white, whichever contrasts more.
fn readable(color: &Color) -> slint::Color {
    let linear = |c: f64| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let light = 0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b);
    let on_black = (light + 0.05) / 0.05;
    let on_white = 1.05 / (light + 0.05);
    if on_black >= on_white {
        slint::Color::from_rgb_u8(0, 0, 0)
    } else {
        slint::Color::from_rgb_u8(255, 255, 255)
    }
}

/// A resolved pin's avatar, without its colour (CSS `grayscale`).
fn faded(person: CommentPersonData, color: &Color) -> CommentPersonData {
    let gray = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    CommentPersonData {
        color: slint_color(&rgb(gray, gray, gray)),
        ..person
    }
}

fn color_of(value: Option<&JsValue>) -> Option<Color> {
    let JsValue::Object(color) = value? else {
        return None;
    };
    Some(Color {
        r: read_f64(color, "r")?,
        g: read_f64(color, "g")?,
        b: read_f64(color, "b")?,
        a: read_f64(color, "a").unwrap_or(1.0),
    })
}

fn color_value(color: &Color) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in [
        ("r", color.r),
        ("g", color.g),
        ("b", color.b),
        ("a", color.a),
    ] {
        out.insert(key, JsValue::Number(value));
    }
    JsValue::Object(out)
}

fn string_value(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

struct Reply {
    id: String,
    author: String,
    color: Color,
    text: String,
    created: String,
}

/// A thread as the interface reads it.
struct Thread {
    id: String,
    page: String,
    page_name: String,
    node: Option<JsString>,
    node_name: String,
    at: (f64, f64),
    offset: (Option<f64>, Option<f64>),
    region: Option<Value>,
    author: String,
    color: Color,
    text: String,
    created: String,
    resolved: bool,
    deleted: bool,
    /// The agent the note is for (`agent`, a brand's id); empty for none.
    agent: String,
    /// Without the deleted ones.
    replies: Vec<Reply>,
}

impl Thread {
    fn read(value: &JsValue) -> Option<Self> {
        let JsValue::Object(thread) = value else {
            return None;
        };
        let text = |object: &JsObject, key: &str| read_str(object, key).unwrap_or_default();
        let color = |object: &JsObject| {
            color_of(object.get("authorColor")).unwrap_or(rgb(0.96, 0.26, 0.21))
        };
        let replies = match thread.get("replies") {
            Some(JsValue::Array(replies)) => replies
                .iter()
                .filter_map(|reply| match reply {
                    JsValue::Object(reply) if !read_bool(reply, "deleted") => Some(Reply {
                        id: text(reply, "id"),
                        author: text(reply, "author"),
                        color: color(reply),
                        text: text(reply, "text"),
                        created: text(reply, "createdAt"),
                    }),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        Some(Self {
            id: read_str(thread, "id")?,
            page: text(thread, "pageId"),
            page_name: text(thread, "pageName"),
            node: read_str(thread, "nodeId").map(|id| js_str(&id)),
            node_name: text(thread, "nodeName"),
            at: (
                read_f64(thread, "x").unwrap_or(0.0),
                read_f64(thread, "y").unwrap_or(0.0),
            ),
            offset: (read_f64(thread, "offsetX"), read_f64(thread, "offsetY")),
            region: thread
                .get("region")
                .filter(|region| matches!(region, JsValue::Object(_)))
                .map(app_collab_extras::from_js),
            author: text(thread, "author"),
            color: color(thread),
            text: text(thread, "text"),
            created: text(thread, "createdAt"),
            resolved: read_bool(thread, "resolved"),
            deleted: read_bool(thread, "deleted"),
            agent: text(thread, "agent"),
            replies,
        })
    }

    /// `takesPartInThread`.
    fn has_part_of(&self, author: &str) -> bool {
        self.author == author || self.replies.iter().any(|reply| reply.author == author)
    }

    /// The agent it is for, or else the last one that wrote in it.
    fn agent(&self) -> &str {
        if !self.agent.is_empty() {
            return &self.agent;
        }
        self.replies
            .iter()
            .rev()
            .map(|reply| agent_of(&reply.author))
            .chain([agent_of(&self.author)])
            .find(|agent| !agent.is_empty())
            .unwrap_or_default()
    }

    /// When an agent answered, if nobody wrote after it.
    fn answered(&self) -> Option<&Reply> {
        self.replies
            .last()
            .filter(|reply| !agent_of(&reply.author).is_empty())
    }

    fn matches(&self, query: &str) -> bool {
        [&self.text, &self.author, &self.node_name, &self.page_name]
            .into_iter()
            .chain(
                self.replies
                    .iter()
                    .flat_map(|reply| [&reply.text, &reply.author]),
            )
            .any(|word| word.to_lowercase().contains(query))
    }

    fn position(&self, graph: &mut Graph) -> (f64, f64) {
        graph.comment_position(self.node.as_ref(), self.at, self.offset)
    }
}

fn view_of(app: &App) -> [f64; 5] {
    let (view, canvas) = (&app.viewport, app.active_canvas());
    [view.pan_x, view.pan_y, view.zoom, canvas.x, canvas.y]
}

/// Who a note is for, beside what the note already holds; other readers of the file leave it as it is.
fn set_agent(thread: &mut JsObject, agent: &str) {
    if agent.is_empty() {
        thread.remove("agent");
    } else {
        thread.insert("agent", string_value(agent));
    }
}

/// The document's threads as stored.
fn stored(graph: &Graph) -> Vec<JsValue> {
    match graph.read_comments() {
        JsValue::Array(threads) => threads,
        _ => Vec::new(),
    }
}

fn threads_of(graph: &Graph) -> Vec<Thread> {
    stored(graph).iter().filter_map(Thread::read).collect()
}

/// Whether anybody left a note in the document.
pub(super) fn has_notes(graph: &Graph) -> bool {
    !stored(graph).is_empty()
}

/// The notes that say `query`: id, first line and whether they are done, the open ones first.
pub(super) fn notes_matching(
    graph: &Graph,
    query: &str,
    limit: usize,
) -> Vec<(String, String, bool)> {
    let mut found: Vec<Thread> = threads_of(graph)
        .into_iter()
        .filter(|thread| !thread.deleted && thread.matches(query))
        .collect();
    found.sort_by_key(|thread| thread.resolved);
    found
        .into_iter()
        .take(limit)
        .map(|thread| {
            let line = thread.text.lines().next().unwrap_or_default().to_owned();
            (thread.id, line, thread.resolved)
        })
        .collect()
}

/// The list's search, filters and order (`listCommentThreads`).
struct Filters {
    query: String,
    show_resolved: bool,
    only_page: bool,
    only_mine: bool,
    newest: bool,
    tab: String,
}

impl Filters {
    /// Whether something besides hiding resolved threads narrows the list.
    fn narrow(&self) -> bool {
        !self.query.is_empty() || self.only_mine || self.only_page
    }

    fn list<'t>(&self, threads: &'t [Thread], page: &str, author: &str) -> Vec<&'t Thread> {
        let author = author.trim();
        let mut listed: Vec<&Thread> = threads
            .iter()
            .filter(|thread| {
                !thread.deleted
                    && match self.tab.as_str() {
                        "done" => thread.resolved,
                        "agents" => !thread.resolved && !thread.agent().is_empty(),
                        _ => self.show_resolved || !thread.resolved,
                    }
                    && (!self.only_page || thread.page == page)
                    && (!self.only_mine || (!author.is_empty() && thread.has_part_of(author)))
                    && (self.query.is_empty() || thread.matches(&self.query))
            })
            .collect();
        listed.sort_by(|a, b| {
            let order = a.created.cmp(&b.created);
            if self.newest { order.reverse() } else { order }
        });
        listed
    }
}

/// The byte offset of a UTF-16 one.
fn bytes_at(text: &str, units: f64) -> i32 {
    let mut left = units.max(0.0) as usize;
    let mut bytes = 0;
    for ch in text.chars() {
        if left < ch.len_utf16() {
            break;
        }
        left -= ch.len_utf16();
        bytes += ch.len_utf8();
    }
    i32::try_from(bytes).unwrap_or(i32::MAX)
}

/// The UTF-16 offset of a byte one.
fn units_at(text: &str, bytes: i32) -> f64 {
    let bytes = usize::try_from(bytes).unwrap_or(0);
    text.char_indices()
        .take_while(|(at, _)| *at < bytes)
        .map(|(_, ch)| ch.len_utf16())
        .sum::<usize>() as f64
}

/// A key of the composer (`CommentComposer.vue`): Shift+Enter goes on with a list, and the
/// formatting shortcuts wrap what is selected in Markdown.
fn composer_key(
    text: &str,
    cursor: i32,
    anchor: i32,
    code: &str,
    (shift, alt, command): (bool, bool, bool),
) -> CommentEditData {
    let (from, to) = (cursor.min(anchor), cursor.max(anchor));
    let edit = CommentEdit {
        value: text.to_owned(),
        start: units_at(text, from),
        end: units_at(text, to),
    };
    let next = if code == "Enter" {
        if shift {
            continue_list(&edit)
        } else {
            return broken_line(text, from, to);
        }
    } else {
        comment_format_for_key(&FormatKeyEvent {
            code,
            shift_key: shift,
            alt_key: alt,
            mod_key: command,
        })
        .map(|format| format_comment(&edit, format))
    };
    next.map_or_else(CommentEditData::default, |next| CommentEditData {
        handled: true,
        anchor: bytes_at(&next.value, next.start),
        cursor: bytes_at(&next.value, next.end),
        value: next.value.into(),
    })
}

/// Enter with a modifier: the selection gives way to a new line, as in a browser's text area.
fn broken_line(text: &str, from: i32, to: i32) -> CommentEditData {
    let at = |byte: i32| usize::try_from(byte).unwrap_or_default();
    let (Some(before), Some(after)) = (text.get(..at(from)), text.get(at(to)..)) else {
        return CommentEditData::default();
    };
    CommentEditData {
        handled: true,
        anchor: from + 1,
        cursor: from + 1,
        value: format!("{before}\n{after}").into(),
    }
}

/// A message as it reads: its Markdown, or the text itself where this app has no way to draw it.
fn styled(text: &str) -> StyledText {
    StyledText::from_markdown(text).unwrap_or_else(|_| StyledText::from_plain_text(text))
}

fn part_row(part: super::comment_blocks::Part) -> CommentPartData {
    use super::comment_blocks::Kind;
    let number = |value: usize| i32::try_from(value.min(4)).unwrap_or_default();
    let (kind, level, done) = match part.kind {
        Kind::Words => (0, 0, false),
        Kind::Heading(level) => (1, i32::from(level), false),
        Kind::Code => (2, 0, false),
        Kind::Row { head } => (3, i32::from(head), false),
        Kind::Task(done) => (4, 0, done),
        Kind::Rule => (5, 0, false),
    };
    // A heading is bold, unless its own marks would be read with these.
    let words = if kind == 1 && !part.text.contains(['*', '_']) {
        styled(&format!("**{}**", part.text))
    } else if kind == 2 {
        StyledText::default()
    } else {
        styled(&part.text)
    };
    let cells: Vec<StyledText> = part.cells.iter().map(|cell| styled(cell)).collect();
    CommentPartData {
        kind,
        level,
        done,
        quote: number(part.quote),
        indent: number(part.indent),
        marker: part.marker.into(),
        code: if kind == 2 {
            part.text.into()
        } else {
            SharedString::new()
        },
        styled: words,
        cells: ModelRc::new(VecModel::from(cells)),
    }
}

/// Whether Markdown may read a line as the start of a list, a quote, a heading and the like.
fn starts_block(line: &str) -> bool {
    let text = line.trim_start();
    let numbered = text.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with("    ")
        || line.starts_with('\t')
        || text.starts_with(['>', '-', '+', '=', '#', '|', '<'])
        || text.starts_with("* ")
        || text.starts_with("```")
        || text.starts_with("~~~")
        || (numbered.len() < text.len() && numbered.starts_with(['.', ')']))
}

/// The paragraphs of a message. One of plain words is a text of its own, which sets its line
/// height; the others have it from their font (`InstrumentSansComment-Variable.ttf`).
fn blocks(text: &str) -> ModelRc<CommentBlockData> {
    let one = |text: &str| CommentBlockData {
        plain: false,
        text: SharedString::new(),
        styled: styled(text),
        parts: ModelRc::default(),
    };
    if let Some(parts) = super::comment_blocks::parts(text) {
        let parts: Vec<CommentPartData> = parts.into_iter().map(part_row).collect();
        return ModelRc::new(VecModel::from(vec![CommentBlockData {
            parts: ModelRc::new(VecModel::from(parts)),
            ..CommentBlockData::default()
        }]));
    }
    let mut paragraphs: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines() {
        match paragraphs.last_mut() {
            Some(last) if !line.trim().is_empty() => last.push(line),
            Some(last) if !last.is_empty() => paragraphs.push(Vec::new()),
            _ => {}
        }
    }
    paragraphs.retain(|lines| !lines.is_empty());
    let paragraphs: Vec<String> = paragraphs.iter().map(|lines| lines.join("\n")).collect();
    // A list or a fence may span blank lines, so such a message stays whole.
    let rows = if text.lines().any(starts_block) {
        vec![one(text)]
    } else {
        paragraphs
            .iter()
            .map(|paragraph| {
                if paragraph.contains(['*', '_', '~', '`', '[', '<', '&', '\\', '|']) {
                    return one(paragraph);
                }
                CommentBlockData {
                    plain: true,
                    text: paragraph.as_str().into(),
                    styled: StyledText::default(),
                    parts: ModelRc::default(),
                }
            })
            .collect()
    };
    ModelRc::new(VecModel::from(rows))
}

pub(super) fn apply_labels(window: &MainWindow) {
    let label = |key: &str, fallback: &str| SharedString::from(text_or("comments", key, fallback));
    window.global::<U4>().set_comment_labels(CommentLabels {
        comment: label("comment", "Comment"),
        comments: label("comments", "Comments"),
        add: label("addComment", "Add a comment"),
        reply: label("reply", "Reply"),
        send: label("send", "Send"),
        resolve: label("resolve", "Resolve"),
        reopen: label("reopen", "Reopen"),
        delete: label("delete", "Delete"),
        delete_heading: label("deleteComment", "Delete comment?"),
        delete_description: label(
            "deleteCommentDescription",
            "This removes the comment and all of its replies for everyone.",
        ),
        delete_reply: label("deleteReply", "Delete reply"),
        more: label("moreActions", "More actions"),
        search: label("searchComments", "Search comments"),
        filter: label("filterAndSort", "Filter and sort"),
        close: text_or("common", "close", "Close").into(),
        cancel: text_or("common", "cancel", "Cancel").into(),
        notes: native("notes").into(),
        tab_open: native("notesTabOpen").into(),
        tab_agents: native("notesTabAgents").into(),
        tab_done: native("notesTabDone").into(),
        show_pins: native("notesShow").into(),
        hide_pins: native("notesHide").into(),
        you: native("noteYou").into(),
        choose_agent: native("noteChooseAgent").into(),
        nobody: native("noteNobody").into(),
    });
}

impl Shell {
    pub fn set_comment_author_for_shot(&self, name: &str) {
        let mut state = self.comments.borrow_mut();
        state.author = name.to_owned();
        state.color = PEER_COLORS[5].clone();
    }

    fn comment_filters(&self) -> Filters {
        let workspace = self.workspace.borrow();
        let on = |key: &str| {
            workspace
                .preference(&["comments", key])
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        Filters {
            query: self.comments.borrow().query.trim().to_lowercase(),
            tab: self.comments.borrow().tab.clone(),
            show_resolved: on("showResolved"),
            only_page: on("onlyPage"),
            only_mine: on("onlyMine"),
            newest: workspace
                .preference(&["comments", "sort"])
                .and_then(Value::as_str)
                != Some("oldest"),
        }
    }

    pub(super) fn comments_on_canvas(&self) -> bool {
        self.workspace
            .borrow()
            .preference(&["comments", "showOnCanvas"])
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    fn commenting(&self) -> bool {
        self.app()
            .and_then(|app| Some(app.try_borrow().ok()?.editor.view.active_tool == "COMMENT"))
            .unwrap_or(false)
    }

    /// Keeps the pins on their spots while the view or a layer under one moves.
    pub(super) fn follow_comments(&self) {
        let moved = self.app().is_some_and(|app| {
            app.try_borrow().is_ok_and(|app| {
                app.input.drag.is_some() || view_of(&app) != self.comments.borrow().view
            })
        });
        let shown = || {
            self.window().is_some_and(|window| {
                let u4 = window.global::<U4>();
                u4.get_comment_draft_open()
                    || u4.get_comment_pins().row_count() + u4.get_comment_threads().row_count() > 0
            })
        };
        if moved && shown() {
            self.refresh_comments();
        }
    }

    /// Fills the list, the pins and the card from the document.
    pub(super) fn refresh_comments(&self) {
        let Some(window) = self.window() else { return };
        let u4 = window.global::<U4>();
        let Some(app) = self.app() else {
            u4.set_comment_mode(false);
            u4.set_comment_draft_open(false);
            u4.set_comment_card_open(false);
            u4.set_comment_pins(ModelRc::default());
            u4.set_comment_strokes(ModelRc::default());
            return;
        };
        let Ok(mut app) = app.try_borrow_mut() else {
            return;
        };
        let app = &mut *app;
        let filters = self.comment_filters();
        let commenting = app.editor.view.active_tool == "COMMENT";
        let shown_on_canvas = commenting || self.comments_on_canvas();
        let someone = text_or("comments", "someone", "Someone");
        let now = Utc::now();
        let page = s_of(&app.editor.state.current_page_id);
        // Pins and cards sit in the canvas area, over the active pane's canvas.
        let canvas = app.active_canvas();
        let mut viewport = app.viewport;
        viewport.pan(canvas.x, canvas.y);
        let one_pane = app.visible_pane_count() == 1;

        let mut state = self.comments.borrow_mut();
        let state = &mut *state;
        state.view = view_of(app);
        let document = self.workspace.borrow().registry.active_tab_id().to_owned();
        if state.document != document {
            // Nothing from the last document stays open or half-written.
            state.document = document;
            state.active = None;
            state.draft = None;
            state.stroke = None;
            state.drag = None;
            state.deleting = None;
        }
        if !commenting {
            // Picking another tool drops a comment that was never sent.
            state.draft = None;
            state.stroke = None;
        }

        let threads = threads_of(app.document.graph());
        let mut numbered: Vec<&Thread> = threads.iter().collect();
        numbered.sort_by(|a, b| a.created.cmp(&b.created));
        let state_author = state.author.clone();
        let number_of = |id: &str| {
            numbered
                .iter()
                .position(|other| other.id == id)
                .map_or(0, |at| at + 1)
        };
        let person = |name: &str, color: &Color| {
            let name = if name.is_empty() { &someone } else { name };
            CommentPersonData {
                name: name.into(),
                initials: initials(name).into(),
                color: slint_color(color),
                ink: readable(color),
                agent: agent_of(name).into(),
                me: name == state_author,
            }
        };

        let rows: Vec<CommentThreadRowData> = filters
            .list(&threads, &page, &state.author)
            .into_iter()
            .map(|thread| {
                let mut people: Vec<(&str, &Color)> = Vec::new();
                for (author, color) in std::iter::once((thread.author.as_str(), &thread.color))
                    .chain(thread.replies.iter().map(|r| (r.author.as_str(), &r.color)))
                {
                    if !people.iter().any(|(name, _)| *name == author) {
                        people.push((author, color));
                    }
                }
                let page_name = app
                    .document
                    .graph()
                    .node(&js_str(&thread.page))
                    .and_then(|node| node.name.value())
                    .map_or_else(|| thread.page_name.clone(), JsString::spelled);
                let number = number_of(&thread.id);
                let status = match thread.answered() {
                    Some(reply) => fill(
                        native("noteAnswered"),
                        &[("time", &relative_time(&reply.created, now, &locale()))],
                    ),
                    None if !thread.agent.is_empty() => fill(
                        native("noteForName"),
                        &[("name", agent_name(&thread.agent))],
                    ),
                    None => {
                        let name = if thread.author == state_author {
                            native("noteYou")
                        } else if thread.author.is_empty() {
                            &someone
                        } else {
                            &thread.author
                        };
                        format!("{name}, {}", relative_time(&thread.created, now, &locale()))
                    }
                };
                let replies = thread.replies.len();
                CommentThreadRowData {
                    id: thread.id.as_str().into(),
                    author: person(&thread.author, &thread.color),
                    more_people: people.len().saturating_sub(STACKED) as i32,
                    people: ModelRc::new(VecModel::from(
                        people
                            .iter()
                            .take(STACKED)
                            .map(|(name, color)| person(name, color))
                            .collect::<Vec<_>>(),
                    )),
                    place: format!("#{number} · {page_name}").into(),
                    preview: comment_preview(&thread.text).into(),
                    time_label: relative_time(&thread.created, now, &locale()).into(),
                    reply_count: replies as i32,
                    replies: if replies == 0 {
                        SharedString::new()
                    } else {
                        text_or("comments", "replyCount", "Replies: {count}")
                            .replace("{count}", &replies.to_string())
                            .into()
                    },
                    resolved: thread.resolved,
                    active: state.active.as_deref() == Some(thread.id.as_str()),
                    number: number.to_string().into(),
                    agent: thread.agent().into(),
                    status: status.into(),
                }
            })
            .collect();

        let stroke_row = |stroke: StrokeBox| CommentStrokeData {
            x: (stroke.left + viewport.pan_x) as f32,
            y: (stroke.top + viewport.pan_y) as f32,
            width: stroke.width as f32,
            height: stroke.height as f32,
            commands: stroke.d.into(),
            stroke: stroke.stroke as f32,
        };
        let mut pins = Vec::new();
        let mut strokes = Vec::new();
        let mut card = None;
        for thread in threads.iter().filter(|thread| {
            shown_on_canvas
                && !thread.deleted
                && thread.page == page
                && (filters.show_resolved || !thread.resolved)
        }) {
            let dragged = state
                .drag
                .as_ref()
                .filter(|drag| drag.moved && drag.id == thread.id)
                .map(|drag| drag.at);
            let at = dragged.unwrap_or_else(|| thread.position(app.document.graph_mut()));
            let (x, y) = viewport.canvas_to_screen(at.0, at.1);
            if !one_pane && !canvas.contains(x, y) {
                continue;
            }
            if let Some(region) = &thread.region
                && let Some(stroke) = region_stroke_box(region, at, viewport.zoom)
            {
                strokes.push(stroke_row(stroke));
            }
            let active = state.active.as_deref() == Some(thread.id.as_str());
            let mut author = person(&thread.author, &thread.color);
            if thread.resolved {
                author = faded(author, &thread.color);
            }
            pins.push(CommentPinData {
                id: thread.id.as_str().into(),
                number: number_of(&thread.id).to_string().into(),
                label: format!("{}: {}", author.name, thread.text).into(),
                author,
                preview: comment_preview(&thread.text).into(),
                time_label: relative_time(&thread.created, now, &locale()).into(),
                x: x as f32,
                y: y as f32,
                resolved: thread.resolved,
                active,
                dragging: dragged.is_some(),
            });
            if active {
                card = Some((thread, x, y));
            }
        }

        let draft = state.draft.as_ref().filter(|draft| draft.page == page);
        if let Some(draft) = draft {
            let (x, y) = viewport.canvas_to_screen(draft.at.0, draft.at.1);
            u4.set_comment_draft_x(x as f32);
            u4.set_comment_draft_y(y as f32);
            u4.set_comment_focus_draft_seq(state.draft_focus);
            if let Some(region) = &draft.region
                && let Some(stroke) = region_stroke_box(region, draft.at, viewport.zoom)
            {
                strokes.push(stroke_row(stroke));
            }
        }
        if let Some(stroke) = state
            .stroke
            .as_ref()
            .filter(|stroke| stroke.points.len() > 1)
            && let Some(stroke) = live_stroke_box(&stroke.points, viewport.zoom)
        {
            strokes.push(stroke_row(stroke));
        }

        u4.set_comment_mode(commenting);
        u4.set_comments_query(state.query.as_str().into());
        u4.set_comments_filtered(filters.narrow());
        let open = threads
            .iter()
            .filter(|thread| !thread.deleted && !thread.resolved)
            .count();
        u4.set_comments_count(
            tr_count("native", "notesOpen", open, "{count} open", "{count} open").into(),
        );
        u4.set_comments_tab(
            if filters.tab.is_empty() {
                "open"
            } else {
                &filters.tab
            }
            .into(),
        );
        u4.set_comments_shown(self.comments_on_canvas());
        let agents = std::iter::once(CommentAgentData {
            id: SharedString::new(),
            name: native("noteNobody").into(),
        })
        .chain(AGENTS.iter().map(|(id, name)| CommentAgentData {
            id: (*id).into(),
            name: (*name).into(),
        }))
        .collect();
        sync_rows(u4.get_comment_agents(), agents, |m| {
            u4.set_comment_agents(m)
        });
        u4.set_comment_agent(state.agent.as_str().into());
        u4.set_comment_agent_name(agent_name(&state.agent).into());
        let empty = if !rows.is_empty() {
            String::new()
        } else if filters.narrow() {
            text_or("comments", "noMatches", "No comments match.")
        } else if filters.tab == "agents" {
            native("notesNoneForAgents").to_owned()
        } else if filters.tab == "done" {
            native("notesNoneDone").to_owned()
        } else if threads
            .iter()
            .any(|thread| !thread.deleted && thread.resolved)
        {
            text_or(
                "comments",
                "allResolved",
                "All comments are resolved. Show resolved comments to read them.",
            )
        } else {
            text_or(
                "comments",
                "empty",
                "No comments yet. Click the canvas to leave one.",
            )
        };
        u4.set_comments_empty_label(empty.into());
        sync_rows(u4.get_comment_threads(), rows, |m| {
            u4.set_comment_threads(m)
        });
        sync_rows(u4.get_comment_pins(), pins, |m| u4.set_comment_pins(m));
        sync_rows(u4.get_comment_strokes(), strokes, |m| {
            u4.set_comment_strokes(m);
        });
        let drafting = draft.is_some();
        u4.set_comment_draft_open(drafting);
        if let Some((thread, x, y)) = card.filter(|_| !drafting) {
            let author = person(&thread.author, &thread.color);
            u4.set_comment_card_id(thread.id.as_str().into());
            u4.set_comment_card_author(author.name.clone());
            u4.set_comment_card_person(author);
            u4.set_comment_card_place(thread.node_name.as_str().into());
            u4.set_comment_card_text(thread.text.as_str().into());
            u4.set_comment_card_blocks(blocks(&thread.text));
            u4.set_comment_card_time(relative_time(&thread.created, now, &locale()).into());
            u4.set_comment_card_resolved(thread.resolved);
            u4.set_comment_card_x(x as f32);
            u4.set_comment_card_y(y as f32);
            let replies = thread
                .replies
                .iter()
                .map(|reply| CommentReplyData {
                    id: reply.id.as_str().into(),
                    author: person(&reply.author, &reply.color),
                    text: reply.text.as_str().into(),
                    blocks: blocks(&reply.text),
                    time_label: relative_time(&reply.created, now, &locale()).into(),
                })
                .collect();
            sync_rows(u4.get_comment_card_replies(), replies, |m| {
                u4.set_comment_card_replies(m);
            });
            u4.set_comment_focus_reply_seq(state.reply_focus);
            u4.set_comment_card_open(true);
        } else {
            u4.set_comment_card_open(false);
        }
        u4.set_comment_delete_open(state.deleting.is_some());
    }

    // -- the open card ------------------------------------------------------------------------------

    fn choose_note_tab(&mut self, tab: &str) {
        tab.clone_into(&mut self.comments.borrow_mut().tab);
        self.refresh_comments();
    }

    /// The agent the next note is for. An open note is for it from now on.
    fn choose_note_agent(&mut self, agent: &str) {
        let active = {
            let mut state = self.comments.borrow_mut();
            agent.clone_into(&mut state.agent);
            state.active.clone()
        };
        match active {
            Some(id) => self.update_comment(&id, |thread| set_agent(thread, agent)),
            None => self.refresh_comments(),
        }
    }

    /// Shows a thread's card; the reply box starts empty and takes the keys.
    fn open_comment(&mut self, id: &str) {
        let agent = self
            .with_app(|app| {
                threads_of(app.document.graph())
                    .into_iter()
                    .find(|thread| thread.id == id)
                    .map(|thread| thread.agent().to_owned())
            })
            .flatten()
            .unwrap_or_default();
        let other = {
            let mut state = self.comments.borrow_mut();
            state.draft = None;
            state.reply_focus += 1;
            // The answer goes to whom the note is for.
            state.agent = agent;
            state.active.replace(id.to_owned()).as_deref() != Some(id)
        };
        if other && let Some(window) = self.window() {
            window
                .global::<U4>()
                .set_comment_reply_text(SharedString::new());
        }
        self.refresh_comments();
    }

    /// Closes an unsent comment or an open thread; false when neither was open.
    pub(super) fn close_comment(&mut self) -> bool {
        let open = {
            let mut state = self.comments.borrow_mut();
            let draft = state.draft.take().is_some();
            state.active.take().is_some() || draft
        };
        if open {
            self.refresh_comments();
            self.focus_canvas();
        }
        open
    }

    /// `toggleThread`: a click on a pin opens its card or closes it.
    fn toggle_comment(&mut self, id: &str) {
        if self.comments.borrow().active.as_deref() == Some(id) {
            self.close_comment();
        } else {
            self.open_comment(id);
        }
    }

    /// `focusThread`: the thread's page, centred on its pin, with its card open.
    pub(super) fn focus_comment(&mut self, id: &str) {
        let Some(app) = self.app() else { return };
        let turned = {
            let mut borrowed = app.borrow_mut();
            let app = &mut *borrowed;
            let Some(thread) = threads_of(app.document.graph())
                .into_iter()
                .find(|thread| thread.id == id && !thread.deleted)
            else {
                return;
            };
            let page = js_str(&thread.page);
            let elsewhere = app.editor.state.current_page_id != page
                && app.document.graph().node(&page).is_some();
            if elsewhere && let Err(error) = app.switch_page(&page) {
                drop(borrowed);
                self.toast(&error, ToastTone::Error);
                return;
            }
            let (x, y) = thread.position(app.document.graph_mut());
            let (middle_x, middle_y) = super::commands::visible_center(self, app);
            let zoom = app.viewport.zoom;
            let pan_x = middle_x - x * zoom;
            let pan_y = middle_y - y * zoom;
            if pan_x.is_finite() && pan_y.is_finite() {
                app.viewport.pan_x = pan_x;
                app.viewport.pan_y = pan_y;
                app.sync_view();
            }
            app.dirty = true;
            elsewhere
        };
        if turned {
            self.after_panel_edit();
        }
        self.refresh_canvas_ui();
        self.open_comment(id);
        (self.redraw)();
    }

    // -- the canvas ---------------------------------------------------------------------------------

    /// A pointer event of the Comment tool on the canvas: a press becomes a pin on release, and
    /// moving it draws the area to comment on. Whether comments took it.
    pub(super) fn comment_pointer(
        &mut self,
        kind: PointerKind,
        x: f64,
        y: f64,
        button: u8,
    ) -> bool {
        let Some(app) = self.app() else { return false };
        let (at, zoom) = {
            let app = app.borrow();
            (app.viewport.screen_to_canvas(x, y), app.viewport.zoom)
        };
        if kind == PointerKind::Down {
            self.cancel_comment_stroke();
            // With a card open, a click on the canvas only closes it.
            let closed = self.close_comment();
            if button != 0 || !self.commenting() {
                return false;
            }
            if !closed {
                self.comments.borrow_mut().stroke = Some(Stroke {
                    points: vec![at],
                    start_screen: (x, y),
                });
            }
            return true;
        }
        if self.comments.borrow().stroke.is_none() {
            return false;
        }
        match kind {
            PointerKind::Move => {
                {
                    let mut state = self.comments.borrow_mut();
                    let Some(stroke) = state.stroke.as_mut() else {
                        return false;
                    };
                    let travel = (x - stroke.start_screen.0).hypot(y - stroke.start_screen.1);
                    if stroke.points.len() == 1 && travel < DRAG_THRESHOLD {
                        return true;
                    }
                    if let Some(last) = stroke.points.last()
                        && (at.0 - last.0).hypot(at.1 - last.1) * zoom < SAMPLE_DISTANCE
                    {
                        return true;
                    }
                    stroke.points.push(at);
                }
                self.refresh_comments();
            }
            PointerKind::Up => {
                if button != 0 {
                    return true;
                }
                let page = s_of(&app.borrow().editor.state.current_page_id);
                {
                    let mut state = self.comments.borrow_mut();
                    let Some(stroke) = state.stroke.take() else {
                        return false;
                    };
                    let drawn = (stroke.points.len() > 1)
                        .then(|| stroke_to_comment(&stroke.points, zoom))
                        .flatten();
                    state.active = None;
                    state.draft = Some(match drawn {
                        Some(drawn) => Draft {
                            page,
                            at: drawn.at,
                            layer: None,
                            region: Some(drawn.region),
                        },
                        None => Draft {
                            page,
                            at: stroke.points[0],
                            layer: None,
                            region: None,
                        },
                    });
                    state.draft_focus += 1;
                }
                if let Some(window) = self.window() {
                    window
                        .global::<U4>()
                        .set_comment_draft_text(SharedString::new());
                }
                self.refresh_comments();
            }
            _ => {
                self.cancel_comment_stroke();
            }
        }
        true
    }

    /// Opens an empty note at a point of the page, as a click with the Comment tool does. It is
    /// about the selected layer.
    pub(super) fn start_note(&mut self, at: (f64, f64)) {
        let layer = self
            .with_app(|app| app.editor.state.selected_ids.first().cloned())
            .flatten();
        // Another tool drops a comment that was not sent.
        self.set_tool("COMMENT");
        let Some(app) = self.app() else { return };
        let page = s_of(&app.borrow().editor.state.current_page_id);
        // A note for an agent has one from the start, so that it reaches somebody.
        let mut connected = self.connected_agents().into_iter().map(|(brand, _)| brand);
        let connected = connected.rfind(|brand| !brand.is_empty());
        {
            let mut state = self.comments.borrow_mut();
            state.active = None;
            if let Some(brand) = connected.filter(|_| state.agent.is_empty()) {
                state.agent = brand;
            }
            state.draft = Some(Draft {
                page,
                at,
                layer,
                region: None,
            });
            state.draft_focus += 1;
        }
        if let Some(window) = self.window() {
            window
                .global::<U4>()
                .set_comment_draft_text(SharedString::new());
        }
        self.refresh_comments();
    }

    /// Takes back a stroke being drawn; true when there was one.
    fn cancel_comment_stroke(&mut self) -> bool {
        if self.comments.borrow_mut().stroke.take().is_none() {
            return false;
        }
        self.refresh_comments();
        true
    }

    /// Another tool was picked: its press outside the card closes the card, and what was never
    /// sent goes.
    pub(super) fn comments_tool_changed(&mut self) {
        let mut state = self.comments.borrow_mut();
        state.active = None;
        state.draft = None;
        state.stroke = None;
    }

    /// Escape: the dialog, then the stroke, then the card.
    pub(super) fn escape_comments(&mut self) -> bool {
        if self.comments.borrow_mut().deleting.take().is_some() {
            self.refresh_comments();
            return true;
        }
        self.cancel_comment_stroke() || self.close_comment()
    }

    /// The pointer on a pin, in the window.
    fn comment_pin_pointer(&mut self, id: &str, kind: i32, x: f64, y: f64) {
        let Some(app) = self.app() else { return };
        match kind {
            0 => {
                let origin = {
                    let mut app = app.borrow_mut();
                    threads_of(app.document.graph())
                        .into_iter()
                        .find(|thread| thread.id == id)
                        .map(|thread| thread.position(app.document.graph_mut()))
                };
                self.comments.borrow_mut().drag = origin.map(|origin| PinDrag {
                    id: id.to_owned(),
                    start: (x, y),
                    origin,
                    at: origin,
                    moved: false,
                });
            }
            1 => {
                let zoom = app.borrow().viewport.zoom;
                {
                    let mut state = self.comments.borrow_mut();
                    let Some(drag) = state.drag.as_mut() else {
                        return;
                    };
                    let (dx, dy) = (x - drag.start.0, y - drag.start.1);
                    if !drag.moved && dx.hypot(dy) < PIN_DRAG_THRESHOLD {
                        return;
                    }
                    drag.moved = true;
                    drag.at = (drag.origin.0 + dx / zoom, drag.origin.1 + dy / zoom);
                }
                self.refresh_comments();
            }
            _ => {
                let Some(drag) = self.comments.borrow_mut().drag.take() else {
                    return;
                };
                if drag.moved {
                    self.move_comment(&drag.id, drag.at);
                } else if kind == 2 {
                    self.toggle_comment(id);
                }
            }
        }
    }

    // -- changes to the document --------------------------------------------------------------------

    fn write_comments(&mut self, change: impl FnOnce(&mut Graph) -> Result<Vec<JsValue>, String>) {
        let Some(app) = self.app() else { return };
        let written = {
            let mut app = app.borrow_mut();
            let graph = app.document.graph_mut();
            let written = change(graph).and_then(|next| {
                graph
                    .write_comments(&next)
                    .map_err(|error| error.to_string())
            });
            app.dirty = true;
            if written.is_ok() {
                app.mark_changed();
            }
            written
        };
        if let Err(error) = written {
            self.toast(&error, ToastTone::Error);
        }
        self.after_panel_edit();
    }

    fn update_comment(&mut self, id: &str, change: impl Fn(&mut JsObject)) {
        let now = now_iso();
        self.write_comments(|graph| {
            Ok(edit_comment_thread(&stored(graph), id, &now, |thread| {
                let mut thread = thread.clone();
                if let JsValue::Object(fields) = &mut thread {
                    change(fields);
                }
                thread
            }))
        });
    }

    fn add_comment(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let agent = self.comments.borrow().agent.clone();
        let Some((draft, author, color)) = ({
            let mut state = self.comments.borrow_mut();
            state
                .draft
                .take()
                .map(|draft| (draft, state.author.clone(), state.color.clone()))
        }) else {
            return;
        };
        let id = new_id('c');
        {
            let mut state = self.comments.borrow_mut();
            state.active = Some(id.clone());
            state.reply_focus += 1;
        }
        if let Some(window) = self.window() {
            let u4 = window.global::<U4>();
            u4.set_comment_draft_text(SharedString::new());
            u4.set_comment_reply_text(SharedString::new());
        }
        self.write_comments(|graph| {
            let thread = graph
                .create_comment_thread(
                    js_str(&id),
                    NewCommentThread {
                        page_id: js_str(&draft.page),
                        at: draft.at,
                        node: draft.layer.clone(),
                        region: draft.region.as_ref().map(app_collab_extras::to_js),
                        author: js_str(&author),
                        author_color: Some(color_value(&color)),
                        text: js_str(text),
                        now: js_str(&now_iso()),
                    },
                )
                .map_err(|error| error.to_string())?;
            let thread = match thread {
                JsValue::Object(mut fields) => {
                    set_agent(&mut fields, &agent);
                    JsValue::Object(fields)
                }
                other => other,
            };
            let mut next = stored(graph);
            next.push(thread);
            Ok(next)
        });
    }

    fn reply_to_comment(&mut self, id: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mut reply = JsObject::new();
        {
            let state = self.comments.borrow();
            reply.insert("id", string_value(&new_id('r')));
            reply.insert("author", string_value(&state.author));
            reply.insert("authorColor", color_value(&state.color));
            reply.insert("text", string_value(text));
            reply.insert("createdAt", string_value(&now_iso()));
        }
        if let Some(window) = self.window() {
            window
                .global::<U4>()
                .set_comment_reply_text(SharedString::new());
        }
        // A reply opens a resolved thread again (`replyToCommentThread`).
        self.update_comment(id, |thread| {
            let mut replies = match thread.get("replies") {
                Some(JsValue::Array(replies)) => replies.clone(),
                _ => Vec::new(),
            };
            replies.push(JsValue::Object(reply.clone()));
            thread.insert("resolved", JsValue::Bool(false));
            thread.insert("resolvedAt", JsValue::Null);
            thread.insert("replies", JsValue::Array(replies));
        });
    }

    fn resolve_comment(&mut self, id: &str, resolved: bool) {
        // A resolved thread leaves the canvas unless resolved comments are shown.
        if resolved
            && !self.comment_filters().show_resolved
            && self.comments.borrow().active.as_deref() == Some(id)
        {
            self.close_comment();
        }
        let now = now_iso();
        self.update_comment(id, |thread| {
            thread.insert("resolved", JsValue::Bool(resolved));
            thread.insert(
                "resolvedAt",
                if resolved {
                    string_value(&now)
                } else {
                    JsValue::Null
                },
            );
        });
    }

    /// `movePin`: a dropped pin is kept on whatever is under it now.
    fn move_comment(&mut self, id: &str, at: (f64, f64)) {
        let anchor = self.with_app(|app| {
            let graph = app.document.graph_mut();
            let page = threads_of(graph)
                .into_iter()
                .find(|thread| thread.id == id)?
                .page;
            graph.comment_anchor(&js_str(&page), at, None).ok()
        });
        let Some(Some(anchor)) = anchor else {
            self.refresh_comments();
            return;
        };
        let name = |name: &Option<JsString>| {
            name.as_ref()
                .map_or(JsValue::Null, |name| JsValue::String(name.0.to_vec()))
        };
        self.update_comment(id, |thread| {
            thread.insert("nodeId", name(&anchor.node_id));
            thread.insert("nodeName", name(&anchor.node_name));
            for (key, value) in [
                ("offsetX", anchor.offset_x),
                ("offsetY", anchor.offset_y),
                ("x", anchor.x),
                ("y", anchor.y),
            ] {
                thread.insert(key, JsValue::Number(value));
            }
        });
    }

    /// Deleted threads and replies stay as tombstones, so a stale copy cannot bring them back.
    fn confirm_comment_delete(&mut self) {
        let Some(id) = self.comments.borrow_mut().deleting.take() else {
            return;
        };
        if self.comments.borrow().active.as_deref() == Some(id.as_str()) {
            self.comments.borrow_mut().active = None;
        }
        self.update_comment(&id, |thread| {
            thread.insert("deleted", JsValue::Bool(true));
        });
        self.toast(
            &text_or("comments", "commentDeleted", "Comment deleted"),
            ToastTone::Default,
        );
        self.focus_canvas();
    }

    fn delete_comment_reply(&mut self, id: &str, reply: &str) {
        self.update_comment(id, |thread| {
            let Some(JsValue::Array(replies)) = thread.get("replies") else {
                return;
            };
            let replies = replies
                .iter()
                .map(|entry| match entry {
                    JsValue::Object(fields) if read_str(fields, "id").as_deref() == Some(reply) => {
                        let mut fields = fields.clone();
                        fields.insert("deleted", JsValue::Bool(true));
                        JsValue::Object(fields)
                    }
                    _ => entry.clone(),
                })
                .collect();
            thread.insert("replies", JsValue::Array(replies));
        });
    }

    fn copy_comment(&mut self, id: &str) {
        let text = self
            .with_app(|app| {
                threads_of(app.document.graph())
                    .into_iter()
                    .find(|thread| thread.id == id)
            })
            .flatten()
            .map(|thread| thread.text);
        if let Some(text) = text {
            self.copy_comment_text(&text);
        }
    }

    // -- menus ----------------------------------------------------------------------------------------

    /// `CommentActionsMenu.vue`. Fix with agent is not in this app (ADR-002).
    fn open_comment_menu(&mut self, id: &str, of: MenuOf, place: ListPlace) {
        let resolved = self
            .with_app(|app| {
                threads_of(app.document.graph())
                    .into_iter()
                    .find(|thread| thread.id == id)
                    .map(|thread| thread.resolved)
            })
            .flatten();
        let Some(resolved) = resolved else { return };
        let entry = |key: &str, fallback: &str, action: CommentAction| {
            MenuEntry::new(
                text_or("comments", key, fallback),
                MenuAction::Comment(action),
            )
        };
        let mut entries = Vec::new();
        if of == MenuOf::Row {
            entries.push(entry(
                "goToComment",
                "Go to comment",
                CommentAction::GoTo(id.to_owned()),
            ));
        }
        let resolve = CommentAction::Resolve(id.to_owned(), !resolved);
        entries.push(if resolved {
            entry("reopen", "Reopen", resolve)
        } else {
            entry("resolve", "Resolve", resolve)
        });
        entries.push(entry(
            "copyText",
            "Copy text",
            CommentAction::CopyText(id.to_owned()),
        ));
        entries.push(MenuEntry::separator());
        entries.push(entry(
            "delete",
            "Delete",
            CommentAction::Delete(id.to_owned()),
        ));
        if of == MenuOf::Pin {
            entries.push(MenuEntry::separator());
            entries.push(
                entry("hideComments", "Hide comments", CommentAction::Hide)
                    .shortcut(super::context_menu::app_shortcut("view-comments")),
            );
        }
        if let Some(window) = self.window() {
            window.global::<U4>().set_comment_menu_id(id.into());
        }
        self.open_list_menu(entries, place);
    }

    /// The list's order and filters (`CommentsPanel.vue`).
    fn open_comment_filters(&mut self, place: ListPlace) {
        let filters = self.comment_filters();
        let entry = |key: &str, fallback: &str, on: bool, action: CommentAction| {
            MenuEntry::new(
                text_or("comments", key, fallback),
                MenuAction::Comment(action),
            )
            .checked(on)
        };
        let entries = vec![
            entry(
                "newestFirst",
                "Newest first",
                filters.newest,
                CommentAction::Sort("newest"),
            ),
            entry(
                "oldestFirst",
                "Oldest first",
                !filters.newest,
                CommentAction::Sort("oldest"),
            ),
            MenuEntry::separator(),
            entry(
                "showResolved",
                "Show resolved comments",
                filters.show_resolved,
                CommentAction::Toggle("showResolved"),
            ),
            entry(
                "onlyMine",
                "Only my threads",
                filters.only_mine,
                CommentAction::Toggle("onlyMine"),
            ),
            entry(
                "onlyPage",
                "Only current page",
                filters.only_page,
                CommentAction::Toggle("onlyPage"),
            ),
        ];
        if let Some(window) = self.window() {
            window
                .global::<U4>()
                .set_comment_menu_id(SharedString::new());
        }
        self.open_list_menu(entries, place);
    }

    pub(super) fn run_comment_action(&mut self, action: &CommentAction) {
        match action {
            CommentAction::GoTo(id) => self.focus_comment(id),
            CommentAction::Resolve(id, resolved) => self.resolve_comment(id, *resolved),
            CommentAction::CopyText(id) => self.copy_comment(id),
            CommentAction::Delete(id) => {
                self.comments.borrow_mut().deleting = Some(id.clone());
                self.refresh_comments();
            }
            CommentAction::Hide => {
                self.dispatch("view-comments");
            }
            CommentAction::Sort(sort) => {
                self.set_comment_preference("sort", Value::String((*sort).to_owned()));
            }
            CommentAction::Toggle(key) => {
                let on = self
                    .workspace
                    .borrow()
                    .preference(&["comments", key])
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.set_comment_preference(key, Value::Bool(!on));
            }
        }
    }

    fn set_comment_preference(&mut self, key: &str, value: Value) {
        self.workspace
            .borrow_mut()
            .set_preference(&["comments", key], value);
        self.refresh_comments();
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    apply_labels(window);
    let weak = Rc::downgrade(shell);
    let with = move |run: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            run(&mut shell);
        }
    };
    let u4 = window.global::<U4>();
    macro_rules! on {
        ($set:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            u4.$set(move |$($arg),*| with(&|$shell| { $body; }));
        }};
    }
    on!(on_comment_query_changed, |s, text| {
        s.comments.borrow_mut().query = text.to_string();
        s.refresh_comments();
    });
    on!(on_comment_choose_tab, |s, tab| s.choose_note_tab(&tab));
    on!(on_comment_toggle_pins, |s| s.dispatch("view-comments"));
    on!(on_comment_choose_agent, |s, id| s.choose_note_agent(&id));
    on!(on_comment_select_thread, |s, id| s.focus_comment(&id));
    on!(on_comment_toggle_thread, |s, id| s.toggle_comment(&id));
    on!(on_comment_close_card, |s| s.close_comment());
    on!(on_comment_submit_draft, |s, text| s.add_comment(&text));
    on!(on_comment_submit_reply, |s, id, text| s
        .reply_to_comment(&id, &text));
    on!(on_comment_set_resolved, |s, id, resolved| s
        .resolve_comment(&id, resolved));
    on!(on_comment_confirm_delete, |s| s.confirm_comment_delete());
    on!(on_comment_cancel_delete, |s| {
        if s.escape_comments() {
            s.focus_canvas();
        }
    });
    on!(on_comment_delete_reply, |s, id, reply| s
        .delete_comment_reply(&id, &reply));
    on!(on_comment_pin_pointer, |s, id, kind, x, y| s
        .comment_pin_pointer(&id, kind, f64::from(x), f64::from(y)));
    on!(on_comment_pin_menu, |s, id, x, y| s.open_comment_menu(
        &id,
        MenuOf::Pin,
        ListPlace::pointer(x, y, 160.0)
    ));
    on!(on_comment_row_menu, |s, id, x, y| s.open_comment_menu(
        &id,
        MenuOf::Row,
        ListPlace::pointer(x, y, 160.0)
    ));
    on!(on_comment_button_menu, |s, id, in_card, x, y, size| s
        .open_comment_menu(
            &id,
            if in_card { MenuOf::Card } else { MenuOf::Row },
            ListPlace::under((x, y, size), 160.0)
        ));
    on!(on_comment_filter_menu, |s, x, y, size| s
        .open_comment_filters(ListPlace::under((x, y, size), 208.0)));
    u4.on_comment_blank(|text| text.trim().is_empty());
    u4.on_comment_link(|url| {
        // `createMarkdownHardenOptions`: a comment opens nothing but these.
        if ["http://", "https://", "mailto:"]
            .iter()
            .any(|scheme| url.to_lowercase().starts_with(scheme))
        {
            super::u9::open_external_url(&url);
        }
    });
    u4.on_comment_key(|text, cursor, anchor, key, control, alt, shift, meta| {
        let event = super::key_event(&key, control, alt, shift, meta, false);
        let command = if cfg!(target_os = "macos") {
            event.meta_key
        } else {
            event.ctrl_key
        };
        composer_key(
            &text,
            cursor,
            anchor,
            &event.code,
            (event.shift_key, event.alt_key, command),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paragraphs_are_texts_of_their_own() {
        let shown = |text: &str| -> Vec<(bool, String)> {
            blocks(text)
                .iter()
                .map(|block| (block.plain, block.text.to_string()))
                .collect()
        };
        assert_eq!(
            shown("One line\nand another.\n\nA **bold** one"),
            [
                (true, "One line\nand another.".to_owned()),
                (false, String::new())
            ]
        );
        assert_eq!(
            shown("Costs 5.50, room 12"),
            [(true, "Costs 5.50, room 12".to_owned())]
        );
        for formatted in ["- a\n\n- b", "1. a\n\n2. b", "```\na\n\nb\n```", "> a\n\nb"] {
            assert_eq!(shown(formatted), [(false, String::new())], "{formatted}");
        }
    }

    #[test]
    fn an_agent_is_known_by_the_name_it_signs_with() {
        assert_eq!(agent_of("Claude Code"), "claude");
        assert_eq!(agent_of("gemini-cli"), "gemini");
        assert_eq!(agent_of("Claudette"), "");
        assert_eq!(agent_of("Coral Fox"), "");
        assert_eq!(agent_name("codex"), "Codex");
    }

    #[test]
    fn a_note_keeps_who_it_is_for_and_loses_it_again() {
        let mut thread = JsObject::new();
        thread.insert("id", string_value("c1"));
        set_agent(&mut thread, "claude");
        let read =
            |thread: &JsObject| Thread::read(&JsValue::Object(thread.clone())).expect("a thread");
        assert_eq!(read(&thread).agent(), "claude");
        set_agent(&mut thread, "");
        assert_eq!(read(&thread).agent(), "");
    }

    #[test]
    fn initials_take_two_words() {
        assert_eq!(initials("Olive Panda Bear"), "OP");
        assert_eq!(initials("olive"), "O");
        assert_eq!(initials("  "), "?");
    }

    #[test]
    fn composer_keys_format_past_letters_of_several_bytes() {
        let none = (false, false, false);
        // "é" is two bytes and one unit; "😀" is four bytes and two units.
        let text = "é😀 word";
        let bold = composer_key(text, 11, 7, "KeyB", (false, false, true));
        assert_eq!(bold.value, "é😀 **word**");
        assert_eq!((bold.anchor, bold.cursor), (9, 13));
        assert!(!composer_key(text, 0, 0, "KeyB", none).handled);
        let item = composer_key("- one", 5, 5, "Enter", (true, false, false));
        assert_eq!(item.value, "- one\n- ");
        assert_eq!(item.cursor, 8);
        assert!(!composer_key("one", 3, 3, "Enter", (true, false, false)).handled);
    }
}
