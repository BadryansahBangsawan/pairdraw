//! `dist/parser/index.js`: the tree builder, line for line. Parse errors and source locations
//! do not affect the tree and are not kept.

pub mod formatting_element_list;
pub mod modes;
pub mod open_element_stack;

use crate::common::html::{
    DocumentMode, attrs, get_tag_id, has_unescaped_text, is_special_element, ns,
};
use crate::common::html_data::TagId;
use crate::common::token::{Token, TokenType, get_token_attr};
use crate::tokenizer::{Control, State, TokenHandler, Tokenizer};
use crate::tree_adapters::TreeAdapter;
use crate::tree_adapters::default::{Arena, Node};

use formatting_element_list::{EntryKind, FormattingElementList};
use open_element_stack::OpenElementStack;

/// `InsertionMode` (`parser/index.js:17-42`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionMode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    InHeadNoScript,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableText,
    InCaption,
    InColumnGroup,
    InTableBody,
    InRow,
    InCell,
    InSelect,
    InSelectInTable,
    InTemplate,
    AfterBody,
    InFrameset,
    AfterFrameset,
    AfterAfterBody,
    AfterAfterFrameset,
}

/// The tree builder (`Parser`). The tokenizer is separate (`tokenizer::Tokenizer`); parse5's
/// `this.tokenizer.state` / `this.tokenizer.inForeignNode` writes become the [`Control`] the
/// tokenizer hands its handler.
pub struct Parser<A: TreeAdapter> {
    pub adapter: A,
    pub document: usize,
    pub fragment_context: Option<usize>,
    pub fragment_context_id: TagId,
    pub current_token: Option<Token>,
    pub stopped: bool,
    pub insertion_mode: InsertionMode,
    pub original_insertion_mode: InsertionMode,
    pub head_element: Option<usize>,
    pub form_element: Option<usize>,
    pub current_not_in_html: bool,
    /// Top of the template insertion mode stack is the last element (parse5's index 0).
    pub tmpl_insertion_mode_stack: Vec<InsertionMode>,
    pub pending_character_tokens: Vec<Token>,
    pub has_non_whitespace_pending_character_token: bool,
    pub frameset_ok: bool,
    pub skip_next_new_line: bool,
    pub foster_parenting_enabled: bool,
    pub script_handler: Option<fn(usize)>,
    pub active_formatting_elements: FormattingElementList,
    pub open_elements: OpenElementStack,
}

impl<A: TreeAdapter> Parser<A> {
    pub fn new(adapter: A, document: usize, fragment_context: Option<usize>) -> Parser<A> {
        let fragment_context_id = fragment_context
            .map(|context| get_tag_id(&adapter.get_tag_name(context)))
            .unwrap_or(TagId::Unknown);
        let mut parser = Parser {
            adapter,
            document,
            fragment_context,
            fragment_context_id,
            current_token: None,
            stopped: false,
            insertion_mode: InsertionMode::Initial,
            original_insertion_mode: InsertionMode::Initial,
            head_element: None,
            form_element: None,
            current_not_in_html: false,
            tmpl_insertion_mode_stack: Vec::new(),
            pending_character_tokens: Vec::new(),
            has_non_whitespace_pending_character_token: false,
            frameset_ok: true,
            skip_next_new_line: false,
            foster_parenting_enabled: false,
            script_handler: None,
            active_formatting_elements: FormattingElementList::new(),
            open_elements: OpenElementStack::new(document),
        };
        let context = fragment_context.unwrap_or(document);
        let fragment_context_id = parser.fragment_context_id;
        parser.set_context_modes(None, context, fragment_context_id);
        parser
    }

    pub fn set_context_modes(&mut self, control: Option<&mut Control>, current: usize, tid: TagId) {
        let is_html =
            current == self.document || self.adapter.get_namespace_uri(current) == ns::HTML;
        self.current_not_in_html = !is_html;
        if let Some(control) = control {
            control.in_foreign_node = !is_html && !self.is_integration_point(tid, current, None);
        }
    }

