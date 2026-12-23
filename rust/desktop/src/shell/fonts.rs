//! Fonts: the faces and OpenType features Typography offers (`controls/typography/{faces,features,
//! actions}.ts`), the font list (`FontPicker.vue`), the banner of missing fonts
//! (`FontStatusBanner.vue`) and Replace fonts (`ReplaceFontsDialog.vue`). The replacing itself is
//! the engine's `replace_fonts` tool and the missing faces are `core-font-readiness`'s.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use app_design_extras::tokens::feature_label;
use core_font_host::FontHost;
use core_font_readiness::FontStatusSource;
use core_web_font::{ProviderId, WebFontResolver};
use scene_graph::types::{
    Field, FontFeature, FontVariation, JsString, KeyOrder, NodeField, NodePatch, SceneNode, Slot,
};
use slint::{ComponentHandle as _, SharedString};

use super::panels::{num, selected_texts, shared, sync_rows};
use super::{Shell, locale, text_or};
use crate::{
    App, FontFeatureData, FontIssueData, FontReplaceRowData, FontRowData, Fonts, MainWindow, Panels,
};

/// `DEFAULT_FONT_FAMILY`.
const DEFAULT_FAMILY: &str = "Inter";
/// `STANDARD_FEATURES`: the switches every font shows.
const STANDARD_FEATURES: [&str; 3] = ["LIGA", "CALT", "KERN"];
/// `COMMON_ORDER` (`controls/typography/features.ts`).
const COMMON_ORDER: [&str; 23] = [
    "LIGA", "CALT", "DLIG", "HLIG", "KERN", "LNUM", "ONUM", "PNUM", "TNUM", "FRAC", "AFRC", "ORDN",
    "ZERO", "SMCP", "PCAP", "C2SC", "C2PC", "UNIC", "TITL", "CASE", "SINF", "SUBS", "SUPS",
];
/// `DEFAULT_STYLES` of Replace fonts.
const DEFAULT_STYLES: [&str; 6] = [
    "Regular",
    "Medium",
    "Semi Bold",
    "Bold",
    "Italic",
    "Bold Italic",
];
const ROW_HEIGHT: f32 = 36.0;
const LIST_HEIGHT: f32 = 288.0;

// -- faces ----------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Face {
    weight: f64,
    italic: bool,
    style: String,
}

impl Face {
    fn standard(weight: f64, italic: bool) -> Self {
        Face {
            weight,
            italic,
            style: sg_font_style::standard_name(weight, italic),
        }
    }
}

fn standard_faces(italic: bool) -> Vec<Face> {
    (1..=9)
        .map(|step| Face::standard(f64::from(step) * 100.0, italic))
        .collect()
}

/// `nearestFamilyFace`: the same slant where the family has it, then the nearest weight; equally
/// near weights take the lighter.
fn nearest_face(faces: &[Face], weight: f64, italic: bool) -> Option<&Face> {
    let same: Vec<&Face> = faces.iter().filter(|face| face.italic == italic).collect();
    let candidates = if same.is_empty() {
        faces.iter().collect()
    } else {
        same
    };
    candidates.into_iter().min_by(|a, b| {
        (a.weight - weight)
            .abs()
            .total_cmp(&(b.weight - weight).abs())
            .then(a.weight.total_cmp(&b.weight))
    })
}

fn spelled(style: &str) -> String {
    sg_font_style::spelling(style)
}

/// What a web provider says of a family's faces, asked off the UI thread.
struct FaceJob {
    family: String,
    providers: Vec<ProviderId>,
}

type FaceAnswers = Arc<Mutex<VecDeque<(String, Vec<Face>)>>>;

fn web_faces(resolver: &mut WebFontResolver, job: &FaceJob) -> Vec<Face> {
    if resolver.enabled_providers() != job.providers {
        let settings: Vec<(ProviderId, bool)> = job
            .providers
            .iter()
            .map(|provider| (*provider, true))
            .collect();
        resolver.set_enabled(&settings);
    }
    resolver
        .family_faces(&job.family)
        .into_iter()
        .map(|face| Face {
            weight: face.weight,
            italic: face.italic,
            style: face.style,
        })
        .collect()
}

fn web_resolver() -> WebFontResolver {
    let mut resolver = WebFontResolver::new();
    resolver.set_remote_fetch(core_web_font::process_web_font_fetch());
    resolver
}

/// A family chosen before the faces it has are known.
struct PendingFamily {
    family: String,
    app: Weak<RefCell<App>>,
    layers: Vec<JsString>,
}

/// Which font field the list was opened from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PickFor {
    #[default]
    Selection,
    /// A row of Replace fonts.
    Row(usize),
}

struct ReplaceRow {
    family: String,
    style: String,
    missing: bool,
    layers: f64,
    chosen: bool,
    to_family: String,
    to_style: String,
}

#[derive(Clone, PartialEq)]
struct StatusKey {
    app: usize,
    page: JsString,
    changes: u64,
    mcp_edits: u64,
    generation: u64,
}

#[derive(Default)]
struct Issue {
    family: String,
    style: String,
    name: String,
    substitute: Option<String>,
    unsupported: bool,
    layers: Vec<JsString>,
}

/// The state of the font controls (`shell/fonts.rs`).
#[derive(Default)]
pub struct FontsUiState {
    web: HashMap<String, Vec<Face>>,
    asked: HashSet<String>,
    providers: Vec<ProviderId>,
    answers: FaceAnswers,
    worker: Option<Sender<FaceJob>>,
    pending: Vec<PendingFamily>,
    features: HashMap<(String, u64), Option<Vec<String>>>,
    pick_for: PickFor,
    families: Vec<(String, String)>,
    query: String,
    listed: Vec<(String, String)>,
    highlighted: Option<usize>,
    status_key: Option<StatusKey>,
    issues: Vec<Issue>,
    replacing: Option<Vec<ReplaceRow>>,
    needs_choice: bool,
}

impl FontsUiState {
    /// `fontManager.familyFacesSync(family)`: the faces a family is known to have.
    fn faces(&self, host: &FontHost, family: &str) -> Option<Vec<Face>> {
        let mut faces: Vec<Face> = Vec::new();
        for bundled in core_font_host::bundled_faces()
            .iter()
            .filter(|face| face.family == family)
        {
            let (weight, italic) = sg_font_style::parse(bundled.style);
            let face = Face::standard(weight, italic);
            if !faces.contains(&face) {
                faces.push(face);
            }
        }
        if !faces.is_empty() {
            return Some(faces);
        }
        if let Some(installed) = crate::system_family_faces(family) {
            return Some(
                installed
                    .into_iter()
                    .map(|(weight, italic, style)| Face {
                        weight,
                        italic,
                        style,
                    })
                    .collect(),
            );
        }
        if let Some(web) = self.web.get(family).filter(|faces| !faces.is_empty()) {
            return Some(web.clone());
        }
        // A font file of the document: the faces it was registered with.
        let faces: Vec<Face> = host
            .loaded_entries()
            .into_iter()
            .filter(|(loaded, _, _, _)| loaded == family)
            .map(|(_, style, _, _)| {
                let (weight, italic) = sg_font_style::parse(&style);
                Face {
                    weight,
                    italic,
                    style,
                }
            })
            .collect();
        (!faces.is_empty()).then_some(faces)
    }

