//! The searchable list beside or under a control (`AppPicker.vue`): components with their
//! pictures, properties, variables and behaviours.

use crate::shell::language::tr;
use std::collections::HashMap;
use std::time::Duration;

use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};

use super::slots::Candidate;
use super::{BESIDE, View, behaviour, instance, js, links, node_id, parent_id, parts, slots};
use crate::shell::Shell;
use crate::shell::panels::icon;
use crate::{Comp, CompItem};

/// Pictures drawn before the list shows, and in each pass after that.
const PICTURES: usize = 12;
/// A picture's edge: the 32px tile on a screen with two pixels to a point.
const PICTURE_SIZE: f64 = 64.0;
/// The panel's largest height, its heading with the search field, and the heights of a line.
const MAX_HEIGHT: f32 = 440.0;
const HEAD: f32 = 90.0;
const GROUP: f32 = 24.0;
/// How wide the picker is (`CompPicker`).
pub(super) const WIDTH: f32 = 280.0;
const GROUP_GAP: f32 = 8.0;

/// One choice.
#[derive(Clone)]
pub(super) struct Item {
    pub(super) value: String,
    pub(super) label: String,
    pub(super) description: String,
    pub(super) trailing: String,
    pub(super) group: Option<String>,
    /// The glyph's name and tone.
    pub(super) icon: Option<(&'static str, i32)>,
    pub(super) enabled: bool,
}

impl Item {
    pub(super) fn new(value: String, label: String) -> Self {
        Self {
            value,
            label,
            description: String::new(),
            trailing: String::new(),
            group: None,
            icon: None,
            enabled: true,
        }
    }
}

/// The open list.
pub(super) struct Open {
    id: String,
    items: Vec<Item>,
    current: Option<String>,
    compact: bool,
    /// Its choices are components, shown with their picture.
    pictures: bool,
    /// The lines on show: an item, or `None` for a group's name.
    shown: Vec<Option<usize>>,
}

/// What a list is opened with.
struct Spec {
    title: String,
    search: &'static str,
    empty: &'static str,
    compact: bool,
    pictures: bool,
    below: bool,
    items: Vec<Item>,
    current: Option<String>,
    footer: Vec<crate::CompMenuItem>,
}

impl Spec {
    fn new(title: impl Into<String>, items: Vec<Item>) -> Self {
        Self {
            title: title.into(),
            search: tr("panels", "searchInstances", "Search components"),
            empty: tr("panels", "noInstancesFound", "No components found"),
            compact: false,
            pictures: false,
            below: false,
            items,
            current: None,
            footer: Vec::new(),
        }
    }
}

fn candidate_item(candidate: Candidate, group: Option<&str>) -> Item {
    let mut item = Item::new(candidate.id.spelled(), candidate.name);
    item.description = candidate.source;
    item.group = group.map(str::to_owned);
    item.icon = Some(("component", 0));
    item
}

fn group_name(preferred: bool) -> &'static str {
    if preferred {
        tr("panels", "preferredInstances", "Preferred")
    } else {
        tr("panels", "allInstances", "All components")
    }
}