    /// Refresh the tokenizer's foreign-content flag after a stack mutation (parse5's
    /// `onItemPush`/`onItemPop` with `isTop`).
    pub fn sync_context(&mut self, control: &mut Control) {
        let (current, tid) = match (self.open_elements.stack_top == 0, self.fragment_context) {
            (true, Some(context)) => (context, self.fragment_context_id),
            _ => (
                self.open_elements.current,
                self.open_elements.current_tag_id,
            ),
        };
        self.set_context_modes(Some(control), current, tid);
    }

    pub fn adjust_current_element(&mut self) {}

    pub fn switch_to_text_parsing(
        &mut self,
        token: &mut Token,
        next_state: State,
        control: &mut Control,
    ) {
        self.insert_element(token, ns::HTML, control);
        control.state = next_state;
        self.original_insertion_mode = self.insertion_mode;
        self.insertion_mode = InsertionMode::Text;
    }

    pub fn switch_to_plaintext_parsing(&mut self, control: &mut Control) {
        self.insertion_mode = InsertionMode::Text;
        self.original_insertion_mode = InsertionMode::InBody;
        control.state = State::Plaintext;
    }

    pub fn get_adjusted_current_element(&mut self) -> usize {
        match (self.open_elements.stack_top == 0, self.fragment_context) {
            (true, Some(context)) => context,
            _ => self.open_elements.current,
        }
    }

    pub fn find_form_in_fragment_context(&mut self) {
        let mut node = self.fragment_context;
        while let Some(current) = node {
            if self.adapter.get_tag_name(current) == "form" {
                self.form_element = Some(current);
                break;
            }
            node = self.adapter.get_parent_node(current);
        }
    }

    pub fn init_tokenizer_for_fragment_parsing(&mut self, control: &mut Control) {
        let Some(context) = self.fragment_context else {
            return;
        };
        if self.adapter.get_namespace_uri(context) != ns::HTML {
            return;
        }
        control.state = match self.fragment_context_id {
            TagId::Title | TagId::Textarea => State::Rcdata,
            TagId::Style
            | TagId::Xmp
            | TagId::Iframe
            | TagId::Noembed
            | TagId::Noframes
            | TagId::Noscript => State::Rawtext,
            TagId::Script => State::ScriptData,
            TagId::Plaintext => State::Plaintext,
            _ => return,
        };
    }

    // Tree mutation
    pub fn set_document_type(&mut self, token: &Token) {
        let name = token.name.clone();
        let public_id = token.public_id.clone().unwrap_or_default();
        let system_id = token.system_id.clone().unwrap_or_default();
        self.adapter
            .set_document_type(self.document, &name, &public_id, &system_id);
    }

    pub fn attach_element_to_tree(&mut self, element: usize) {
        if self._should_foster_parent_on_insertion() {
            self.foster_parent_element(element);
        } else {
            let parent = self.current_tmpl_content_or_node();
            self.adapter.append_child(parent, element);
        }
    }

    pub fn append_element(&mut self, token: &mut Token, namespace_uri: &str) {
        let element =
            self.adapter
                .create_element(&token.tag_name, namespace_uri, token.attrs.clone());
        self.attach_element_to_tree(element);
    }

    pub fn insert_element(
        &mut self,
        token: &mut Token,
        namespace_uri: &str,
        control: &mut Control,
    ) {
        let element =
            self.adapter
                .create_element(&token.tag_name, namespace_uri, token.attrs.clone());
        self.attach_element_to_tree(element);
        self.open_elements
            .push(&self.adapter, element, token.tag_id);
        self.sync_context(control);
    }

    pub fn insert_fake_element(&mut self, tag_name: &str, tag_id: TagId, control: &mut Control) {
        let element = self.adapter.create_element(tag_name, ns::HTML, Vec::new());
        self.attach_element_to_tree(element);
        self.open_elements.push(&self.adapter, element, tag_id);
        self.sync_context(control);
    }

    pub fn insert_template(&mut self, token: &mut Token, control: &mut Control) {
        let template = self
            .adapter
            .create_element(&token.tag_name, ns::HTML, token.attrs.clone());
        let content = self.adapter.create_document_fragment();
        self.adapter.set_template_content(template, content);
        self.attach_element_to_tree(template);
        self.open_elements
            .push(&self.adapter, template, token.tag_id);
        self.sync_context(control);
    }