    /// `fontManager.familyFeatures(family)`: `None` while no file of the family is loaded, and an
    /// empty list for a font without a GSUB table.
    fn feature_tags(&mut self, host: &FontHost, family: &str) -> Option<Vec<String>> {
        let key = (family.to_owned(), host.generation());
        if let Some(known) = self.features.get(&key) {
            return known.clone();
        }
        let mut found = None;
        for (loaded, _, _, data) in host.loaded_entries() {
            if loaded != family {
                continue;
            }
            found = Some(Vec::new());
            if let Some(tags) = font_feature_tags(data.bytes()) {
                found = Some(tags);
                break;
            }
        }
        self.features
            .retain(|(_, generation), _| *generation == key.1);
        self.features.insert(key, found.clone());
        found
    }

    /// The faces, or a question to the web providers when they are not known.
    fn ask_faces(&mut self, family: &str, sync: bool, window: &slint::Weak<MainWindow>) {
        if core_web_font::process_web_font_fetch().is_none()
            || self.asked.contains(family)
            || family.is_empty()
        {
            return;
        }
        self.asked.insert(family.to_owned());
        let job = FaceJob {
            family: family.to_owned(),
            providers: self.providers.clone(),
        };
        if sync {
            let faces = web_faces(&mut web_resolver(), &job);
            self.web.insert(job.family, faces);
            return;
        }
        let sender = self.worker.get_or_insert_with(|| {
            let (sender, jobs) = channel::<FaceJob>();
            let (answers, window) = (Arc::clone(&self.answers), window.clone());
            std::thread::spawn(move || {
                let mut resolver = web_resolver();
                for job in jobs {
                    let faces = web_faces(&mut resolver, &job);
                    if let Ok(mut answers) = answers.lock() {
                        answers.push_back((job.family, faces));
                    }
                    let window = window.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(window) = window.upgrade() {
                            window.global::<Fonts>().invoke_answers_ready();
                        }
                    });
                }
            });
            sender
        });
        let _ = sender.send(job);
    }
}

// -- features -------------------------------------------------------------------------------------

fn u16_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 2)?;
    Some(usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 4)?;
    usize::try_from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
}

/// `fontFeatureTags(data)`: the feature tags the font's GSUB table lists, in the table's order.
fn font_feature_tags(data: &[u8]) -> Option<Vec<String>> {
    // The first font of a collection.
    let start = if data.get(..4)? == b"ttcf" {
        u32_at(data, 12)?
    } else {
        0
    };
    let tables = u16_at(data, start + 4)?;
    let record = (0..tables)
        .map(|index| start + 12 + index * 16)
        .find(|at| data.get(*at..*at + 4) == Some(b"GSUB".as_slice()))?;
    let (offset, length) = (u32_at(data, record + 8)?, u32_at(data, record + 12)?);
    let table = data.get(offset..offset.checked_add(length)?)?;
    if table.len() < 14 {
        return None;
    }
    let list = u16_at(table, 6)?;
    let count = u16_at(table, list)?;
    let mut tags: Vec<String> = Vec::new();
    for index in 0..count {
        let at = list + 2 + index * 6;
        let Some(tag) = table.get(at..at + 4) else {
            break;
        };
        let tag: String = tag
            .iter()
            .map(|byte| char::from(*byte).to_ascii_uppercase())
            .collect();
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Some(tags)
}

fn feature_order(tag: &str) -> usize {
    if let Some(at) = COMMON_ORDER.iter().position(|common| *common == tag) {
        return at;
    }
    let numbered = |prefix: &str| -> Option<usize> {
        let digits = tag.strip_prefix(prefix)?;
        (digits.len() == 2 && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse().ok())?
    };
    COMMON_ORDER.len()
        + numbered("SS").unwrap_or_else(|| numbered("CV").map_or(200, |number| 100 + number))
}

/// The font's own features after the standard switches: those every family has.
fn own_features(families: &[Option<Vec<String>>]) -> Vec<String> {
    let mut shared: Option<Vec<String>> = None;
    for tags in families {
        // Until a font is loaded its features are unknown.
        let Some(tags) = tags else { return Vec::new() };
        shared = Some(match shared {
            None => tags.clone(),
            Some(shared) => shared
                .into_iter()
                .filter(|tag| tags.contains(tag))
                .collect(),
        });
    }
    let mut own: Vec<String> = shared
        .unwrap_or_default()
        .into_iter()
        .filter(|tag| !STANDARD_FEATURES.contains(&tag.as_str()))
        .collect();
    own.sort_by(|a, b| feature_order(a).cmp(&feature_order(b)).then(a.cmp(b)));
    own
}

/// 0 off, 1 on, 2 mixed; a feature nobody set is on.
fn feature_state(texts: &[SceneNode], tag: &str) -> i32 {
    let mut values = texts.iter().map(|node| {
        node.font_features
            .value()
            .and_then(|features| features.iter().find(|feature| feature.tag.spelled() == tag))
            .is_none_or(|feature| feature.enabled)
    });
    let Some(first) = values.next() else { return 1 };
    if values.all(|value| value == first) {
        i32::from(first)
    } else {
        2
    }
}

/// The toggled tag keeps its place in the list, so a range that now equals the text keeps its run.
fn merge_feature(features: &[FontFeature], tag: &str, enabled: bool) -> Vec<FontFeature> {
    let next = FontFeature {
        tag: JsString::from(tag),
        enabled,
        key_order: KeyOrder::default(),
    };
    let mut merged = features.to_vec();
    match merged
        .iter_mut()
        .find(|feature| feature.tag.spelled() == tag)
    {
        Some(feature) => *feature = next,
        None => merged.push(next),
    }
    merged
}

fn set_feature(app: &mut App, tag: &str, enabled: bool) -> Result<(), String> {
    let label = JsString::from(format!("Change {tag} feature").as_str());
    let targets = selected_texts(app);
    if targets.is_empty() {
        return Ok(());
    }
    let App {
        document, editor, ..
    } = app;
    editor.run_batch(document.graph_mut(), &label, |editor, g| {
        for target in &targets {
            let Some(id) = target.id.value() else {
                continue;
            };
            let Some(node) = g.node(id).cloned() else {
                continue;
            };
            let features = merge_feature(
                node.font_features.value().map_or(&[], Vec::as_slice),
                tag,
                enabled,
            );
            let runs = node
                .style_runs
                .value()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|mut run| {
                    if let Some(own) = run.style.font_features.value() {
                        run.style.font_features = Field::Value(merge_feature(own, tag, enabled));
                    }
                    run
                })
                .collect();
            let patch = NodePatch(vec![NodeField::Fontfeatures(Slot::Value(features))]);
            let mut changes = editor.layer_changes(g, id, &patch);
            changes
                .0
                .retain(|field| !matches!(field, NodeField::Styleruns(_)));
            changes.0.push(NodeField::Styleruns(Slot::Value(runs)));
            editor.update_node_with_undo(g, id, &changes, label.clone())?;
        }
        Ok(())
    })
}

