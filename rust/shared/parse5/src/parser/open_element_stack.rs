//! `dist/parser/open-element-stack.js`: the stack of open elements, with the adapter passed in
//! where parse5 reads tag names and namespaces through `treeAdapter`.

use crate::common::html::ns;
use crate::common::html_data::{NUMBERED_HEADERS, TagId};
use crate::tree_adapters::TreeAdapter;

/// `IMPLICIT_END_TAG_REQUIRED` (`open-element-stack.js:3`).
const IMPLICIT_END_TAG_REQUIRED: &[TagId] = &[
    TagId::Dd,
    TagId::Dt,
    TagId::Li,
    TagId::Optgroup,
    TagId::Option,
    TagId::P,
    TagId::Rb,
    TagId::Rp,
    TagId::Rt,
    TagId::Rtc,
];

/// `IMPLICIT_END_TAG_REQUIRED_THOROUGHLY` (`open-element-stack.js:4-15`).
const IMPLICIT_END_TAG_REQUIRED_THOROUGHLY: &[TagId] = &[
    TagId::Dd,
    TagId::Dt,
    TagId::Li,
    TagId::Optgroup,
    TagId::Option,
    TagId::P,
    TagId::Rb,
    TagId::Rp,
    TagId::Rt,
    TagId::Rtc,
    TagId::Caption,
    TagId::Colgroup,
    TagId::Tbody,
    TagId::Td,
    TagId::Tfoot,
    TagId::Th,
    TagId::Thead,
    TagId::Tr,
];

/// `SCOPING_ELEMENTS_HTML` (`open-element-stack.js:16-26`).
pub const SCOPING_ELEMENTS_HTML: &[TagId] = &[
    TagId::Applet,
    TagId::Caption,
    TagId::Html,
    TagId::Marquee,
    TagId::Object,
    TagId::Table,
    TagId::Td,
    TagId::Template,
    TagId::Th,
];

/// `SCOPING_ELEMENTS_HTML_LIST` (`open-element-stack.js:27`).
pub const SCOPING_ELEMENTS_HTML_LIST: &[TagId] = &[
    TagId::Applet,
    TagId::Caption,
    TagId::Html,
    TagId::Marquee,
    TagId::Object,
    TagId::Table,
    TagId::Td,
    TagId::Template,
    TagId::Th,
    TagId::Ol,
    TagId::Ul,
];

/// `SCOPING_ELEMENTS_HTML_BUTTON` (`open-element-stack.js:28`).
pub const SCOPING_ELEMENTS_HTML_BUTTON: &[TagId] = &[
    TagId::Applet,
    TagId::Caption,
    TagId::Html,
    TagId::Marquee,
    TagId::Object,
    TagId::Table,
    TagId::Td,
    TagId::Template,
    TagId::Th,
    TagId::Button,
];

const SCOPING_ELEMENTS_MATHML: &[TagId] = &[
    TagId::AnnotationXml,
    TagId::Mi,
    TagId::Mn,
    TagId::Mo,
    TagId::Ms,
    TagId::Mtext,
];

const SCOPING_ELEMENTS_SVG: &[TagId] = &[TagId::Desc, TagId::ForeignObject, TagId::Title];

const TABLE_ROW_CONTEXT: &[TagId] = &[TagId::Tr, TagId::Template, TagId::Html];
const TABLE_BODY_CONTEXT: &[TagId] = &[
    TagId::Tbody,
    TagId::Tfoot,
    TagId::Thead,
    TagId::Template,
    TagId::Html,
];
const TABLE_CONTEXT: &[TagId] = &[TagId::Table, TagId::Template, TagId::Html];
const TABLE_CELLS: &[TagId] = &[TagId::Td, TagId::Th];

/// `OpenElementStack` (`open-element-stack.js:33-324`). The tree adapter's `onItemPush`/
/// `onItemPop` hooks are not part of our `TreeAdapter`; they only feed source locations.
pub struct OpenElementStack {
    pub items: Vec<usize>,
    pub tag_ids: Vec<TagId>,
    pub stack_top: isize,
    pub tmpl_count: usize,
    pub current_tag_id: TagId,
    pub current: usize,
}