    pub fn insert_fake_root_element(&mut self, control: &mut Control) {
        let element = self.adapter.create_element("html", ns::HTML, Vec::new());
        let parent = self.open_elements.current;
        self.adapter.append_child(parent, element);
        self.open_elements.push(&self.adapter, element, TagId::Html);
        self.sync_context(control);
    }

    pub fn append_comment_node(&mut self, token: &Token, parent: usize) {
        let comment = self.adapter.create_comment_node(&token.data);
        self.adapter.append_child(parent, comment);
    }

    pub fn insert_characters(&mut self, chars: &[u16], control: &mut Control) {
        let text = String::from_utf16_lossy(chars);
        if self._should_foster_parent_on_insertion() {
            let (parent, before) = self.find_foster_parenting_location();
            if let Some(before) = before {
                self.adapter.insert_text_before(parent, &text, before);
            } else {
                self.adapter.insert_text(parent, &text);
            }
        } else {
            let parent = self.current_tmpl_content_or_node();
            self.adapter.insert_text(parent, &text);
        }
        let _ = control;
    }

    pub fn current_tmpl_content_or_node(&mut self) -> usize {
        if self.open_elements.current_tag_id == TagId::Template
            && self.adapter.get_namespace_uri(self.open_elements.current) == ns::HTML
        {
            self.adapter
                .get_template_content(self.open_elements.current)
        } else {
            self.open_elements.current
        }
    }

    pub fn adopt_nodes(&mut self, donor: usize, recipient: usize) {
        while let Some(child) = self.adapter.get_first_child(donor) {
            self.adapter.detach_node(child);
            self.adapter.append_child(recipient, child);
        }
    }

    pub fn is_element_causes_foster_parenting(&self, tid: TagId) -> bool {
        matches!(
            tid,
            TagId::Table | TagId::Tbody | TagId::Tfoot | TagId::Thead | TagId::Tr
        )
    }

    pub fn _should_foster_parent_on_insertion(&self) -> bool {
        self.foster_parenting_enabled
            && self.open_elements.current_tag_id != TagId::Unknown
            && self.is_element_causes_foster_parenting(self.open_elements.current_tag_id)
    }

    pub fn find_foster_parenting_location(&mut self) -> (usize, Option<usize>) {
        for at in (0..=self.open_elements.stack_top).rev() {
            if at < 0 {
                break;
            }
            let index = at as usize;
            let open_element = self.open_elements.items[index];
            match self.open_elements.tag_ids[index] {
                TagId::Template => {
                    if self.adapter.get_namespace_uri(open_element) == ns::HTML {
                        return (self.adapter.get_template_content(open_element), None);
                    }
                }
                TagId::Table => {
                    if let Some(parent) = self.adapter.get_parent_node(open_element) {
                        return (parent, Some(open_element));
                    }
                    return (self.open_elements.items[index.saturating_sub(1)], None);
                }
                _ => {}
            }
        }
        (self.open_elements.items[0], None)
    }

    pub fn foster_parent_element(&mut self, element: usize) {
        let (parent, before) = self.find_foster_parenting_location();
        match before {
            Some(before) => self.adapter.insert_before(parent, element, before),
            None => self.adapter.append_child(parent, element),
        }
    }

    pub fn is_special_element(&mut self, element: usize, id: TagId) -> bool {
        let namespace = self.adapter.get_namespace_uri(element);
        is_special_element(&namespace, id)
    }

    pub fn is_integration_point(
        &mut self,
        tid: TagId,
        element: usize,
        foreign_ns: Option<&str>,
    ) -> bool {
        let namespace = self.adapter.get_namespace_uri(element);
        let attrs_list = self.adapter.get_attr_list(element);
        crate::common::foreign_content::is_integration_point(
            tid,
            &namespace,
            &attrs_list,
            foreign_ns,
        )
    }