// -- texts ----------------------------------------------------------------------------------------

fn family_of(node: &SceneNode) -> String {
    node.font_family
        .value()
        .map(JsString::spelled)
        .filter(|family| !family.is_empty())
        .unwrap_or_else(|| DEFAULT_FAMILY.to_owned())
}

/// `textStyleName(node)`: the name the text gives its face, else the family's own for its weight
/// and slant.
fn style_name(node: &SceneNode, faces: Option<&[Face]>) -> String {
    if let Some(Some(style)) = node.font_style.value() {
        return style.spelled();
    }
    let weight = num(&node.font_weight);
    let italic = node.italic.value().copied().unwrap_or(false);
    faces
        .and_then(|faces| {
            faces
                .iter()
                .find(|face| face.weight == weight && face.italic == italic)
        })
        .map_or_else(
            || sg_font_style::standard_name(weight, italic),
            |face| face.style.clone(),
        )
}

/// `styleFontVariations`: the axes a new face keeps, an optical size set by hand.
fn kept_variations(node: &SceneNode) -> Vec<FontVariation> {
    if node.optical_size_from_font_size.value() == Some(&true) {
        return Vec::new();
    }
    node.font_variations
        .value()
        .into_iter()
        .flatten()
        .filter(|variation| variation.axis.spelled() == "opsz")
        .cloned()
        .collect()
}

/// Sets the face of each text in one undo step.
fn set_faces(
    app: &mut App,
    label: &str,
    layers: &[JsString],
    patch: impl Fn(&SceneNode) -> Vec<NodeField>,
    detach: bool,
) -> Result<(), String> {
    let label = JsString::from(label);
    super::panels::with_measured_text(app, |app| {
        let App {
            document, editor, ..
        } = app;
        let g = document.graph_mut();
        if !layers.iter().any(|id| g.node(id).is_some()) {
            return Ok(());
        }
        editor.run_batch(g, &label, |editor, g| {
            for id in layers {
                if detach {
                    super::variables::unbind_field(editor, g, id, "fontFamily")?;
                }
                let Some(node) = g.node(id).cloned() else {
                    continue;
                };
                let mut fields = patch(&node);
                fields.push(NodeField::Fontvariations(Slot::Value(kept_variations(
                    &node,
                ))));
                let changes = editor.layer_changes(g, id, &NodePatch(fields));
                editor.update_node_with_undo(g, id, &changes, label.clone())?;
            }
            Ok(())
        })
    })
}

fn set_family(
    app: &mut App,
    family: &str,
    layers: &[JsString],
    faces: Option<&[Face]>,
) -> Result<(), String> {
    set_faces(
        app,
        "Change font",
        layers,
        |node| {
            let weight = num(&node.font_weight);
            let italic = node.italic.value().copied().unwrap_or(false);
            let face = faces.and_then(|faces| nearest_face(faces, weight, italic));
            vec![
                NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                NodeField::Fontweight(Slot::Value(face.map_or(weight, |face| face.weight))),
                NodeField::Italic(Slot::Value(face.map_or(italic, |face| face.italic))),
            ]
        },
        true,
    )
}

// -- readiness ------------------------------------------------------------------------------------

struct HostStatus<'a>(&'a FontHost);

impl FontStatusSource for HostStatus<'_> {
    fn loaded_source(&self, family: &str, style: &str) -> Option<String> {
        self.0
            .loaded_font_source(family, style)
            .map(|source| source.as_str().to_owned())
    }

    fn is_family_loaded(&self, family: &str) -> bool {
        self.0.is_family_loaded(family)
    }

    fn unavailable_reason(&self, family: &str, _style: &str) -> Option<String> {
        // Installed, and still nothing to draw it with.
        (!self.0.is_family_loaded(family) && crate::system_family_faces(family).is_some())
            .then(|| "unsupported-format".to_owned())
    }
}

fn read_issues(app: &App, host: &FontHost) -> Vec<Issue> {
    use core_font_readiness::V;
    let text = |value: &V| match value {
        V::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    };
    let Ok(V::Obj(report)) = core_font_readiness::font_readiness_with(
        app.document.graph(),
        std::slice::from_ref(&app.page_id),
        &HostStatus(host),
    ) else {
        return Vec::new();
    };
    let Some((_, V::Arr(issues))) = report.into_iter().find(|(key, _)| *key == "issues") else {
        return Vec::new();
    };
    issues
        .into_iter()
        .filter_map(|issue| {
            let V::Obj(fields) = issue else { return None };
            let mut found = Issue::default();
            for (key, value) in &fields {
                match *key {
                    "family" => found.family = text(value).unwrap_or_default(),
                    "style" => found.style = text(value).unwrap_or_default(),
                    "name" => found.name = text(value).unwrap_or_default(),
                    "substituteFamily" => found.substitute = text(value),
                    "reason" => {
                        found.unsupported = text(value).as_deref() == Some("unsupported-format");
                    }
                    "nodeIds" => {
                        if let V::Arr(ids) = value {
                            found.layers = ids
                                .iter()
                                .filter_map(|id| match id {
                                    V::Str(units) => Some(JsString(units.clone())),
                                    _ => None,
                                })
                                .collect();
                        }
                    }
                    _ => {}
                }
            }
            Some(found)
        })
        .collect()
}

fn counted(one: &str, many: &str, fallback_one: &str, fallback_many: &str, count: f64) -> String {
    if count == 1.0 {
        text_or("fonts", one, fallback_one)
    } else {
        text_or("fonts", many, fallback_many).replace(
            "{count}",
            &app_design_extras::text::format_number(count, &locale()),
        )
    }
}

fn say(key: &str, fallback: &str) -> SharedString {
    text_or("fonts", key, fallback).into()
}