impl OpenElementStack {
    pub fn new(document: usize) -> OpenElementStack {
        OpenElementStack {
            items: Vec::new(),
            tag_ids: Vec::new(),
            stack_top: -1,
            tmpl_count: 0,
            current_tag_id: TagId::Unknown,
            current: document,
        }
    }

    fn index_of(&self, element: usize) -> isize {
        if self.stack_top < 0 {
            return -1;
        }
        for at in (0..=self.stack_top as usize).rev() {
            if self.items.get(at) == Some(&element) {
                return at as isize;
            }
        }
        -1
    }

    fn is_in_template<A: TreeAdapter>(&self, adapter: &A) -> bool {
        self.current_tag_id == TagId::Template
            && adapter.get_namespace_uri(self.current) == ns::HTML
    }

    fn update_current_element(&mut self) {
        if self.stack_top >= 0 {
            self.current = self.items[self.stack_top as usize];
            self.current_tag_id = self.tag_ids[self.stack_top as usize];
        } else {
            self.current = 0;
            self.current_tag_id = TagId::Unknown;
        }
    }

    pub fn push<A: TreeAdapter>(&mut self, adapter: &A, element: usize, tag_id: TagId) {
        self.stack_top += 1;
        self.items.truncate(self.stack_top as usize);
        self.tag_ids.truncate(self.stack_top as usize);
        self.items.push(element);
        self.tag_ids.push(tag_id);
        self.current = element;
        self.current_tag_id = tag_id;
        if self.is_in_template(adapter) {
            self.tmpl_count += 1;
        }
    }

    pub fn pop<A: TreeAdapter>(&mut self, adapter: &A) -> usize {
        let popped = self.current;
        if self.tmpl_count > 0 && self.is_in_template(adapter) {
            self.tmpl_count -= 1;
        }
        self.stack_top -= 1;
        if self.stack_top >= 0 {
            self.current = self.items[self.stack_top as usize];
            self.current_tag_id = self.tag_ids[self.stack_top as usize];
        }
        popped
    }

    pub fn replace(&mut self, old_element: usize, new_element: usize) {
        let idx = self.index_of(old_element);
        if idx >= 0 {
            self.items[idx as usize] = new_element;
            if idx == self.stack_top {
                self.current = new_element;
            }
        }
    }

    pub fn insert_after<A: TreeAdapter>(
        &mut self,
        _adapter: &A,
        reference_element: usize,
        new_element: usize,
        new_element_id: TagId,
    ) {
        let insertion_idx = (self.index_of(reference_element) + 1) as usize;
        self.items.insert(insertion_idx, new_element);
        self.tag_ids.insert(insertion_idx, new_element_id);
        self.stack_top += 1;
        self.update_current_element();
    }

    pub fn pop_until_tag_name_popped<A: TreeAdapter>(&mut self, adapter: &A, tag_name: TagId) {
        // `tagIDs.lastIndexOf(tagName, targetIdx - 1)` over the live stack.
        let mut target_idx = self.stack_top + 1;
        loop {
            let limit = target_idx - 1;
            let mut found: isize = -1;
            let mut at = limit.min(self.stack_top);
            while at >= 0 {
                if self.tag_ids[at as usize] == tag_name {
                    found = at;
                    break;
                }
                at -= 1;
            }
            target_idx = found;
            if !(target_idx > 0
                && adapter.get_namespace_uri(self.items[target_idx as usize]) != ns::HTML)
            {
                break;
            }
        }
        self.shorten_to_length(adapter, target_idx.max(0) as usize);
    }

    pub fn shorten_to_length<A: TreeAdapter>(&mut self, adapter: &A, idx: usize) {
        while self.stack_top >= idx as isize {
            let popped = self.current;
            if self.tmpl_count > 0 && self.is_in_template(adapter) {
                self.tmpl_count -= 1;
            }
            self.stack_top -= 1;
            if self.stack_top >= 0 {
                self.current = self.items[self.stack_top as usize];
                self.current_tag_id = self.tag_ids[self.stack_top as usize];
            }
            let _ = popped;
        }
    }

