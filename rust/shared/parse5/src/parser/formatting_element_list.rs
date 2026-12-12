//! `dist/parser/formatting-element-list.js`: active formatting elements. Entries live in an
//! arena so the parser can hold an entry id (parse5's object identity) across mutations.

use crate::common::html_data::TagId;
use crate::common::token::Token;
use crate::tree_adapters::TreeAdapter;

const NOAH_ARK_CAPACITY: usize = 3;

/// `EntryType` (`formatting-element-list.js:3-8`).
#[derive(Clone, Debug)]
pub enum EntryKind {
    Marker,
    Element { element: usize, token: Token },
}

/// A formatting entry (`formatting-element-list.js` entry objects).
#[derive(Clone, Debug)]
pub struct FormattingEntry {
    pub kind: EntryKind,
}

/// `FormattingElementList` (`formatting-element-list.js:12-110`). `entries` is the ordered list
/// (newest first, parse5's `unshift`), holding arena ids.
#[derive(Default)]
pub struct FormattingElementList {
    pub entries: Vec<usize>,
    arena: Vec<FormattingEntry>,
    pub bookmark: Option<usize>,
}

impl FormattingElementList {
    pub fn new() -> FormattingElementList {
        FormattingElementList::default()
    }

    pub fn entry(&self, id: usize) -> &FormattingEntry {
        &self.arena[id]
    }

    pub fn entry_len(&self, id: usize) -> usize {
        match &self.arena[id].kind {
            EntryKind::Element { token, .. } => token.attrs.len(),
            EntryKind::Marker => 0,
        }
    }

    fn alloc(&mut self, kind: EntryKind) -> usize {
        self.arena.push(FormattingEntry { kind });
        self.arena.len() - 1
    }

    /// `_getNoahArkConditionCandidates` (`formatting-element-list.js:22-46`).
    fn get_noah_ark_condition_candidates<A: TreeAdapter>(
        &self,
        adapter: &A,
        new_element: usize,
        ne_attrs_len: usize,
    ) -> Vec<(usize, Vec<crate::common::token::Attr>)> {
        let mut candidates = Vec::new();
        let ne_tag_name = adapter.get_tag_name(new_element);
        let ne_namespace = adapter.get_namespace_uri(new_element);
        for (i, &id) in self.entries.iter().enumerate() {
            let EntryKind::Element { element, .. } = self.arena[id].kind else {
                break;
            };
            if adapter.get_tag_name(element) == ne_tag_name
                && adapter.get_namespace_uri(element) == ne_namespace
            {
                let attrs = adapter.get_attr_list(element);
                if attrs.len() == ne_attrs_len {
                    candidates.push((i, attrs));
                }
            }
        }
        candidates
    }

    /// `_ensureNoahArkCondition` (`formatting-element-list.js:47-74`).
    fn ensure_noah_ark_condition<A: TreeAdapter>(&mut self, adapter: &A, new_element: usize) {
        if self.entries.len() < NOAH_ARK_CAPACITY {
            return;
        }
        let ne_attrs = adapter.get_attr_list(new_element);
        let candidates =
            self.get_noah_ark_condition_candidates(adapter, new_element, ne_attrs.len());
        if candidates.len() < NOAH_ARK_CAPACITY {
            return;
        }
        let mut valid = 0usize;
        for (idx, attrs) in candidates {
            let same = attrs.iter().all(|attr| {
                ne_attrs
                    .iter()
                    .any(|ne| ne.name == attr.name && ne.value == attr.value)
            });
            if same {
                valid += 1;
                if valid >= NOAH_ARK_CAPACITY && idx < self.entries.len() {
                    self.entries.remove(idx);
                }
            }
        }
    }

    /// `insertMarker` (`formatting-element-list.js:77-79`).
    pub fn insert_marker(&mut self) {
        let id = self.alloc(EntryKind::Marker);
        self.entries.insert(0, id);
    }

    /// `pushElement` (`formatting-element-list.js:80-87`).
    pub fn push_element<A: TreeAdapter>(&mut self, adapter: &A, element: usize, token: &Token) {
        self.ensure_noah_ark_condition(adapter, element);
        let id = self.alloc(EntryKind::Element {
            element,
            token: token.clone(),
        });
        self.entries.insert(0, id);
    }

    /// `insertElementAfterBookmark` (`formatting-element-list.js:88-96`).
    pub fn insert_element_after_bookmark(&mut self, element: usize, token: &Token) {
        let id = self.alloc(EntryKind::Element {
            element,
            token: token.clone(),
        });
        let at = self
            .bookmark
            .and_then(|bookmark| self.entries.iter().position(|&entry| entry == bookmark))
            .unwrap_or(0);
        self.entries.insert(at, id);
    }

    /// `removeEntry` (`formatting-element-list.js:97-102`).
    pub fn remove_entry(&mut self, id: usize) {
        if let Some(at) = self.entries.iter().position(|&entry| entry == id) {
            self.entries.remove(at);
        }
    }

    /// `clearToLastMarker` (`formatting-element-list.js:107-115`).
    pub fn clear_to_last_marker(&mut self) {
        let marker_idx = self
            .entries
            .iter()
            .position(|&id| matches!(self.arena[id].kind, EntryKind::Marker));
        match marker_idx {
            None => self.entries.clear(),
            Some(idx) => {
                self.entries.drain(..=idx);
            }
        }
    }

    /// `getElementEntryInScopeWithTagName` (`formatting-element-list.js:117-124`).
    pub fn get_element_entry_in_scope_with_tag_name<A: TreeAdapter>(
        &self,
        adapter: &A,
        tag_name: TagId,
    ) -> Option<usize> {
        for &id in &self.entries {
            match &self.arena[id].kind {
                EntryKind::Marker => return None,
                EntryKind::Element { element, .. } => {
                    if adapter.get_tag_name(*element)
                        == crate::common::html_data::TAG_NAMES[tag_name as usize]
                    {
                        return Some(id);
                    }
                }
            }
        }
        None
    }

    /// `getElementEntry` (`formatting-element-list.js:125-128`).
    pub fn get_element_entry(&self, element: usize) -> Option<usize> {
        self.entries.iter().copied().find(|&id| {
            matches!(&self.arena[id].kind, EntryKind::Element { element: at, .. } if *at == element)
        })
    }

    pub fn set_element_of(&mut self, id: usize, element: usize) {
        if let EntryKind::Element { element: at, .. } = &mut self.arena[id].kind {
            *at = element;
        }
    }

    pub fn element_of(&self, id: usize) -> Option<usize> {
        match &self.arena[id].kind {
            EntryKind::Element { element, .. } => Some(*element),
            EntryKind::Marker => None,
        }
    }
}