fn layers_of(app: &App) -> Vec<JsString> {
    selected_texts(app)
        .iter()
        .filter_map(|node| node.id.value().cloned())
        .collect()
}

impl Shell {
    // -- Typography ---------------------------------------------------------------------------

    pub(super) fn refresh_fonts(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else {
            window
                .global::<Fonts>()
                .set_issues(slint::ModelRc::default());
            return;
        };
        let Ok(app_ref) = app.try_borrow() else {
            return;
        };
        let Ok(process_host) = core_font_host::process_host() else {
            return;
        };
        let Ok(host) = process_host.try_borrow() else {
            return;
        };
        let ui = window.global::<Fonts>();
        let sync = self.u8.borrow().sync_io;
        let mut state = self.fonts.borrow_mut();
        let providers = host.enabled_online_font_providers();
        if state.providers != providers {
            state.providers = providers;
            state.web.clear();
            state.asked.clear();
        }

        let texts = selected_texts(&app_ref);
        let mut families: Vec<String> = Vec::new();
        for family in texts.iter().map(family_of) {
            if !families.contains(&family) {
                families.push(family);
            }
        }
        for family in &families {
            if state.faces(&host, family).is_none() {
                state.ask_faces(family, sync, &window.as_weak());
            }
        }
        let tags: Vec<Option<Vec<String>>> = families
            .iter()
            .map(|family| state.feature_tags(&host, family))
            .collect();
        let locale = locale();
        let row = |tag: &str| FontFeatureData {
            tag: tag.into(),
            label: feature_label(&locale, tag)
                .unwrap_or_else(|| tag.to_owned())
                .into(),
            state: feature_state(&texts, tag),
        };
        let common = if texts.is_empty() {
            Vec::new()
        } else {
            STANDARD_FEATURES.iter().map(|tag| row(tag)).collect()
        };
        sync_rows(ui.get_common(), common, |m| ui.set_common(m));
        let own = own_features(&tags).iter().map(|tag| row(tag)).collect();
        sync_rows(ui.get_own(), own, |m| ui.set_own(m));

        if !texts.is_empty() && app_ref.input.text.is_none() {
            let name = shared(texts.iter().map(|node| {
                let faces = state.faces(&host, &family_of(node));
                style_name(node, faces.as_deref())
            }));
            window.global::<Panels>().set_font_weight(name.into());
        }
        let missing = texts.first().map_or_else(Vec::new, |node| {
            let mut used = vec![family_of(node)];
            for run in node.style_runs.value().into_iter().flatten() {
                if let Some(family) = run.style.font_family.value() {
                    used.push(family.spelled());
                }
            }
            let mut missing: Vec<String> = Vec::new();
            for family in used {
                if !host.is_family_loaded(&family) && !missing.contains(&family) {
                    missing.push(family);
                }
            }
            missing
        });
        ui.set_missing_label(match missing.as_slice() {
            [] => SharedString::new(),
            [one] => text_or("panels", "missingFont", "Missing font: {font}")
                .replace("{font}", one)
                .into(),
            many => text_or("panels", "missingFonts", "Missing fonts: {fonts}")
                .replace("{fonts}", &many.join(", "))
                .into(),
        });

        let key = StatusKey {
            app: Rc::as_ptr(&app) as usize,
            page: app_ref.page_id.clone(),
            changes: app_ref.editor.undo.changes(),
            mcp_edits: app_ref.mcp_edits,
            generation: host.generation(),
        };
        if state.status_key.as_ref() != Some(&key) {
            state.status_key = Some(key);
            state.issues = read_issues(&app_ref, &host);
            drop(host);
            // A layer just made asks for a bundled face nothing used before.
            let mut loaded = false;
            for issue in &state.issues {
                let face = process_host
                    .borrow_mut()
                    .load_bundled(&issue.family, &issue.style);
                loaded |= face == Ok(true);
            }
            if loaded {
                state.issues = read_issues(&app_ref, &process_host.borrow());
            }
            fill_issues(&ui, &state.issues);
        }
    }

    /// The styles the menu of the style field offers (`useFamilyFaces`' `faces`).
    pub(super) fn face_options(&self, app: &App) -> Vec<String> {
        let texts = selected_texts(app);
        let Some(first) = texts.first() else {
            return Vec::new();
        };
        let Ok(host) = core_font_host::process_host() else {
            return Vec::new();
        };
        let host = host.borrow();
        let state = self.fonts.borrow();
        let known: Vec<Option<Vec<Face>>> = texts
            .iter()
            .map(|node| state.faces(&host, &family_of(node)))
            .collect();
        let italic = first.italic.value().copied().unwrap_or(false);
        let mut listed: Vec<Face> = known
            .first()
            .cloned()
            .flatten()
            .unwrap_or_else(|| standard_faces(italic))
            .into_iter()
            .filter(|face| face.italic == italic)
            .collect();
        listed.sort_by(|a, b| a.weight.total_cmp(&b.weight));
        let offered = |style: &str| {
            texts.iter().zip(&known).all(|(node, faces)| {
                let slant = node.italic.value().copied().unwrap_or(false);
                faces.as_ref().is_none_or(|faces| {
                    faces
                        .iter()
                        .any(|face| face.italic == slant && spelled(&face.style) == spelled(style))
                })
            })
        };
        let own: Vec<String> = texts
            .iter()
            .zip(&known)
            .map(|(node, faces)| style_name(node, faces.as_deref()))
            .collect();
        let mut names: Vec<String> = Vec::new();
        for style in listed
            .into_iter()
            .map(|face| face.style)
            .filter(|style| offered(style))
            .chain(own.iter().cloned())
        {
            let name = own
                .iter()
                .find(|name| spelled(name) == spelled(&style))
                .cloned()
                .unwrap_or(style);
            if !names.iter().any(|known| spelled(known) == spelled(&name)) {
                names.push(name);
            }
        }
        names
    }

    /// `setFace(style)`: each text takes the face of that name in its own family.
    pub(super) fn choose_face(&self, style: &str) {
        let Ok(host) = core_font_host::process_host() else {
            return;
        };
        self.with_app(|app| {
            let layers = layers_of(app);
            let mut found: HashMap<String, Option<Vec<Face>>> = HashMap::new();
            for node in selected_texts(app) {
                let family = family_of(&node);
                let faces = self.fonts.borrow().faces(&host.borrow(), &family);
                found.insert(family, faces);
            }
            let _ = set_faces(
                app,
                "Change font style",
                &layers,
                |node| {
                    let slant = node.italic.value().copied().unwrap_or(false);
                    let matching: Vec<&Face> = found
                        .get(&family_of(node))
                        .and_then(Option::as_ref)
                        .into_iter()
                        .flatten()
                        .filter(|face| spelled(&face.style) == spelled(style))
                        .collect();
                    let face = matching
                        .iter()
                        .find(|face| face.italic == slant)
                        .or_else(|| matching.first())
                        .map_or_else(
                            || {
                                let (weight, italic) = sg_font_style::parse(style);
                                Face {
                                    weight,
                                    italic,
                                    style: style.to_owned(),
                                }
                            },
                            |face| (*face).clone(),
                        );
                    vec![
                        NodeField::Fontweight(Slot::Value(face.weight)),
                        NodeField::Italic(Slot::Value(face.italic)),
                        NodeField::Fontstyle(Slot::Value(Some(JsString::from(
                            face.style.as_str(),
                        )))),
                    ]
                },
                false,
            );
        });
    }