    pub fn reconstruct_active_formatting_elements(&mut self, control: &mut Control) {
        let list_length = self.active_formatting_elements.entries.len();
        if list_length == 0 {
            return;
        }
        let end_index = self
            .active_formatting_elements
            .entries
            .iter()
            .position(|&id| {
                matches!(
                    self.active_formatting_elements.entry(id).kind,
                    EntryKind::Marker
                ) || self
                    .active_formatting_elements
                    .element_of(id)
                    .is_some_and(|element| self.open_elements.contains(element))
            });
        let unopen_idx = end_index.map_or(list_length as isize - 1, |end| end as isize - 1);
        let mut at = unopen_idx;
        while at >= 0 {
            let id = self.active_formatting_elements.entries[at as usize];
            let entry_element = self.active_formatting_elements.element_of(id).unwrap_or(0);
            let namespace = self.adapter.get_namespace_uri(entry_element);
            let token = match &self.active_formatting_elements.entry(id).kind {
                EntryKind::Element { token, .. } => token.clone(),
                EntryKind::Marker => unreachable!(),
            };
            let mut token = token;
            self.insert_element(&mut token, &namespace, control);
            let current = self.open_elements.current;
            self.active_formatting_elements.set_element_of(id, current);
            at -= 1;
        }
    }

    pub fn close_table_cell(&mut self, control: &mut Control) {
        self.open_elements.generate_implied_end_tags(&self.adapter);
        self.open_elements
            .pop_until_table_cell_popped(&self.adapter);
        self.active_formatting_elements.clear_to_last_marker();
        self.insertion_mode = InsertionMode::InRow;
        self.sync_context(control);
    }

    pub fn close_p_element(&mut self, control: &mut Control) {
        self.open_elements
            .generate_implied_end_tags_with_exclusion(&self.adapter, TagId::P);
        self.open_elements
            .pop_until_tag_name_popped(&self.adapter, TagId::P);
        self.sync_context(control);
    }

    #[allow(clippy::collapsible_match)]
    pub fn reset_insertion_mode(&mut self) {
        let mut at = self.open_elements.stack_top;
        while at >= 0 {
            let index = at as usize;
            let tag_id = if at == 0 && self.fragment_context.is_some() {
                self.fragment_context_id
            } else {
                self.open_elements.tag_ids[index]
            };
            match tag_id {
                TagId::Tr => {
                    self.insertion_mode = InsertionMode::InRow;
                    return;
                }
                TagId::Tbody | TagId::Thead | TagId::Tfoot => {
                    self.insertion_mode = InsertionMode::InTableBody;
                    return;
                }
                TagId::Caption => {
                    self.insertion_mode = InsertionMode::InCaption;
                    return;
                }
                TagId::Colgroup => {
                    self.insertion_mode = InsertionMode::InColumnGroup;
                    return;
                }
                TagId::Table => {
                    self.insertion_mode = InsertionMode::InTable;
                    return;
                }
                TagId::Body => {
                    self.insertion_mode = InsertionMode::InBody;
                    return;
                }
                TagId::Frameset => {
                    self.insertion_mode = InsertionMode::InFrameset;
                    return;
                }
                TagId::Select => {
                    self.reset_insertion_mode_for_select(index);
                    return;
                }
                TagId::Template => {
                    if let Some(mode) = self.tmpl_insertion_mode_stack.last() {
                        self.insertion_mode = *mode;
                    }
                    return;
                }
                TagId::Html => {
                    self.insertion_mode = if self.head_element.is_some() {
                        InsertionMode::AfterHead
                    } else {
                        InsertionMode::BeforeHead
                    };
                    return;
                }
                TagId::Td | TagId::Th => {
                    if at > 0 {
                        self.insertion_mode = InsertionMode::InCell;
                        return;
                    }
                }
                TagId::Head => {
                    if at > 0 {
                        self.insertion_mode = InsertionMode::InHead;
                        return;
                    }
                }
                _ => {}
            }
            at -= 1;
        }
        self.insertion_mode = InsertionMode::InBody;
    }