fn spec(view: &View<'_>, id: &str) -> Option<Spec> {
    let (verb, args) = parts(id);
    match (verb, args.as_slice()) {
        ("prop", [scope, property]) => {
            let (title, options, current) = instance::property_swaps(view, scope, property)?;
            let any = options.iter().any(|option| option.preferred);
            let items = options
                .into_iter()
                .map(|option| {
                    let mut item = Item::new(option.id.spelled(), option.label);
                    item.group = any.then(|| group_name(option.preferred).to_owned());
                    item
                })
                .collect();
            let mut spec = Spec::new(title, items);
            spec.compact = true;
            spec.current = current.map(|id| id.spelled());
            Some(spec)
        }
        ("swap", _) => {
            let node = view.single()?;
            let main = view.graph.instance_main_component(&node_id(node));
            let parent = parent_id(node);
            let items = instance::swap_options(view.graph, &[], main.as_ref(), &[])
                .into_iter()
                .map(|option| {
                    let fits = parent
                        .is_none_or(|parent| view.graph.can_create_instance(&option.id, parent));
                    let mut item = Item::new(option.id.spelled(), option.label);
                    item.enabled = !option.missing && fits;
                    item.icon = Some(("component", 0));
                    item
                })
                .collect();
            let mut spec = Spec::new(tr("panels", "swapInstance", "Swap instance"), items);
            spec.current = main.map(|id| id.spelled());
            Some(spec)
        }
        ("slot-add", [frame, property]) => {
            let (candidates, only) = slots::addable(view, frame, property)?;
            let items = candidates
                .into_iter()
                .filter(|candidate| candidate.preferred || !only)
                .map(|candidate| {
                    let group = (!only).then(|| group_name(candidate.preferred));
                    candidate_item(candidate, group)
                })
                .collect();
            let mut spec = Spec::new(tr("panels", "addInstances", "Add instances"), items);
            spec.pictures = true;
            Some(spec)
        }
        ("slot-prefer", [property]) => {
            let items = slots::preferable(view, property)?
                .into_iter()
                .map(|candidate| candidate_item(candidate, None))
                .collect();
            let mut spec = Spec::new(
                tr("panels", "addPreferredInstances", "Add preferred instances"),
                items,
            );
            spec.pictures = true;
            Some(spec)
        }
        ("behaviour-add", _) => {
            let items = behaviour::kinds()
                .iter()
                .map(|(id, label, description)| {
                    let mut item = Item::new((*id).to_owned(), (*label).to_owned());
                    (*description).clone_into(&mut item.description);
                    item.icon = Some(("mouse-pointer-click", 1));
                    item
                })
                .collect();
            let mut spec = Spec::new(tr("panels", "addBehaviour", "Add behaviour"), items);
            spec.search = tr("panels", "searchBehaviours", "Search behaviours");
            spec.empty = tr("panels", "noBehavioursFound", "No behaviours found");
            Some(spec)
        }
        ("behaviour", [type_, row]) => {
            let bindable = behaviour::bindable(view, type_, row)?;
            let mut spec = Spec::new(bindable.label, bindable.items);
            spec.search = tr("panels", "searchComponentProperties", "Search properties");
            spec.empty = bindable.empty;
            spec.compact = true;
            spec.current = bindable.current;
            spec.footer = bindable
                .create
                .map(|(id, label)| super::menu_item(id, &label, "plus"))
                .into_iter()
                .collect();
            Some(spec)
        }
        ("link", [field]) => {
            let sources = links::sources(view, field)?;
            let mut spec = Spec::new(sources.title, sources.items);
            spec.search = tr("common", "search", "Search…");
            spec.empty = tr("panels", "noVariablesFound", "No variables found");
            spec.compact = true;
            spec.below = true;
            spec.current = sources.current;
            spec.footer = sources.footer;
            Some(spec)
        }
        _ => None,
    }
}

/// The items a search finds, group by group in the order the groups first appear; a group's
/// name is a line of its own.
fn arrange(items: &[Item], query: &str) -> Vec<Option<usize>> {
    let query = query.trim();
    let found: Vec<usize> = if query.is_empty() {
        (0..items.len()).collect()
    } else {
        let records: Vec<crate::fuzzy::Record<'_>> = items
            .iter()
            .map(|item| crate::fuzzy::Record {
                fields: vec![
                    vec![item.label.as_str()],
                    vec![item.description.as_str()],
                    vec![item.group.as_deref().unwrap_or_default()],
                ],
            })
            .collect();
        crate::fuzzy::fuzzy_search(&records, query)
    };
    let mut groups: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
    for index in found {
        let group = items[index].group.as_deref();
        match groups.iter_mut().find(|(held, _)| *held == group) {
            Some((_, list)) => list.push(index),
            None => groups.push((group, vec![index])),
        }
    }
    let mut lines = Vec::new();
    for (group, list) in groups {
        if group.is_some() {
            lines.push(None);
        }
        lines.extend(list.into_iter().map(Some));
    }
    lines
}

impl Open {
    /// The line above which `index` starts, and its height.
    fn place(&self, index: usize) -> (f32, f32) {
        let mut top = 0.0;
        for (at, line) in self.shown.iter().enumerate() {
            let height = match line {
                Some(_) if self.compact => 34.0,
                Some(_) => 48.0,
                None if at == 0 => GROUP,
                None => GROUP + GROUP_GAP,
            };
            if at == index {
                return (top, height);
            }
            top += height;
        }
        (top, 0.0)
    }