    fn set_font_feature(&mut self, tag: &str, enabled: bool) {
        self.with_app(|app| {
            let _ = super::panels::with_measured_text(app, |app| set_feature(app, tag, enabled));
        });
        self.after_panel_edit();
    }

    /// The families' faces a web provider answered with.
    fn font_answers(&mut self) {
        let answers: Vec<(String, Vec<Face>)> = self
            .fonts
            .borrow()
            .answers
            .lock()
            .map(|mut answers| answers.drain(..).collect())
            .unwrap_or_default();
        for (family, faces) in answers {
            self.fonts.borrow_mut().web.insert(family, faces);
        }
        self.settle_families();
        self.refresh_fonts();
    }

    /// Sets the families whose faces are known by now on the texts they were chosen for.
    fn settle_families(&mut self) {
        let ready: Vec<PendingFamily> = {
            let mut state = self.fonts.borrow_mut();
            let (ready, waiting) = std::mem::take(&mut state.pending)
                .into_iter()
                .partition(|pending| state.web.contains_key(&pending.family));
            state.pending = waiting;
            ready
        };
        for pending in ready {
            let Some(app) = pending.app.upgrade() else {
                continue;
            };
            self.set_family_now(&app, &pending.family, &pending.layers);
        }
    }

    fn set_family_now(&mut self, app: &Rc<RefCell<App>>, family: &str, layers: &[JsString]) {
        let Ok(host) = core_font_host::process_host() else {
            return;
        };
        let faces = self.fonts.borrow().faces(&host.borrow(), family);
        let _ = set_family(&mut app.borrow_mut(), family, layers, faces.as_deref());
        self.after_panel_edit();
    }

    fn choose_family(&mut self, family: &str) {
        let Some(app) = self.app() else { return };
        let layers = layers_of(&app.borrow());
        let known = core_font_host::process_host()
            .is_ok_and(|host| self.fonts.borrow().faces(&host.borrow(), family).is_some());
        let sync = self.u8.borrow().sync_io;
        if !known && let Some(window) = self.window() {
            self.fonts
                .borrow_mut()
                .ask_faces(family, sync, &window.as_weak());
        }
        let waits = !known && {
            let state = self.fonts.borrow();
            state.asked.contains(family) && !state.web.contains_key(family)
        };
        // A later choice for the same texts wins over one still on its way.
        self.fonts.borrow_mut().pending.retain(|pending| {
            pending
                .app
                .upgrade()
                .is_none_or(|other| !Rc::ptr_eq(&other, &app))
                || !pending.layers.iter().any(|id| layers.contains(id))
        });
        if waits {
            self.fonts.borrow_mut().pending.push(PendingFamily {
                family: family.to_owned(),
                app: Rc::downgrade(&app),
                layers,
            });
            return;
        }
        self.set_family_now(&app, family, &layers);
    }

    // -- the font list --------------------------------------------------------------------------

    pub(super) fn open_fonts(&mut self, y: f32) {
        self.open_font_list(PickFor::Selection, 22.0, y);
    }

    fn open_font_list(&mut self, pick_for: PickFor, x: f32, y: f32) {
        let Some(window) = self.window() else { return };
        // `listFamilyOptions()`: bundled, installed and web families, as the manager sorts them.
        let families: Vec<(String, String)> = core_font_host::process_host()
            .map(|host| {
                host.borrow()
                    .list_family_options()
                    .into_iter()
                    .filter(|option| option.source != core_font_host::FamilySource::Fallback)
                    .filter(|option| !option.family.starts_with("Pairdraw "))
                    .map(|option| (option.family, option.source.as_str().to_uppercase()))
                    .collect()
            })
            .unwrap_or_default();
        {
            let mut state = self.fonts.borrow_mut();
            state.pick_for = pick_for;
            state.families = families;
            state.query.clear();
        }
        let ui = window.global::<Fonts>();
        ui.set_query(SharedString::new());
        ui.set_x(x);
        ui.set_anchor_y(y);
        self.list_fonts();
        let (chosen, total) = {
            let state = self.fonts.borrow();
            let current = self.chosen_family(&state);
            (
                state
                    .listed
                    .iter()
                    .position(|(family, _)| *family == current),
                state.listed.len(),
            )
        };
        self.fonts.borrow_mut().highlighted = chosen;
        let most = (total as f32 * ROW_HEIGHT - LIST_HEIGHT).max(0.0);
        ui.set_scroll(-(chosen.unwrap_or(0) as f32 * ROW_HEIGHT).min(most));
        ui.set_open(true);
        self.show_font_rows();
    }

    fn chosen_family(&self, state: &FontsUiState) -> String {
        match state.pick_for {
            PickFor::Selection => self
                .window()
                .map(|window| window.global::<Panels>().get_font_family().to_string())
                .unwrap_or_default(),
            PickFor::Row(index) => state
                .replacing
                .as_ref()
                .and_then(|rows| rows.get(index))
                .map(|row| row.to_family.clone())
                .unwrap_or_default(),
        }
    }

    /// The families the search leaves: the one it names, then those it begins, then the rest.
    fn list_fonts(&self) {
        let mut state = self.fonts.borrow_mut();
        let term = state.query.trim().to_lowercase();
        let mut listed: Vec<(String, String)> = state
            .families
            .iter()
            .filter(|(family, _)| family.to_lowercase().contains(&term))
            .cloned()
            .collect();
        if !term.is_empty() {
            listed.sort_by_key(|(family, _)| {
                let family = family.to_lowercase();
                if family == term {
                    0
                } else if family.starts_with(&term) {
                    1
                } else {
                    2
                }
            });
        }
        state.listed = listed;
    }