    pub fn reset_insertion_mode_for_select(&mut self, select_idx: usize) {
        if select_idx > 0 {
            let mut at = select_idx as isize - 1;
            while at > 0 {
                let index = at as usize;
                let tn = self.open_elements.tag_ids[index];
                if tn == TagId::Template {
                    break;
                }
                if tn == TagId::Table {
                    self.insertion_mode = InsertionMode::InSelectInTable;
                    return;
                }
                at -= 1;
            }
        }
        self.insertion_mode = InsertionMode::InSelect;
    }

    pub fn should_process_start_tag_token_in_foreign_content(
        &mut self,
        token: &Token,
        control: &mut Control,
    ) -> bool {
        if !self.current_not_in_html {
            return false;
        }
        let (current, current_tag_id) =
            match (self.open_elements.stack_top == 0, self.fragment_context) {
                (true, Some(context)) => (context, self.fragment_context_id),
                _ => (
                    self.open_elements.current,
                    self.open_elements.current_tag_id,
                ),
            };
        if token.tag_id == TagId::Svg
            && self.adapter.get_tag_name(current) == "annotation-xml"
            && self.adapter.get_namespace_uri(current) == ns::MATHML
        {
            return false;
        }
        control.in_foreign_node
            || (matches!(token.tag_id, TagId::Mglyph | TagId::Malignmark)
                && !self.is_integration_point(current_tag_id, current, Some(ns::HTML)))
    }

    pub fn process_token(&mut self, token: &mut Token, control: &mut Control) {
        match token.token_type {
            TokenType::Character => self.on_character(&token.chars.clone(), control),
            TokenType::NullCharacter => self.on_null_character(&token.chars.clone(), control),
            TokenType::WhitespaceCharacter => {
                self.on_whitespace_character(&token.chars.clone(), control)
            }
            TokenType::Comment => self.on_comment(&token.data, control),
            TokenType::Doctype => self.on_doctype(token, control),
            TokenType::StartTag => self.process_start_tag(token, control),
            TokenType::EndTag => self.on_end_tag(token, control),
            TokenType::Eof => self.on_eof(control),
            TokenType::Hibernation => {}
        }
    }

    pub fn process_start_tag(&mut self, token: &mut Token, control: &mut Control) {
        if self.should_process_start_tag_token_in_foreign_content(token, control) {
            modes::start_tag_in_foreign_content(self, token, control);
        } else {
            self.start_tag_outside_foreign_content(token, control);
        }
    }

    pub fn start_tag_outside_foreign_content(&mut self, token: &mut Token, control: &mut Control) {
        use InsertionMode::*;
        match self.insertion_mode {
            Initial => modes::token_in_initial_mode(self, token, control),
            BeforeHtml => modes::start_tag_before_html(self, token, control),
            BeforeHead => modes::start_tag_before_head(self, token, control),
            InHead => modes::start_tag_in_head(self, token, control),
            InHeadNoScript => modes::start_tag_in_head_no_script(self, token, control),
            AfterHead => modes::start_tag_after_head(self, token, control),
            InBody => modes::start_tag_in_body(self, token, control),
            InTable => modes::start_tag_in_table(self, token, control),
            InTableText => modes::token_in_table_text(self, token, control),
            InCaption => modes::start_tag_in_caption(self, token, control),
            InColumnGroup => modes::start_tag_in_column_group(self, token, control),
            InTableBody => modes::start_tag_in_table_body(self, token, control),
            InRow => modes::start_tag_in_row(self, token, control),
            InCell => modes::start_tag_in_cell(self, token, control),
            InSelect => modes::start_tag_in_select(self, token, control),
            InSelectInTable => modes::start_tag_in_select_in_table(self, token, control),
            InTemplate => modes::start_tag_in_template(self, token, control),
            AfterBody => modes::start_tag_after_body(self, token, control),
            InFrameset => modes::start_tag_in_frameset(self, token, control),
            AfterFrameset => modes::start_tag_after_frameset(self, token, control),
            AfterAfterBody => modes::start_tag_after_after_body(self, token, control),
            AfterAfterFrameset => modes::start_tag_after_after_frameset(self, token, control),
            Text => {}
        }
    }