    fn usable(&self, index: usize) -> bool {
        self.shown
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|item| self.items[item].enabled)
    }

    fn lines(&self, pictures: &HashMap<String, slint::Image>) -> Vec<CompItem> {
        self.shown
            .iter()
            .enumerate()
            .map(|(at, line)| {
                let Some(item) = line.map(|index| &self.items[index]) else {
                    let group = self.shown.get(at + 1).copied().flatten();
                    return CompItem {
                        group: true,
                        label: group
                            .and_then(|index| self.items[index].group.as_deref())
                            .unwrap_or_default()
                            .into(),
                        ..CompItem::default()
                    };
                };
                CompItem {
                    group: false,
                    label: item.label.as_str().into(),
                    description: item.description.as_str().into(),
                    trailing: item.trailing.as_str().into(),
                    icon: item.icon.map(|(name, _)| icon(name)).unwrap_or_default(),
                    has_icon: item.icon.is_some(),
                    tone: item.icon.map_or(0, |(_, tone)| tone),
                    thumbnail: pictures.get(&item.value).cloned().unwrap_or_default(),
                    selected: self.current.as_ref() == Some(&item.value),
                    enabled: item.enabled,
                }
            })
            .collect()
    }
}

impl Shell {
    pub(super) fn comp_open_picker(&self, id: &str, x: f32, y: f32, width: f32, height: f32) {
        let Some(window) = self.window() else { return };
        let Some(spec) = self.comp_read(|view, _| spec(view, id)) else {
            return;
        };
        let comp = window.global::<Comp>();
        comp.set_picker_title(spec.title.into());
        comp.set_picker_search(spec.search.into());
        comp.set_picker_empty(spec.empty.into());
        comp.set_picker_compact(spec.compact);
        comp.set_picker_footer(ModelRc::new(VecModel::from(spec.footer)));
        if spec.below {
            comp.set_picker_x(x + width - WIDTH);
            comp.set_picker_y(y + height + BESIDE);
        } else {
            comp.set_picker_x(self.beside(x, width, WIDTH));
            comp.set_picker_y(y);
        }
        self.components.borrow_mut().picker = Some(Open {
            id: id.to_owned(),
            items: spec.items,
            current: spec.current,
            compact: spec.compact,
            pictures: spec.pictures,
            shown: Vec::new(),
        });
        self.comp_picker_search("");
        comp.set_opened(id.into());
        comp.set_picker_open(true);
    }

    /// Lists what a search finds, the first usable choice in focus.
    pub(super) fn comp_picker_search(&self, query: &str) {
        let Some(window) = self.window() else { return };
        let comp = window.global::<Comp>();
        {
            let mut state = self.components.borrow_mut();
            let Some(open) = state.picker.as_mut() else {
                return;
            };
            open.shown = arrange(&open.items, query);
        }
        self.comp_draw_pictures();
        let state = self.components.borrow();
        let Some(open) = &state.picker else { return };
        comp.set_picker_query(query.into());
        comp.set_picker_items(ModelRc::new(VecModel::from(open.lines(&state.thumbnails))));
        comp.set_picker_height(open.place(open.shown.len()).0);
        comp.set_picker_scroll(0.0);
        let first = (0..open.shown.len()).find(|index| open.usable(*index));
        comp.set_picker_current(
            first
                .and_then(|index| i32::try_from(index).ok())
                .unwrap_or(-1),
        );
    }

    /// Draws the next pictures the list still needs, and the rest a little later.
    fn comp_draw_pictures(&self) {
        let missing: Vec<String> = {
            let state = self.components.borrow();
            let Some(open) = state.picker.as_ref().filter(|open| open.pictures) else {
                return;
            };
            open.shown
                .iter()
                .flatten()
                .map(|index| &open.items[*index].value)
                .filter(|value| !state.thumbnails.contains_key(*value))
                .cloned()
                .collect()
        };
        if missing.is_empty() {
            return;
        }
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let mut state = self.components.borrow_mut();
        for id in missing.iter().take(PICTURES) {
            let picture = crate::shell::u9::render_node_thumbnail(
                app.document.graph(),
                &js(id),
                PICTURE_SIZE,
                None,
            );
            state
                .thumbnails
                .insert(id.clone(), picture.unwrap_or_default());
        }
        if missing.len() > PICTURES {
            let shell = state.shell.clone();
            slint::Timer::single_shot(Duration::from_millis(16), move || {
                if let Some(shell) = shell.upgrade()
                    && let Ok(shell) = shell.try_borrow()
                {
                    shell.comp_draw_pictures();
                    shell.comp_show_pictures();
                }
            });
        }
    }

    /// Puts pictures drawn after the list opened in their lines.
    fn comp_show_pictures(&self) {
        let Some(window) = self.window() else { return };
        let state = self.components.borrow();
        let Some(open) = &state.picker else { return };
        let model = window.global::<Comp>().get_picker_items();
        for (index, line) in open.lines(&state.thumbnails).into_iter().enumerate() {
            if model.row_data(index).as_ref() != Some(&line) {
                model.set_row_data(index, line);
            }
        }
    }