    fn show_font_rows(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Fonts>();
        let state = self.fonts.borrow();
        let current = self.chosen_family(&state);
        let first = (-ui.get_scroll() / ROW_HEIGHT).floor().max(1.0) as usize - 1;
        let rows: Vec<FontRowData> = state
            .listed
            .iter()
            .enumerate()
            .skip(first)
            .take(11)
            .map(|(index, (family, source))| FontRowData {
                family: family.into(),
                source: source.into(),
                selected: *family == current,
                index: i32::try_from(index).unwrap_or(i32::MAX),
            })
            .collect();
        ui.set_total(i32::try_from(state.listed.len()).unwrap_or(i32::MAX));
        ui.set_highlighted(state.highlighted.map_or(-1, |at| at as i32));
        let none = state.families.is_empty();
        ui.set_empty_label(
            if none {
                text_or(
                    "panels",
                    "noLocalFontsAvailable",
                    "No local fonts available.",
                )
            } else {
                text_or("panels", "noFontsFound", "No fonts found")
            }
            .into(),
        );
        ui.set_empty_hint(
            if none {
                text_or(
                    "panels",
                    "localFontsAccessHint",
                    "Use the desktop app or Chrome/Edge to access system fonts.",
                )
            } else {
                String::new()
            }
            .into(),
        );
        sync_rows(ui.get_rows(), rows, |m| ui.set_rows(m));
    }

    fn font_query_edited(&mut self, query: &str) {
        self.fonts.borrow_mut().query = query.to_owned();
        self.list_fonts();
        {
            let mut state = self.fonts.borrow_mut();
            state.highlighted = (!state.listed.is_empty()).then_some(0);
        }
        if let Some(window) = self.window() {
            window.global::<Fonts>().set_scroll(0.0);
        }
        self.show_font_rows();
    }

    fn move_font(&mut self, step: i32) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Fonts>();
        let at = {
            let mut state = self.fonts.borrow_mut();
            if state.listed.is_empty() {
                return;
            }
            let last = state.listed.len() as i64 - 1;
            let from = state
                .highlighted
                .map_or(if step > 0 { -1 } else { last + 1 }, |at| at as i64);
            let at = (from + i64::from(step)).clamp(0, last) as usize;
            state.highlighted = Some(at);
            at
        };
        // The row stays in view.
        let top = at as f32 * ROW_HEIGHT;
        let scroll = -ui.get_scroll();
        if top < scroll {
            ui.set_scroll(-top);
        } else if top + ROW_HEIGHT > scroll + LIST_HEIGHT {
            ui.set_scroll(LIST_HEIGHT - ROW_HEIGHT - top);
        }
        self.show_font_rows();
    }

    fn hover_font(&mut self, index: i32) {
        self.fonts.borrow_mut().highlighted = usize::try_from(index).ok();
        if let Some(window) = self.window() {
            window.global::<Fonts>().set_highlighted(index);
        }
    }

    fn pick_highlighted_font(&mut self) {
        let family = {
            let state = self.fonts.borrow();
            state
                .highlighted
                .and_then(|at| state.listed.get(at))
                .map(|(family, _)| family.clone())
        };
        if let Some(family) = family {
            self.pick_font(&family);
        }
    }

    fn pick_font(&mut self, family: &str) {
        let pick_for = self.fonts.borrow().pick_for;
        self.close_fonts();
        match pick_for {
            PickFor::Selection => {
                self.choose_family(family);
                self.focus_canvas();
            }
            PickFor::Row(index) => {
                if let Some(row) = self
                    .fonts
                    .borrow_mut()
                    .replacing
                    .as_mut()
                    .and_then(|rows| rows.get_mut(index))
                {
                    family.clone_into(&mut row.to_family);
                }
                self.show_replace_rows();
            }
        }
    }

    pub(super) fn close_fonts(&mut self) {
        let Some(window) = self.window() else { return };
        window.global::<Fonts>().set_open(false);
        if self.fonts.borrow().replacing.is_none() {
            self.focus_canvas();
        }
    }

    // -- the banner -----------------------------------------------------------------------------

    fn select_affected(&mut self) {
        let mut layers: Vec<JsString> = Vec::new();
        for id in self
            .fonts
            .borrow()
            .issues
            .iter()
            .flat_map(|issue| &issue.layers)
        {
            if !layers.contains(id) {
                layers.push(id.clone());
            }
        }
        self.with_app(|app| app.editor.set_selected_ids(layers));
        self.after_panel_edit();
    }

    /// Shows that it is looking, then looks: the loading holds the window.
    fn retry_fonts(&mut self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Fonts>();
        if ui.get_retrying() {
            return;
        }
        ui.set_retrying(true);
        ui.set_retry_label(say("retrying", "Retrying…"));
        let weak = self.self_ref.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(16), move || {
            if let Some(shell) = weak.upgrade() {
                shell.borrow_mut().load_missing_fonts();
            }
        });
    }

    fn load_missing_fonts(&mut self) {
        let faces: Vec<(String, String)> = self
            .fonts
            .borrow()
            .issues
            .iter()
            .map(|issue| (issue.family.clone(), issue.style.clone()))
            .collect();
        if let Ok(host) = core_font_host::process_host() {
            let mut host = host.borrow_mut();
            for (family, style) in &faces {
                host.reset_web_font_failures(Some(family), Some(style));
                let _ = host.load_font(family, style, "");
            }
        }
        let layers: Vec<JsString> = self
            .fonts
            .borrow()
            .issues
            .iter()
            .flat_map(|issue| issue.layers.clone())
            .collect();
        self.with_app(|app| {
            let page = app.page_id.clone();
            let _ = app.render.prepare(app.document.graph(), &page);
            let _measurer = app.render.font_host().map(|host| host.install());
            let graph = app.document.graph_mut();
            for id in &layers {
                let _ = core_editor::e6::size_auto_resizing_text(graph, id, false);
            }
        });
        if let Some(window) = self.window() {
            let ui = window.global::<Fonts>();
            ui.set_retrying(false);
            ui.set_retry_label(say("retry", "Retry fonts"));
        }
        self.fonts.borrow_mut().status_key = None;
        self.after_panel_edit();
        self.refresh_fonts();
    }

    // -- Replace fonts --------------------------------------------------------------------------

    fn open_replace_fonts(&mut self) {
        let Some(app) = self.app() else { return };
        if let Some(window) = self.window() {
            window.global::<Fonts>().set_open(false);
        }
        let rows = document_fonts(&mut app.borrow_mut());
        {
            let mut state = self.fonts.borrow_mut();
            state.replacing = Some(rows);
            state.needs_choice = false;
        }
        self.show_replace_rows();
        if let Some(window) = self.window() {
            window.global::<Fonts>().set_replacing(true);
        }
    }

    fn close_replace_fonts(&mut self) {
        if self.close_over_dialog() {
            return;
        }
        self.drop_replace_fonts();
        self.focus_canvas();
    }

    pub(super) fn drop_replace_fonts(&self) {
        if self.fonts.borrow_mut().replacing.take().is_some()
            && let Some(window) = self.window()
        {
            window.global::<Fonts>().set_replacing(false);
        }
    }

    fn show_replace_rows(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Fonts>();
        let state = self.fonts.borrow();
        let rows = state
            .replacing
            .iter()
            .flatten()
            .map(|row| FontReplaceRowData {
                name: format!("{} {}", row.family, row.style).into(),
                missing: row.missing,
                layers: counted(
                    "usedByOneLayer",
                    "usedByLayers",
                    "1 layer",
                    "{count} layers",
                    row.layers,
                )
                .into(),
                chosen: row.chosen,
                family: row.to_family.as_str().into(),
                style: row.to_style.as_str().into(),
            })
            .collect();
        sync_rows(ui.get_replace_rows(), rows, |m| ui.set_replace_rows(m));
        ui.set_needs_choice(state.needs_choice);
    }

    fn toggle_replace_row(&mut self, index: usize) {
        if let Some(row) = self
            .fonts
            .borrow_mut()
            .replacing
            .as_mut()
            .and_then(|rows| rows.get_mut(index))
        {
            row.chosen = !row.chosen;
        }
        self.show_replace_rows();
    }

    /// The style menu of a row (`stylesFor`), with the style it is on.
    pub(super) fn replace_style_menu(&self, index: usize) -> Option<(Vec<String>, String)> {
        let state = self.fonts.borrow();
        let row = state.replacing.as_ref()?.get(index)?;
        let host = core_font_host::process_host().ok()?;
        let mut styles: Vec<String> = Vec::new();
        for style in state
            .faces(&host.borrow(), &row.to_family)
            .into_iter()
            .flatten()
            .map(|face| face.style)
            .chain(DEFAULT_STYLES.iter().map(|style| (*style).to_owned()))
        {
            if !styles.contains(&style) {
                styles.push(style);
            }
        }
        styles.sort_by_key(|style| style.to_lowercase());
        for other in state.replacing.iter().flatten() {
            if other.to_family == row.to_family && !styles.contains(&other.to_style) {
                styles.push(other.to_style.clone());
            }
        }
        Some((styles, row.to_style.clone()))
    }

    pub(super) fn pick_replace_style(&mut self, index: usize, style: &str) {
        if let Some(row) = self
            .fonts
            .borrow_mut()
            .replacing
            .as_mut()
            .and_then(|rows| rows.get_mut(index))
        {
            style.clone_into(&mut row.to_style);
        }
        self.show_replace_rows();
    }

    fn apply_replace_fonts(&mut self) {
        let replacements: Vec<[(String, String); 2]> = self
            .fonts
            .borrow()
            .replacing
            .iter()
            .flatten()
            .filter(|row| row.chosen && (row.to_family != row.family || row.to_style != row.style))
            .map(|row| {
                [
                    (row.family.clone(), row.style.clone()),
                    (row.to_family.clone(), row.to_style.clone()),
                ]
            })
            .collect();
        if replacements.is_empty() {
            self.fonts.borrow_mut().needs_choice = true;
            self.show_replace_rows();
            return;
        }
        let result = self.with_app(|app| replace_fonts(app, &replacements));
        if let Some(Err(error)) = result {
            self.toast(&error, super::ToastTone::Error);
        }
        self.close_replace_fonts();
        self.after_panel_edit();
    }

    pub(super) fn escape_fonts_overlay(&mut self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        if window.global::<Fonts>().get_open() {
            self.close_fonts();
            return true;
        }
        if self.fonts.borrow().replacing.is_some() {
            self.close_replace_fonts();
            return true;
        }
        false
    }
}