    pub fn end_tag_outside_foreign_content(&mut self, token: &mut Token, control: &mut Control) {
        use InsertionMode::*;
        match self.insertion_mode {
            Initial => modes::token_in_initial_mode(self, token, control),
            BeforeHtml => modes::end_tag_before_html(self, token, control),
            BeforeHead => modes::end_tag_before_head(self, token, control),
            InHead => modes::end_tag_in_head(self, token, control),
            InHeadNoScript => modes::end_tag_in_head_no_script(self, token, control),
            AfterHead => modes::end_tag_after_head(self, token, control),
            InBody => modes::end_tag_in_body(self, token, control),
            Text => modes::end_tag_in_text(self, token, control),
            InTable => modes::end_tag_in_table(self, token, control),
            InTableText => modes::token_in_table_text(self, token, control),
            InCaption => modes::end_tag_in_caption(self, token, control),
            InColumnGroup => modes::end_tag_in_column_group(self, token, control),
            InTableBody => modes::end_tag_in_table_body(self, token, control),
            InRow => modes::end_tag_in_row(self, token, control),
            InCell => modes::end_tag_in_cell(self, token, control),
            InSelect => modes::end_tag_in_select(self, token, control),
            InSelectInTable => modes::end_tag_in_select_in_table(self, token, control),
            InTemplate => modes::end_tag_in_template(self, token, control),
            AfterBody => modes::end_tag_after_body(self, token, control),
            InFrameset => modes::end_tag_in_frameset(self, token, control),
            AfterFrameset => modes::end_tag_after_frameset(self, token, control),
            AfterAfterBody => modes::token_after_after_body(self, token, control),
            AfterAfterFrameset => {}
        }
    }