    /// Moves the focus in the list with an arrow key, and keeps it in view.
    pub(super) fn comp_picker_step(&self, down: bool) {
        let Some(window) = self.window() else { return };
        let comp = window.global::<Comp>();
        let state = self.components.borrow();
        let Some(open) = &state.picker else { return };
        let at = usize::try_from(comp.get_picker_current()).ok();
        let next = if down {
            (at.map_or(0, |at| at + 1)..open.shown.len()).find(|index| open.usable(*index))
        } else {
            (0..at.unwrap_or(0)).rev().find(|index| open.usable(*index))
        };
        let Some(next) = next else { return };
        comp.set_picker_current(i32::try_from(next).unwrap_or(-1));
        let (top, height) = open.place(next);
        let actions = comp.get_picker_footer().row_count() as f32;
        let footer = if actions > 0.0 {
            14.0 + 34.0 * actions
        } else {
            0.0
        };
        let content = comp.get_picker_height() + 8.0;
        let room = (HEAD + content + footer).min(MAX_HEIGHT) - HEAD - footer;
        let scrolled = -comp.get_picker_scroll();
        if top < scrolled {
            comp.set_picker_scroll(-top);
        } else if top + height > scrolled + room {
            comp.set_picker_scroll(room - top - height);
        }
    }

    pub(super) fn comp_picker_accept(&mut self) {
        if let Some(window) = self.window() {
            let current = window.global::<Comp>().get_picker_current();
            self.comp_picker_pick(current);
        }
    }

    /// Whether a list was open.
    pub(super) fn comp_close_picker(&self) -> bool {
        let open = self.components.borrow_mut().picker.take().is_some();
        if let Some(window) = self.window() {
            let comp = window.global::<Comp>();
            comp.set_opened("".into());
            comp.set_picker_open(false);
        }
        if open {
            self.focus_canvas();
        }
        open
    }

    pub(super) fn comp_picker_pick(&mut self, index: i32) {
        let picked = usize::try_from(index).ok().and_then(|index| {
            let state = self.components.borrow();
            let open = state.picker.as_ref().filter(|open| open.usable(index))?;
            let item = open.shown.get(index).copied().flatten()?;
            Some((
                open.id.clone(),
                open.items[item].value.clone(),
                open.current.clone(),
            ))
        });
        let Some((id, value, current)) = picked else {
            return;
        };
        self.comp_close_picker();
        let (verb, args) = parts(&id);
        match (verb, args.as_slice()) {
            ("prop", [scope, property]) => self.comp_set_property(scope, property, &value),
            ("swap", _) => {
                if let Some(node) = self
                    .comp_node()
                    .filter(|_| current.as_ref() != Some(&value))
                {
                    self.comp_edit(|editor, graph| editor.swap_instance(graph, &node, &js(&value)));
                }
            }
            ("slot-add", [frame, _]) => {
                self.comp_edit(|editor, graph| {
                    editor.add_instance_to_slot(graph, &js(frame), &js(&value))
                });
            }
            ("slot-prefer", [property]) => self.comp_prefer(property, &value, true),
            ("behaviour-add", _) => self.comp_add_behaviour(&value),
            ("behaviour", [type_, row]) => self.comp_bind_behaviour(type_, row, &value),
            ("link", [field]) => self.comp_link(field, &value),
            _ => return,
        }
        self.after_panel_edit();
    }

    /// An action under the list.
    pub(super) fn comp_picker_action(&mut self, id: &str) {
        self.comp_close_picker();
        let (verb, args) = parts(id);
        match (verb, args.as_slice()) {
            ("link-create", [field]) => self.comp_expose_field(field),
            ("detach-variable", [field]) => self.comp_detach_variable(field),
            ("behaviour-create", [type_, row]) => self.comp_create_for(type_, row),
            _ => return,
        }
        self.after_panel_edit();
    }
}

#[cfg(test)]
mod tests {
    use super::{Item, arrange};

    fn item(label: &str, group: Option<&str>) -> Item {
        let mut item = Item::new(label.to_owned(), label.to_owned());
        item.group = group.map(str::to_owned);
        item
    }

    #[test]
    fn a_group_name_comes_before_its_items() {
        let items = [
            item("Heart", Some("Preferred")),
            item("Star", Some("All components")),
        ];
        assert_eq!(arrange(&items, ""), [None, Some(0), None, Some(1)]);
        assert_eq!(arrange(&items, " star "), [None, Some(1)]);
        assert!(arrange(&items, "zzz").is_empty());
    }

    #[test]
    fn items_without_a_group_have_no_name_above_them() {
        assert_eq!(arrange(&[item("Label", None)], ""), [Some(0)]);
    }
}