fn fill_issues(ui: &Fonts<'_>, issues: &[Issue]) {
    let rows = issues
        .iter()
        .map(|issue| FontIssueData {
            name: format!("{} {}", issue.family, issue.name).into(),
            substitute: issue.substitute.clone().unwrap_or_default().into(),
            note: if issue.unsupported {
                say("unsupportedFormatShort", "unsupported format")
            } else {
                SharedString::new()
            },
            layers: counted(
                "affectedLayer",
                "affectedLayerCount",
                "1 affected layer",
                "{count} affected layers",
                issue.layers.len() as f64,
            )
            .into(),
        })
        .collect();
    sync_rows(ui.get_issues(), rows, |m| ui.set_issues(m));
    ui.set_issues_label(
        counted(
            "issueFound",
            "issuesFound",
            "1 font face is unavailable or substituted",
            "{count} font faces are unavailable or substituted",
            issues.len() as f64,
        )
        .into(),
    );
}

/// `listDocumentFonts(graph)` as rows: missing fonts first, chosen and going to Inter.
fn document_fonts(app: &mut App) -> Vec<ReplaceRow> {
    use super::tools::{Value, run_tool};
    let Ok((Value::Obj(reply), _)) = run_tool(
        app,
        "list_fonts",
        js_value::JsValue::Object(js_value::JsObject::from_iter([(
            "scope",
            js_value::JsValue::string("document"),
        )])),
    ) else {
        return Vec::new();
    };
    let host = core_font_host::process_host().ok();
    let field = |fields: &[(Vec<u16>, Value)], name: &str| -> Option<Value> {
        fields
            .iter()
            .find(|(key, _)| String::from_utf16_lossy(key) == name)
            .map(|(_, value)| value.clone())
    };
    let Some(Value::Arr(fonts)) = field(&reply, "fonts") else {
        return Vec::new();
    };
    let mut rows: Vec<ReplaceRow> = fonts
        .iter()
        .filter_map(|font| {
            let Value::Obj(font) = font else { return None };
            let text = |name: &str| match field(font, name) {
                Some(Value::Str(units)) => String::from_utf16_lossy(&units),
                _ => String::new(),
            };
            let layers = match field(font, "layerCount") {
                Some(Value::Num(count)) => count,
                _ => 0.0,
            };
            let (family, style) = (text("family"), text("style"));
            // What the app has loaded, web fonts included.
            let (weight, italic) = sg_font_style::parse(&style);
            let key = sg_font_style::load_key(weight, italic);
            let missing = host.as_ref().is_none_or(|host| {
                let host = host.borrow();
                host.loaded_font_source(&family, &key).is_none()
                    && host.loaded_font_source(&family, &style).is_none()
            });
            Some(ReplaceRow {
                to_family: if missing {
                    DEFAULT_FAMILY.to_owned()
                } else {
                    family.clone()
                },
                to_style: if missing {
                    "Regular".to_owned()
                } else {
                    style.clone()
                },
                family,
                style,
                missing,
                layers,
                chosen: missing,
            })
        })
        .collect();
    rows.sort_by_key(|row| {
        (
            !row.missing,
            row.family.to_lowercase(),
            row.style.to_lowercase(),
        )
    });
    rows
}