    pub fn on_character(&mut self, chars: &[u16], control: &mut Control) {
        self.skip_next_new_line = false;
        if control.in_foreign_node {
            modes::character_in_foreign_content(self, chars, control);
            return;
        }
        use InsertionMode::*;
        match self.insertion_mode {
            Initial => modes::token_in_initial_mode(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            BeforeHtml => modes::token_before_html(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            BeforeHead => modes::token_before_head(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            InHead => {
                modes::token_in_head(self, &mut char_token(TokenType::Character, chars), control)
            }
            InHeadNoScript => modes::token_in_head_no_script(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            AfterHead => {
                modes::token_after_head(self, &mut char_token(TokenType::Character, chars), control)
            }
            InBody | InCaption | InCell | InTemplate => {
                modes::character_in_body(self, chars, control)
            }
            Text | InSelect | InSelectInTable => self.insert_characters(chars, control),
            InTable | InTableBody | InRow => modes::character_in_table(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            InTableText => modes::character_in_table_text(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            InColumnGroup => modes::token_in_column_group(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            AfterBody => {
                modes::token_after_body(self, &mut char_token(TokenType::Character, chars), control)
            }
            AfterAfterBody => modes::token_after_after_body(
                self,
                &mut char_token(TokenType::Character, chars),
                control,
            ),
            InFrameset | AfterFrameset | AfterAfterFrameset => {}
        }
    }

    pub fn on_null_character(&mut self, chars: &[u16], control: &mut Control) {
        self.skip_next_new_line = false;
        if control.in_foreign_node {
            modes::null_character_in_foreign_content(self, chars, control);
            return;
        }
        use InsertionMode::*;
        match self.insertion_mode {
            Initial => modes::token_in_initial_mode(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            BeforeHtml => modes::token_before_html(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            BeforeHead => modes::token_before_head(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            InHead => modes::token_in_head(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            InHeadNoScript => modes::token_in_head_no_script(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            AfterHead => modes::token_after_head(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            Text => self.insert_characters(chars, control),
            InTable | InTableBody | InRow => modes::character_in_table(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            InColumnGroup => modes::token_in_column_group(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            AfterBody => modes::token_after_body(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            AfterAfterBody => modes::token_after_after_body(
                self,
                &mut char_token(TokenType::NullCharacter, chars),
                control,
            ),
            _ => {}
        }
    }

    pub fn on_comment(&mut self, data: &str, control: &mut Control) {
        self.skip_next_new_line = false;
        if self.current_not_in_html {
            modes::append_comment(self, data, control);
            return;
        }
        use InsertionMode::*;
        match self.insertion_mode {
            Initial | BeforeHtml | BeforeHead | InHead | InHeadNoScript | AfterHead | InBody
            | InTable | InCaption | InColumnGroup | InTableBody | InRow | InCell | InSelect
            | InSelectInTable | InTemplate | InFrameset | AfterFrameset => {
                modes::append_comment(self, data, control)
            }
            InTableText => modes::token_in_table_text_comment(self, data, control),
            AfterBody => modes::append_comment_to_root_html_element(self, data, control),
            AfterAfterBody | AfterAfterFrameset => {
                modes::append_comment_to_document(self, data, control)
            }
            Text => {}
        }
    }

    pub fn on_doctype(&mut self, token: &Token, control: &mut Control) {
        self.skip_next_new_line = false;
        use InsertionMode::*;
        match self.insertion_mode {
            Initial => modes::doctype_in_initial_mode(self, token, control),
            InTableText => modes::token_in_table_text_doctype(self, token, control),
            _ => {}
        }
        let _ = control;
    }

    pub fn on_start_tag(&mut self, token: &Token, control: &mut Control) {
        let mut token = token.clone();
        self.skip_next_new_line = false;
        self.process_start_tag(&mut token, control);
    }

    pub fn on_end_tag(&mut self, token: &Token, control: &mut Control) {
        let mut token = token.clone();
        self.skip_next_new_line = false;
        if self.current_not_in_html {
            modes::end_tag_in_foreign_content(self, &mut token, control);
        } else {
            self.end_tag_outside_foreign_content(&mut token, control);
        }
    }

    pub fn on_eof(&mut self, control: &mut Control) {
        use InsertionMode::*;
        let mut eof = Token::new(TokenType::Eof);
        match self.insertion_mode {
            Initial => modes::token_in_initial_mode(self, &mut eof, control),
            BeforeHtml => modes::token_before_html(self, &mut eof, control),
            BeforeHead => modes::token_before_head(self, &mut eof, control),
            InHead => modes::token_in_head(self, &mut eof, control),
            InHeadNoScript => modes::token_in_head_no_script(self, &mut eof, control),
            AfterHead => modes::token_after_head(self, &mut eof, control),
            InBody | InTable | InCaption | InColumnGroup | InTableBody | InRow | InCell
            | InSelect | InSelectInTable => modes::eof_in_body(self, control),
            Text => modes::eof_in_text(self, control),
            InTableText => modes::token_in_table_text_eof(self, control),
            InTemplate => modes::eof_in_template(self, control),
            AfterBody | InFrameset | AfterFrameset | AfterAfterBody | AfterAfterFrameset => {
                modes::stop_parsing(self)
            }
        }
    }

    pub fn on_whitespace_character(&mut self, chars: &[u16], control: &mut Control) {
        let mut chars = chars;
        if self.skip_next_new_line {
            self.skip_next_new_line = false;
            if chars.first() == Some(&(crate::common::unicode::code_points::LINE_FEED)) {
                if chars.len() == 1 {
                    return;
                }
                chars = &chars[1..];
            }
        }
        if control.in_foreign_node {
            self.insert_characters(chars, control);
            return;
        }
        use InsertionMode::*;
        match self.insertion_mode {
            InHead | InHeadNoScript | AfterHead | Text | InColumnGroup | InSelect
            | InSelectInTable | InFrameset | AfterFrameset => {
                self.insert_characters(chars, control)
            }
            InBody | InCaption | InCell | InTemplate | AfterBody | AfterAfterBody
            | AfterAfterFrameset => modes::whitespace_character_in_body(self, chars, control),
            InTable | InTableBody | InRow => modes::character_in_table(
                self,
                &mut char_token(TokenType::WhitespaceCharacter, chars),
                control,
            ),
            InTableText => modes::whitespace_character_in_table_text(
                self,
                &mut char_token(TokenType::WhitespaceCharacter, chars),
                control,
            ),
            _ => {}
        }
    }

    pub fn is_hidden_input(token: &Token) -> bool {
        get_token_attr(token, attrs::TYPE).is_some_and(|value| value.to_lowercase() == "hidden")
    }

    pub fn has_unescaped_text(tag_name: &str, scripting_enabled: bool) -> bool {
        has_unescaped_text(tag_name, scripting_enabled)
    }

    pub fn document_mode(&mut self) -> DocumentMode {
        self.adapter.get_document_mode(self.document)
    }
}

pub fn char_token(token_type: TokenType, chars: &[u16]) -> Token {
    let mut token = Token::new(token_type);
    token.chars = chars.to_vec();
    token
}

impl<A: TreeAdapter> TokenHandler for Parser<A> {
    fn on_character(&mut self, chars: &[u16], control: &mut Control) {
        Parser::on_character(self, chars, control);
    }
    fn on_null_character(&mut self, chars: &[u16], control: &mut Control) {
        Parser::on_null_character(self, chars, control);
    }
    fn on_whitespace_character(&mut self, chars: &[u16], control: &mut Control) {
        Parser::on_whitespace_character(self, chars, control);
    }
    fn on_comment(&mut self, data: &str, control: &mut Control) {
        Parser::on_comment(self, data, control);
    }
    fn on_doctype(&mut self, token: &Token, control: &mut Control) {
        Parser::on_doctype(self, token, control);
    }
    fn on_start_tag(&mut self, token: &Token, control: &mut Control) {
        Parser::on_start_tag(self, token, control);
    }
    fn on_end_tag(&mut self, token: &Token, control: &mut Control) {
        Parser::on_end_tag(self, token, control);
    }
    fn on_eof(&mut self, control: &mut Control) {
        Parser::on_eof(self, control);
    }
}

/// Parse a document (`parse5.parse`): the arena's node 0 is the document.
pub fn parse_document(html: &str) -> Arena {
    let mut adapter = Arena::new();
    let document = adapter.create_document();
    let mut parser = Parser::new(adapter, document, None);
    let mut control = Control::new();
    parser.set_context_modes(Some(&mut control), document, TagId::Unknown);
    let mut tokenizer = Tokenizer::new();
    tokenizer.write_with(html, &mut control, &mut parser);
    finish_parse(parser)
}

fn finish_parse<A: TreeAdapter>(parser: Parser<A>) -> A {
    parser.adapter
}

/// `getFragmentParser` + `getFragment` (`parser/index.js:119-157`): returns the arena and the
/// document fragment holding the parsed nodes.
pub fn parse_fragment(html: &str) -> (Arena, usize) {
    let mut adapter = Arena::new();
    adapter.create_document();
    let context = adapter.create_element("template", ns::HTML, Vec::new());
    let document_mock = adapter.create_element("documentmock", ns::HTML, Vec::new());
    let mut parser = Parser::new(adapter, document_mock, Some(context));
    if parser.fragment_context_id == TagId::Template {
        parser
            .tmpl_insertion_mode_stack
            .insert(0, InsertionMode::InTemplate);
    }
    let mut control = Control::new();
    parser.init_tokenizer_for_fragment_parsing(&mut control);
    parser.insert_fake_root_element(&mut control);
    parser.reset_insertion_mode();
    parser.find_form_in_fragment_context();
    let mut tokenizer = Tokenizer::new();
    tokenizer.write_with(html, &mut control, &mut parser);
    let mut adapter = parser.adapter;
    let root_element = adapter
        .get_first_child(parser.document)
        .unwrap_or(parser.document);
    let fragment = adapter.create_document_fragment();
    let children = adapter.get_child_nodes(root_element);
    for child in children {
        adapter.detach_node(child);
        adapter.append_child(fragment, child);
    }
    (adapter, fragment)
}

/// The parse5-shaped text of a node, for tests.
pub fn debug_text(arena: &Arena, node: usize) -> String {
    match arena.node(node) {
        Node::Text { value, .. } => value.clone(),
        _ => String::new(),
    }
}