    pub fn pop_until_element_popped<A: TreeAdapter>(&mut self, adapter: &A, element: usize) {
        let idx = self.index_of(element);
        self.shorten_to_length(adapter, idx.max(0) as usize);
    }

    pub fn pop_until_popped<A: TreeAdapter>(
        &mut self,
        adapter: &A,
        tag_names: &[TagId],
        target_ns: &str,
    ) {
        let idx = self.index_of_tag_names(adapter, tag_names, target_ns);
        self.shorten_to_length(adapter, idx.max(0) as usize);
    }

    pub fn pop_until_numbered_header_popped<A: TreeAdapter>(&mut self, adapter: &A) {
        self.pop_until_popped(adapter, NUMBERED_HEADERS, ns::HTML);
    }

    pub fn pop_until_table_cell_popped<A: TreeAdapter>(&mut self, adapter: &A) {
        self.pop_until_popped(adapter, TABLE_CELLS, ns::HTML);
    }

    pub fn pop_all_up_to_html_element<A: TreeAdapter>(&mut self, adapter: &A) {
        self.tmpl_count = 0;
        self.shorten_to_length(adapter, 1);
    }

    fn index_of_tag_names<A: TreeAdapter>(
        &self,
        adapter: &A,
        tag_names: &[TagId],
        namespace: &str,
    ) -> isize {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            if tag_names.contains(&self.tag_ids[index])
                && adapter.get_namespace_uri(self.items[index]) == namespace
            {
                return at;
            }
        }
        -1
    }

    pub fn clear_back_to<A: TreeAdapter>(
        &mut self,
        adapter: &A,
        tag_names: &[TagId],
        target_ns: &str,
    ) {
        let idx = self.index_of_tag_names(adapter, tag_names, target_ns);
        self.shorten_to_length(adapter, (idx + 1).max(0) as usize);
    }

    pub fn clear_back_to_table_context<A: TreeAdapter>(&mut self, adapter: &A) {
        self.clear_back_to(adapter, TABLE_CONTEXT, ns::HTML);
    }

    pub fn clear_back_to_table_body_context<A: TreeAdapter>(&mut self, adapter: &A) {
        self.clear_back_to(adapter, TABLE_BODY_CONTEXT, ns::HTML);
    }

    pub fn clear_back_to_table_row_context<A: TreeAdapter>(&mut self, adapter: &A) {
        self.clear_back_to(adapter, TABLE_ROW_CONTEXT, ns::HTML);
    }

    pub fn remove<A: TreeAdapter>(&mut self, adapter: &A, element: usize) {
        let idx = self.index_of(element);
        if idx >= 0 {
            if idx == self.stack_top {
                self.pop(adapter);
            } else {
                self.items.remove(idx as usize);
                self.tag_ids.remove(idx as usize);
                self.stack_top -= 1;
                self.update_current_element();
            }
        }
    }

    /// `tryPeekProperlyNestedBodyElement` (`open-element-stack.js:250-253`).
    pub fn try_peek_properly_nested_body_element(&self) -> Option<usize> {
        (self.stack_top >= 1 && self.tag_ids[1] == TagId::Body).then(|| self.items[1])
    }

    pub fn contains(&self, element: usize) -> bool {
        self.index_of(element) > -1
    }

    pub fn get_common_ancestor(&self, element: usize) -> Option<usize> {
        let element_idx = self.index_of(element) - 1;
        (element_idx >= 0).then(|| self.items[element_idx as usize])
    }

    pub fn is_root_html_element_current(&self) -> bool {
        self.stack_top == 0 && self.tag_ids[0] == TagId::Html
    }

    #[allow(clippy::collapsible_match)]
    pub fn has_in_dynamic_scope<A: TreeAdapter>(
        &self,
        adapter: &A,
        tag_name: TagId,
        html_scope: &[TagId],
    ) -> bool {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            let tn = self.tag_ids[index];
            match adapter.get_namespace_uri(self.items[index]).as_str() {
                ns::HTML => {
                    if tn == tag_name {
                        return true;
                    }
                    if html_scope.contains(&tn) {
                        return false;
                    }
                }
                ns::SVG => {
                    if SCOPING_ELEMENTS_SVG.contains(&tn) {
                        return false;
                    }
                }
                ns::MATHML => {
                    if SCOPING_ELEMENTS_MATHML.contains(&tn) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    pub fn has_in_scope<A: TreeAdapter>(&self, adapter: &A, tag_name: TagId) -> bool {
        self.has_in_dynamic_scope(adapter, tag_name, SCOPING_ELEMENTS_HTML)
    }

    pub fn has_in_list_item_scope<A: TreeAdapter>(&self, adapter: &A, tag_name: TagId) -> bool {
        self.has_in_dynamic_scope(adapter, tag_name, SCOPING_ELEMENTS_HTML_LIST)
    }

    pub fn has_in_button_scope<A: TreeAdapter>(&self, adapter: &A, tag_name: TagId) -> bool {
        self.has_in_dynamic_scope(adapter, tag_name, SCOPING_ELEMENTS_HTML_BUTTON)
    }

    #[allow(clippy::collapsible_match)]
    pub fn has_numbered_header_in_scope<A: TreeAdapter>(&self, adapter: &A) -> bool {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            let tn = self.tag_ids[index];
            match adapter.get_namespace_uri(self.items[index]).as_str() {
                ns::HTML => {
                    if NUMBERED_HEADERS.contains(&tn) {
                        return true;
                    }
                    if SCOPING_ELEMENTS_HTML.contains(&tn) {
                        return false;
                    }
                }
                ns::SVG => {
                    if SCOPING_ELEMENTS_SVG.contains(&tn) {
                        return false;
                    }
                }
                ns::MATHML => {
                    if SCOPING_ELEMENTS_MATHML.contains(&tn) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    pub fn has_in_table_scope<A: TreeAdapter>(&self, adapter: &A, tag_name: TagId) -> bool {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            if adapter.get_namespace_uri(self.items[index]) != ns::HTML {
                continue;
            }
            let tn = self.tag_ids[index];
            if tn == tag_name {
                return true;
            }
            if tn == TagId::Table || tn == TagId::Html {
                return false;
            }
        }
        true
    }

    pub fn has_table_body_context_in_table_scope<A: TreeAdapter>(&self, adapter: &A) -> bool {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            if adapter.get_namespace_uri(self.items[index]) != ns::HTML {
                continue;
            }
            match self.tag_ids[index] {
                TagId::Tbody | TagId::Thead | TagId::Tfoot => return true,
                TagId::Table | TagId::Html => return false,
                _ => {}
            }
        }
        true
    }

    pub fn has_in_select_scope<A: TreeAdapter>(&self, adapter: &A, tag_name: TagId) -> bool {
        for at in (0..=self.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            if adapter.get_namespace_uri(self.items[index]) != ns::HTML {
                continue;
            }
            match self.tag_ids[index] {
                tn if tn == tag_name => return true,
                TagId::Option | TagId::Optgroup => {}
                _ => return false,
            }
        }
        true
    }

    pub fn generate_implied_end_tags<A: TreeAdapter>(&mut self, adapter: &A) {
        while self.current_tag_id != TagId::Unknown
            && IMPLICIT_END_TAG_REQUIRED.contains(&self.current_tag_id)
        {
            self.pop(adapter);
        }
    }

    pub fn generate_implied_end_tags_thoroughly<A: TreeAdapter>(&mut self, adapter: &A) {
        while self.current_tag_id != TagId::Unknown
            && IMPLICIT_END_TAG_REQUIRED_THOROUGHLY.contains(&self.current_tag_id)
        {
            self.pop(adapter);
        }
    }

    pub fn generate_implied_end_tags_with_exclusion<A: TreeAdapter>(
        &mut self,
        adapter: &A,
        exclusion_id: TagId,
    ) {
        while self.current_tag_id != TagId::Unknown
            && self.current_tag_id != exclusion_id
            && IMPLICIT_END_TAG_REQUIRED_THOROUGHLY.contains(&self.current_tag_id)
        {
            self.pop(adapter);
        }
    }
}