/// `editor.replaceFonts(replacements)`: what the engine's tool changes, as one undo step.
fn replace_fonts(app: &mut App, replacements: &[[(String, String); 2]]) -> Result<(), String> {
    use js_value::{JsObject, JsValue};
    let face = |(family, style): &(String, String)| {
        JsValue::Object(JsObject::from_iter([
            ("family", JsValue::string(family)),
            ("style", JsValue::string(style)),
        ]))
    };
    let list = replacements
        .iter()
        .map(|[from, to]| {
            JsValue::Object(JsObject::from_iter([
                ("from", face(from)),
                ("to", face(to)),
            ]))
        })
        .collect();
    // The new faces are there before the text is measured in them.
    if let Ok(host) = core_font_host::process_host() {
        for [_, (family, style)] in replacements {
            let (weight, italic) = sg_font_style::parse(style);
            let key = sg_font_style::load_key(weight, italic);
            let _ = host.borrow_mut().load_font(family, &key, "");
        }
    }
    let (_, change) = super::tools::run_tool(
        app,
        "replace_fonts",
        JsValue::Object(JsObject::from_iter([(
            "replacements",
            JsValue::Array(list),
        )])),
    )?;
    let updates: Vec<(JsString, NodePatch)> = change
        .updated()
        .iter()
        .map(|update| (update.id().clone(), update.after().clone()))
        .collect();
    let label = JsString::from("Replace fonts");
    {
        let App {
            document, editor, ..
        } = app;
        let g = document.graph_mut();
        editor.revert_document_change(g, &change)?;
        editor.run_batch(g, &label, |editor, g| {
            for (id, after) in &updates {
                editor.update_node_with_undo(g, id, after, label.clone())?;
            }
            Ok(())
        })?;
    }
    let page = app.page_id.clone();
    let _ = app.render.prepare(app.document.graph(), &page);
    let _measurer = app.render.font_host().map(|host| host.install());
    for (id, _) in &updates {
        let _ = core_editor::e6::size_auto_resizing_text(app.document.graph_mut(), id, false);
    }
    Ok(())
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<Fonts>();
    macro_rules! on {
        ($hook:ident, |$shell:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            ui.$hook(move |$($arg),*| with(&|$shell| $body));
        }};
    }
    on!(on_set_feature, |shell, tag, on| shell
        .set_font_feature(&tag, on));
    on!(on_query_edited, |shell, query| shell
        .font_query_edited(&query));
    on!(on_scrolled, |shell| shell.show_font_rows());
    on!(on_hover, |shell, index| shell.hover_font(index));
    on!(on_move, |shell, step| shell.move_font(step));
    on!(on_pick, |shell, family| shell.pick_font(&family));
    on!(on_pick_highlighted, |shell| shell.pick_highlighted_font());
    on!(on_close, |shell| shell.close_fonts());
    on!(on_answers_ready, |shell| shell.font_answers());
    on!(on_select_affected, |shell| shell.select_affected());
    on!(on_retry, |shell| shell.retry_fonts());
    on!(on_open_replace, |shell| shell.open_replace_fonts());
    on!(on_close_replace, |shell| shell.close_replace_fonts());
    on!(on_toggle_row, |shell, index| shell
        .toggle_replace_row(index.max(0) as usize));
    on!(on_open_row_fonts, |shell, index, x, y| shell
        .open_font_list(PickFor::Row(index.max(0) as usize), x, y));
    on!(on_apply, |shell| shell.apply_replace_fonts());
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<Fonts>();
    ui.set_more_label(text_or("panels", "moreFontFeatures", "More font features").into());
    ui.set_search_label(text_or("panels", "searchFonts", "Search fonts…").into());
    ui.set_replace_label(say("replaceFonts", "Replace fonts"));
    ui.set_select_label(say("selectAffectedLayers", "Select layers"));
    ui.set_retry_label(say("retry", "Retry fonts"));
    ui.set_expand_label(say("expandIssues", "Show font issues"));
    ui.set_collapse_label(say("collapseIssues", "Hide font issues"));
    ui.set_no_substitute_label(say("noSubstitute", "no substitute available"));
    ui.set_replace_description(say(
        "replaceFontsDescription",
        "Swap the fonts this document uses. Missing fonts are selected; every text layer, \
         character run, and text style follows.",
    ));
    ui.set_missing_tag(say("missingFont", "Missing"));
    ui.set_replace_with_label(say("replaceWith", "Replace with"));
    ui.set_style_label(say("fontStyle", "Font style"));
    ui.set_nothing_label(say("nothingToReplace", "This document uses no fonts yet."));
    ui.set_choose_label(say(
        "chooseReplacement",
        "Choose a different font for at least one row.",
    ));
    ui.set_apply_label(say("replaceSelected", "Replace selected"));
    ui.set_cancel_label(text_or("common", "cancel", "Cancel").into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_change_keeps_the_nearest_face() {
        let face = |weight, italic| Face::standard(weight, italic);
        let faces = [face(400.0, false), face(700.0, false), face(400.0, true)];
        assert_eq!(nearest_face(&faces, 900.0, false), Some(&faces[1]));
        assert_eq!(nearest_face(&faces, 550.0, false), Some(&faces[0]));
        assert_eq!(nearest_face(&faces, 900.0, true), Some(&faces[2]));
        assert_eq!(nearest_face(&faces[..2], 700.0, true), Some(&faces[1]));
        assert_eq!(nearest_face(&[], 400.0, false), None);
    }

    #[test]
    fn features_follow_the_common_order_then_sets_then_variants() {
        let tags = |list: &[&str]| Some(list.iter().map(|tag| (*tag).to_owned()).collect());
        let first = tags(&["XXXX", "CV02", "SS03", "LIGA", "TNUM", "DLIG"]);
        assert_eq!(
            own_features(std::slice::from_ref(&first)),
            ["DLIG", "TNUM", "SS03", "CV02", "XXXX"]
        );
        assert_eq!(own_features(&[first.clone(), tags(&["TNUM"])]), ["TNUM"]);
        assert!(own_features(&[first, None]).is_empty());
    }

    #[test]
    fn inter_lists_its_gsub_features() {
        let inter = core_font_host::bundled_faces()
            .iter()
            .find(|face| face.family == "Inter")
            .expect("Inter is bundled");
        let tags = font_feature_tags(inter.data).expect("GSUB");
        assert!(tags.iter().any(|tag| tag == "TNUM"), "{tags:?}");
        assert_eq!(font_feature_tags(b"not a font"), None);
    }
}
