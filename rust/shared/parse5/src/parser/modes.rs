//! `parser/index.js` insertion-mode rules, function for function.

use crate::common::doctype;
use crate::common::foreign_content;
use crate::common::html::ns;
use crate::common::html_data::{TagId, get_tag_id};
use crate::common::token::{Token, TokenType};
use crate::tokenizer::{Control, State};
use crate::tree_adapters::TreeAdapter;

use super::formatting_element_list::EntryKind;
use super::{InsertionMode, Parser};

const TABLE_STRUCTURE_TAGS: &[TagId] = &[
    TagId::Table,
    TagId::Tbody,
    TagId::Tfoot,
    TagId::Thead,
    TagId::Tr,
];
const TABLE_VOID_ELEMENTS: &[TagId] = &[
    TagId::Caption,
    TagId::Col,
    TagId::Colgroup,
    TagId::Tbody,
    TagId::Td,
    TagId::Tfoot,
    TagId::Th,
    TagId::Thead,
    TagId::Tr,
];
const AA_OUTER_LOOP_ITER: usize = 8;
const AA_INNER_LOOP_ITER: usize = 3;

// Adoption agency algorithm (`parser/index.js:1148-1300`)
fn aa_obtain_formatting_element_entry<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &Token,
) -> Option<usize> {
    let mut entry = p
        .active_formatting_elements
        .get_element_entry_in_scope_with_tag_name(&p.adapter, token.tag_id);
    if let Some(id) = entry {
        let element = p.active_formatting_elements.element_of(id).unwrap_or(0);
        if !p.open_elements.contains(element) {
            p.active_formatting_elements.remove_entry(id);
            entry = None;
        } else if !p.open_elements.has_in_scope(&p.adapter, token.tag_id) {
            entry = None;
        }
    } else {
        generic_end_tag_in_body(p, token);
    }
    entry
}

fn aa_obtain_furthest_block<A: TreeAdapter>(
    p: &mut Parser<A>,
    entry: usize,
    control: &mut Control,
) -> Option<usize> {
    let formatting_element = p.active_formatting_elements.element_of(entry).unwrap_or(0);
    let mut furthest_block = None;
    let mut at = p.open_elements.stack_top;
    while at >= 0 {
        let index = at as usize;
        let element = p.open_elements.items[index];
        if element == formatting_element {
            break;
        }
        if p.is_special_element(element, p.open_elements.tag_ids[index]) {
            furthest_block = Some(element);
        }
        at -= 1;
    }
    if furthest_block.is_none() {
        p.open_elements
            .shorten_to_length(&p.adapter, at.max(0) as usize);
        p.active_formatting_elements.remove_entry(entry);
        p.sync_context(control);
    }
    furthest_block
}

fn aa_recreate_element_from_entry<A: TreeAdapter>(p: &mut Parser<A>, entry: usize) -> usize {
    let old = p.active_formatting_elements.element_of(entry).unwrap_or(0);
    let namespace = p.adapter.get_namespace_uri(old);
    let token = match &p.active_formatting_elements.entry(entry).kind {
        EntryKind::Element { token, .. } => token.clone(),
        EntryKind::Marker => return old,
    };
    let new_element = p
        .adapter
        .create_element(&token.tag_name, &namespace, token.attrs.clone());
    p.open_elements.replace(old, new_element);
    p.active_formatting_elements
        .set_element_of(entry, new_element);
    new_element
}

fn aa_inner_loop<A: TreeAdapter>(
    p: &mut Parser<A>,
    furthest_block: usize,
    formatting_element: usize,
    control: &mut Control,
) -> usize {
    let mut last_element = furthest_block;
    let mut next_element = p.open_elements.get_common_ancestor(furthest_block);
    let mut i = 0usize;
    while let Some(element) = next_element {
        if element == formatting_element {
            break;
        }
        next_element = p.open_elements.get_common_ancestor(element);
        let element_entry = p.active_formatting_elements.get_element_entry(element);
        let counter_overflow = element_entry.is_some() && i >= AA_INNER_LOOP_ITER;
        let should_remove = element_entry.is_none() || counter_overflow;
        if should_remove {
            if counter_overflow && let Some(entry) = element_entry {
                p.active_formatting_elements.remove_entry(entry);
            }
            p.open_elements.remove(&p.adapter, element);
            p.sync_context(control);
        } else if let Some(entry) = element_entry {
            let new_element = aa_recreate_element_from_entry(p, entry);
            if last_element == furthest_block {
                p.active_formatting_elements.bookmark = Some(entry);
            }
            p.adapter.detach_node(last_element);
            p.adapter.append_child(new_element, last_element);
            last_element = new_element;
        }
        i += 1;
    }
    last_element
}

fn aa_insert_last_node_in_common_ancestor<A: TreeAdapter>(
    p: &mut Parser<A>,
    common_ancestor: usize,
    last_element: usize,
) {
    let tn = p.adapter.get_tag_name(common_ancestor);
    let tid = get_tag_id(&tn);
    if p.is_element_causes_foster_parenting(tid) {
        p.foster_parent_element(last_element);
    } else {
        let namespace = p.adapter.get_namespace_uri(common_ancestor);
        let common_ancestor = if tid == TagId::Template && namespace == ns::HTML {
            p.adapter.get_template_content(common_ancestor)
        } else {
            common_ancestor
        };
        p.adapter.append_child(common_ancestor, last_element);
    }
}

fn aa_replace_formatting_element<A: TreeAdapter>(
    p: &mut Parser<A>,
    furthest_block: usize,
    entry: usize,
    control: &mut Control,
) {
    let old = p.active_formatting_elements.element_of(entry).unwrap_or(0);
    let namespace = p.adapter.get_namespace_uri(old);
    let token = match &p.active_formatting_elements.entry(entry).kind {
        EntryKind::Element { token, .. } => token.clone(),
        EntryKind::Marker => return,
    };
    let new_element = p
        .adapter
        .create_element(&token.tag_name, &namespace, token.attrs.clone());
    p.adopt_nodes(furthest_block, new_element);
    p.adapter.append_child(furthest_block, new_element);
    p.active_formatting_elements
        .insert_element_after_bookmark(new_element, &token);
    p.active_formatting_elements.remove_entry(entry);
    p.open_elements.remove(&p.adapter, old);
    p.open_elements
        .insert_after(&p.adapter, furthest_block, new_element, token.tag_id);
    p.sync_context(control);
}

pub fn call_adoption_agency<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    for _ in 0..AA_OUTER_LOOP_ITER {
        let Some(entry) = aa_obtain_formatting_element_entry(p, token) else {
            break;
        };
        let Some(furthest_block) = aa_obtain_furthest_block(p, entry, control) else {
            break;
        };
        p.active_formatting_elements.bookmark = Some(entry);
        let formatting_element = p.active_formatting_elements.element_of(entry).unwrap_or(0);
        let last_element = aa_inner_loop(p, furthest_block, formatting_element, control);
        let common_ancestor = p.open_elements.get_common_ancestor(formatting_element);
        p.adapter.detach_node(last_element);
        if let Some(common_ancestor) = common_ancestor {
            aa_insert_last_node_in_common_ancestor(p, common_ancestor, last_element);
        }
        aa_replace_formatting_element(p, furthest_block, entry, control);
    }
}

// Generic token handlers (`parser/index.js:1302-1370`)
pub fn append_comment<A: TreeAdapter>(p: &mut Parser<A>, data: &str, _control: &mut Control) {
    let parent = p.current_tmpl_content_or_node();
    let comment = p.adapter.create_comment_node(data);
    p.adapter.append_child(parent, comment);
}

pub fn append_comment_to_root_html_element<A: TreeAdapter>(
    p: &mut Parser<A>,
    data: &str,
    _control: &mut Control,
) {
    let parent = p.open_elements.items[0];
    let comment = p.adapter.create_comment_node(data);
    p.adapter.append_child(parent, comment);
}

pub fn append_comment_to_document<A: TreeAdapter>(
    p: &mut Parser<A>,
    data: &str,
    _control: &mut Control,
) {
    let comment = p.adapter.create_comment_node(data);
    p.adapter.append_child(p.document, comment);
}

pub fn stop_parsing<A: TreeAdapter>(p: &mut Parser<A>) {
    p.stopped = true;
}

pub fn doctype_in_initial_mode<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &Token,
    control: &mut Control,
) {
    p.set_document_type(token);
    let mode = if token.force_quirks {
        crate::common::html::DocumentMode::Quirks
    } else {
        doctype::get_document_mode(
            &token.name,
            token.public_id.as_deref(),
            token.system_id.as_deref(),
        )
    };
    p.adapter.set_document_mode(p.document, mode);
    p.insertion_mode = InsertionMode::BeforeHtml;
    let _ = control;
}

pub fn token_in_initial_mode<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.adapter
        .set_document_mode(p.document, crate::common::html::DocumentMode::Quirks);
    p.insertion_mode = InsertionMode::BeforeHtml;
    p.process_token(token, control);
}

pub fn start_tag_before_html<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Html {
        p.insert_element(token, ns::HTML, control);
        p.insertion_mode = InsertionMode::BeforeHead;
    } else {
        token_before_html(p, token, control);
    }
}

pub fn end_tag_before_html<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if matches!(
        token.tag_id,
        TagId::Html | TagId::Head | TagId::Body | TagId::Br
    ) {
        token_before_html(p, token, control);
    }
}

pub fn token_before_html<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insert_fake_root_element(control);
    p.insertion_mode = InsertionMode::BeforeHead;
    p.process_token(token, control);
}

pub fn start_tag_before_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Head => {
            p.insert_element(token, ns::HTML, control);
            p.head_element = Some(p.open_elements.current);
            p.insertion_mode = InsertionMode::InHead;
        }
        _ => token_before_head(p, token, control),
    }
}

pub fn end_tag_before_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if matches!(
        token.tag_id,
        TagId::Head | TagId::Body | TagId::Html | TagId::Br
    ) {
        token_before_head(p, token, control);
    }
}

pub fn token_before_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insert_fake_element("head", TagId::Head, control);
    p.head_element = Some(p.open_elements.current);
    p.insertion_mode = InsertionMode::InHead;
    p.process_token(token, control);
}

pub fn start_tag_in_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Base | TagId::Basefont | TagId::Bgsound | TagId::Link | TagId::Meta => {
            p.append_element(token, ns::HTML);
        }
        TagId::Title => p.switch_to_text_parsing(token, State::Rcdata, control),
        TagId::Noscript => {
            if true {
                p.switch_to_text_parsing(token, State::Rawtext, control);
            }
        }
        TagId::Noframes | TagId::Style => p.switch_to_text_parsing(token, State::Rawtext, control),
        TagId::Script => p.switch_to_text_parsing(token, State::ScriptData, control),
        TagId::Template => {
            p.insert_template(token, control);
            p.active_formatting_elements.insert_marker();
            p.frameset_ok = false;
            p.insertion_mode = InsertionMode::InTemplate;
            p.tmpl_insertion_mode_stack.push(InsertionMode::InTemplate);
        }
        TagId::Head => {}
        _ => token_in_head(p, token, control),
    }
}

pub fn end_tag_in_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Head => {
            p.open_elements.pop(&p.adapter);
            p.insertion_mode = InsertionMode::AfterHead;
            p.sync_context(control);
        }
        TagId::Body | TagId::Br | TagId::Html => token_in_head(p, token, control),
        TagId::Template => template_end_tag_in_head(p, token, control),
        _ => {}
    }
}

pub fn template_end_tag_in_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.tmpl_count > 0 {
        p.open_elements
            .generate_implied_end_tags_thoroughly(&p.adapter);
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Template);
        p.active_formatting_elements.clear_to_last_marker();
        p.tmpl_insertion_mode_stack.pop();
        p.reset_insertion_mode();
        p.sync_context(control);
    }
    let _ = token;
}

pub fn token_in_head<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token, control: &mut Control) {
    p.open_elements.pop(&p.adapter);
    p.insertion_mode = InsertionMode::AfterHead;
    p.process_token(token, control);
}

pub fn start_tag_in_head_no_script<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Basefont
        | TagId::Bgsound
        | TagId::Head
        | TagId::Link
        | TagId::Meta
        | TagId::Noframes
        | TagId::Style => start_tag_in_head(p, token, control),
        TagId::Noscript => {}
        _ => token_in_head_no_script(p, token, control),
    }
}

pub fn end_tag_in_head_no_script<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Noscript => {
            p.open_elements.pop(&p.adapter);
            p.insertion_mode = InsertionMode::InHead;
            p.sync_context(control);
        }
        TagId::Br => token_in_head_no_script(p, token, control),
        _ => {}
    }
}

pub fn token_in_head_no_script<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.pop(&p.adapter);
    p.insertion_mode = InsertionMode::InHead;
    p.process_token(token, control);
}

pub fn start_tag_after_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Body => {
            p.insert_element(token, ns::HTML, control);
            p.frameset_ok = false;
            p.insertion_mode = InsertionMode::InBody;
        }
        TagId::Frameset => {
            p.insert_element(token, ns::HTML, control);
            p.insertion_mode = InsertionMode::InFrameset;
        }
        TagId::Base
        | TagId::Basefont
        | TagId::Bgsound
        | TagId::Link
        | TagId::Meta
        | TagId::Noframes
        | TagId::Script
        | TagId::Style
        | TagId::Template
        | TagId::Title => {
            if let Some(head_element) = p.head_element {
                p.open_elements.push(&p.adapter, head_element, TagId::Head);
                p.sync_context(control);
                start_tag_in_head(p, token, control);
                p.open_elements.remove(&p.adapter, head_element);
                p.sync_context(control);
            }
        }
        TagId::Head => {}
        _ => token_after_head(p, token, control),
    }
}

pub fn end_tag_after_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Body | TagId::Html | TagId::Br => token_after_head(p, token, control),
        TagId::Template => template_end_tag_in_head(p, token, control),
        _ => {}
    }
}

pub fn token_after_head<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insert_fake_element("body", TagId::Body, control);
    p.insertion_mode = InsertionMode::InBody;
    mode_in_body(p, token, control);
}

// The "in body" insertion mode
pub fn mode_in_body<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token, control: &mut Control) {
    match token.token_type {
        TokenType::Character => {
            let chars = token.chars.clone();
            character_in_body(p, &chars, control)
        }
        TokenType::WhitespaceCharacter => {
            let chars = token.chars.clone();
            whitespace_character_in_body(p, &chars, control)
        }
        TokenType::Comment => append_comment(p, &token.data, control),
        TokenType::StartTag => start_tag_in_body(p, token, control),
        TokenType::EndTag => end_tag_in_body(p, token, control),
        TokenType::Eof => eof_in_body(p, control),
        _ => {}
    }
}

pub fn whitespace_character_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    chars: &[u16],
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_characters(chars, control);
}

pub fn character_in_body<A: TreeAdapter>(p: &mut Parser<A>, chars: &[u16], control: &mut Control) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_characters(chars, control);
    p.frameset_ok = false;
}

fn html_start_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token) {
    if p.open_elements.tmpl_count == 0 {
        let root = p.open_elements.items[0];
        p.adapter.adopt_attributes(root, &token.attrs);
    }
}

fn body_start_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token) {
    if let Some(body_element) = p.open_elements.try_peek_properly_nested_body_element()
        && p.open_elements.tmpl_count == 0
    {
        p.frameset_ok = false;
        p.adapter.adopt_attributes(body_element, &token.attrs);
    }
}

fn frameset_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if let Some(body_element) = p.open_elements.try_peek_properly_nested_body_element()
        && p.frameset_ok
    {
        p.adapter.detach_node(body_element);
        p.open_elements.pop_all_up_to_html_element(&p.adapter);
        p.insert_element(token, ns::HTML, control);
        p.insertion_mode = InsertionMode::InFrameset;
    }
}

fn address_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.insert_element(token, ns::HTML, control);
}

fn numbered_header_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    if p.open_elements.current_tag_id != TagId::Unknown
        && crate::common::html_data::NUMBERED_HEADERS.contains(&p.open_elements.current_tag_id)
    {
        p.open_elements.pop(&p.adapter);
    }
    p.insert_element(token, ns::HTML, control);
}

fn pre_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.insert_element(token, ns::HTML, control);
    p.skip_next_new_line = true;
    p.frameset_ok = false;
}

fn form_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    let in_template = p.open_elements.tmpl_count > 0;
    if p.form_element.is_none() || in_template {
        if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
            p.close_p_element(control);
        }
        p.insert_element(token, ns::HTML, control);
        if !in_template {
            p.form_element = Some(p.open_elements.current);
        }
    }
}

fn list_item_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.frameset_ok = false;
    let tn = token.tag_id;
    let mut at = p.open_elements.stack_top;
    while at >= 0 {
        let index = at as usize;
        let element_id = p.open_elements.tag_ids[index];
        if (tn == TagId::Li && element_id == TagId::Li)
            || (matches!(tn, TagId::Dd | TagId::Dt) && matches!(element_id, TagId::Dd | TagId::Dt))
        {
            p.open_elements
                .generate_implied_end_tags_with_exclusion(&p.adapter, element_id);
            p.open_elements
                .pop_until_tag_name_popped(&p.adapter, element_id);
            p.sync_context(control);
            break;
        }
        if element_id != TagId::Address
            && element_id != TagId::Div
            && element_id != TagId::P
            && p.is_special_element(p.open_elements.items[index], element_id)
        {
            break;
        }
        at -= 1;
    }
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.insert_element(token, ns::HTML, control);
}

fn plaintext_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.insert_element(token, ns::HTML, control);
    control.state = State::Plaintext;
}

fn button_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_scope(&p.adapter, TagId::Button) {
        p.open_elements.generate_implied_end_tags(&p.adapter);
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Button);
        p.sync_context(control);
    }
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
    p.frameset_ok = false;
}

fn a_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    let active_entry = p
        .active_formatting_elements
        .get_element_entry_in_scope_with_tag_name(&p.adapter, TagId::A);
    if let Some(entry) = active_entry {
        call_adoption_agency(p, token, control);
        let element = p.active_formatting_elements.element_of(entry).unwrap_or(0);
        p.open_elements.remove(&p.adapter, element);
        p.active_formatting_elements.remove_entry(entry);
        p.sync_context(control);
    }
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
    let current = p.open_elements.current;
    p.active_formatting_elements
        .push_element(&p.adapter, current, token);
}

fn b_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
    let current = p.open_elements.current;
    p.active_formatting_elements
        .push_element(&p.adapter, current, token);
}

fn nobr_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    if p.open_elements.has_in_scope(&p.adapter, TagId::Nobr) {
        call_adoption_agency(p, token, control);
        p.reconstruct_active_formatting_elements(control);
    }
    p.insert_element(token, ns::HTML, control);
    let current = p.open_elements.current;
    p.active_formatting_elements
        .push_element(&p.adapter, current, token);
}

fn applet_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
    p.active_formatting_elements.insert_marker();
    p.frameset_ok = false;
}

fn table_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.adapter.get_document_mode(p.document) != crate::common::html::DocumentMode::Quirks
        && p.open_elements.has_in_button_scope(&p.adapter, TagId::P)
    {
        p.close_p_element(control);
    }
    p.insert_element(token, ns::HTML, control);
    p.frameset_ok = false;
    p.insertion_mode = InsertionMode::InTable;
}

fn area_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.append_element(token, ns::HTML);
    p.frameset_ok = false;
}

fn input_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.append_element(token, ns::HTML);
    if !Parser::<A>::is_hidden_input(token) {
        p.frameset_ok = false;
    }
}

fn param_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    _control: &mut Control,
) {
    p.append_element(token, ns::HTML);
}

fn hr_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.append_element(token, ns::HTML);
    p.frameset_ok = false;
}

fn image_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    token.tag_name = "img".to_owned();
    token.tag_id = TagId::Img;
    area_start_tag_in_body(p, token, control);
}

fn textarea_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insert_element(token, ns::HTML, control);
    p.skip_next_new_line = true;
    control.state = State::Rcdata;
    p.original_insertion_mode = p.insertion_mode;
    p.frameset_ok = false;
    p.insertion_mode = InsertionMode::Text;
}

fn xmp_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.close_p_element(control);
    }
    p.reconstruct_active_formatting_elements(control);
    p.frameset_ok = false;
    p.switch_to_text_parsing(token, State::Rawtext, control);
}

fn iframe_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.frameset_ok = false;
    p.switch_to_text_parsing(token, State::Rawtext, control);
}

fn raw_text_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.switch_to_text_parsing(token, State::Rawtext, control);
}

fn select_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
    p.frameset_ok = false;
    p.insertion_mode = match p.insertion_mode {
        InsertionMode::InTable
        | InsertionMode::InCaption
        | InsertionMode::InTableBody
        | InsertionMode::InRow
        | InsertionMode::InCell => InsertionMode::InSelectInTable,
        _ => InsertionMode::InSelect,
    };
}

fn optgroup_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.current_tag_id == TagId::Option {
        p.open_elements.pop(&p.adapter);
    }
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
}

fn rb_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_scope(&p.adapter, TagId::Ruby) {
        p.open_elements.generate_implied_end_tags(&p.adapter);
    }
    p.insert_element(token, ns::HTML, control);
}

fn rt_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_scope(&p.adapter, TagId::Ruby) {
        p.open_elements
            .generate_implied_end_tags_with_exclusion(&p.adapter, TagId::Rtc);
    }
    p.insert_element(token, ns::HTML, control);
}

fn math_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    foreign_content::adjust_token_mathml_attrs(token);
    foreign_content::adjust_token_xml_attrs(token);
    if token.self_closing {
        p.append_element(token, ns::MATHML);
    } else {
        p.insert_element(token, ns::MATHML, control);
    }
}

fn svg_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    foreign_content::adjust_token_svg_attrs(token);
    foreign_content::adjust_token_xml_attrs(token);
    if token.self_closing {
        p.append_element(token, ns::SVG);
    } else {
        p.insert_element(token, ns::SVG, control);
    }
}

fn generic_start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_element(token, ns::HTML, control);
}

pub fn start_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::I
        | TagId::S
        | TagId::B
        | TagId::U
        | TagId::Em
        | TagId::Tt
        | TagId::Big
        | TagId::Code
        | TagId::Font
        | TagId::Small
        | TagId::Strike
        | TagId::Strong => b_start_tag_in_body(p, token, control),
        TagId::A => a_start_tag_in_body(p, token, control),
        TagId::H1 | TagId::H2 | TagId::H3 | TagId::H4 | TagId::H5 | TagId::H6 => {
            numbered_header_start_tag_in_body(p, token, control)
        }
        TagId::P
        | TagId::Dl
        | TagId::Ol
        | TagId::Ul
        | TagId::Div
        | TagId::Dir
        | TagId::Nav
        | TagId::Main
        | TagId::Menu
        | TagId::Aside
        | TagId::Center
        | TagId::Figure
        | TagId::Footer
        | TagId::Header
        | TagId::Hgroup
        | TagId::Dialog
        | TagId::Details
        | TagId::Address
        | TagId::Article
        | TagId::Search
        | TagId::Section
        | TagId::Summary
        | TagId::Fieldset
        | TagId::Blockquote
        | TagId::Figcaption => address_start_tag_in_body(p, token, control),
        TagId::Li | TagId::Dd | TagId::Dt => list_item_start_tag_in_body(p, token, control),
        TagId::Br | TagId::Img | TagId::Wbr | TagId::Area | TagId::Embed | TagId::Keygen => {
            area_start_tag_in_body(p, token, control)
        }
        TagId::Hr => hr_start_tag_in_body(p, token, control),
        TagId::Rb | TagId::Rtc => rb_start_tag_in_body(p, token, control),
        TagId::Rt | TagId::Rp => rt_start_tag_in_body(p, token, control),
        TagId::Pre | TagId::Listing => pre_start_tag_in_body(p, token, control),
        TagId::Xmp => xmp_start_tag_in_body(p, token, control),
        TagId::Svg => svg_start_tag_in_body(p, token, control),
        TagId::Html => html_start_tag_in_body(p, token),
        TagId::Base
        | TagId::Link
        | TagId::Meta
        | TagId::Style
        | TagId::Title
        | TagId::Script
        | TagId::Bgsound
        | TagId::Basefont
        | TagId::Template => start_tag_in_head(p, token, control),
        TagId::Body => body_start_tag_in_body(p, token),
        TagId::Form => form_start_tag_in_body(p, token, control),
        TagId::Nobr => nobr_start_tag_in_body(p, token, control),
        TagId::Math => math_start_tag_in_body(p, token, control),
        TagId::Table => table_start_tag_in_body(p, token, control),
        TagId::Input => input_start_tag_in_body(p, token, control),
        TagId::Param | TagId::Track | TagId::Source => param_start_tag_in_body(p, token, control),
        TagId::Image => image_start_tag_in_body(p, token, control),
        TagId::Button => button_start_tag_in_body(p, token, control),
        TagId::Applet | TagId::Object | TagId::Marquee => {
            applet_start_tag_in_body(p, token, control)
        }
        TagId::Iframe => iframe_start_tag_in_body(p, token, control),
        TagId::Select => select_start_tag_in_body(p, token, control),
        TagId::Option | TagId::Optgroup => optgroup_start_tag_in_body(p, token, control),
        TagId::Noembed | TagId::Noframes => raw_text_start_tag_in_body(p, token, control),
        TagId::Frameset => frameset_start_tag_in_body(p, token, control),
        TagId::Textarea => textarea_start_tag_in_body(p, token, control),
        TagId::Noscript => raw_text_start_tag_in_body(p, token, control),
        TagId::Plaintext => plaintext_start_tag_in_body(p, token, control),
        TagId::Col
        | TagId::Th
        | TagId::Td
        | TagId::Tr
        | TagId::Head
        | TagId::Frame
        | TagId::Tbody
        | TagId::Tfoot
        | TagId::Thead
        | TagId::Caption
        | TagId::Colgroup => {}
        _ => generic_start_tag_in_body(p, token, control),
    }
}

fn body_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>) {
    if p.open_elements.has_in_scope(&p.adapter, TagId::Body) {
        p.insertion_mode = InsertionMode::AfterBody;
    }
}

fn html_end_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_scope(&p.adapter, TagId::Body) {
        p.insertion_mode = InsertionMode::AfterBody;
        end_tag_after_body(p, token, control);
    }
}

fn address_end_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    let tn = token.tag_id;
    if p.open_elements.has_in_scope(&p.adapter, tn) {
        p.open_elements.generate_implied_end_tags(&p.adapter);
        p.open_elements.pop_until_tag_name_popped(&p.adapter, tn);
        p.sync_context(control);
    }
}

fn form_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    let in_template = p.open_elements.tmpl_count > 0;
    let form_element = p.form_element;
    if !in_template {
        p.form_element = None;
    }
    if (form_element.is_some() || in_template)
        && p.open_elements.has_in_scope(&p.adapter, TagId::Form)
    {
        p.open_elements.generate_implied_end_tags(&p.adapter);
        if in_template {
            p.open_elements
                .pop_until_tag_name_popped(&p.adapter, TagId::Form);
        } else if let Some(form_element) = form_element {
            p.open_elements.remove(&p.adapter, form_element);
        }
        p.sync_context(control);
    }
}

fn p_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    if !p.open_elements.has_in_button_scope(&p.adapter, TagId::P) {
        p.insert_fake_element("p", TagId::P, control);
    }
    p.close_p_element(control);
}

fn li_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    if p.open_elements
        .has_in_list_item_scope(&p.adapter, TagId::Li)
    {
        p.open_elements
            .generate_implied_end_tags_with_exclusion(&p.adapter, TagId::Li);
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Li);
        p.sync_context(control);
    }
}

fn dd_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token, control: &mut Control) {
    let tn = token.tag_id;
    if p.open_elements.has_in_scope(&p.adapter, tn) {
        p.open_elements
            .generate_implied_end_tags_with_exclusion(&p.adapter, tn);
        p.open_elements.pop_until_tag_name_popped(&p.adapter, tn);
        p.sync_context(control);
    }
}

fn numbered_header_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    if p.open_elements.has_numbered_header_in_scope(&p.adapter) {
        p.open_elements.generate_implied_end_tags(&p.adapter);
        p.open_elements.pop_until_numbered_header_popped(&p.adapter);
        p.sync_context(control);
    }
}

fn applet_end_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    let tn = token.tag_id;
    if p.open_elements.has_in_scope(&p.adapter, tn) {
        p.open_elements.generate_implied_end_tags(&p.adapter);
        p.open_elements.pop_until_tag_name_popped(&p.adapter, tn);
        p.active_formatting_elements.clear_to_last_marker();
        p.sync_context(control);
    }
}

fn br_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    p.reconstruct_active_formatting_elements(control);
    p.insert_fake_element("br", TagId::Br, control);
    p.open_elements.pop(&p.adapter);
    p.frameset_ok = false;
}

pub fn generic_end_tag_in_body<A: TreeAdapter>(p: &mut Parser<A>, token: &Token) {
    let tn = token.tag_name.clone();
    let tid = token.tag_id;
    let mut at = p.open_elements.stack_top;
    while at > 0 {
        let index = at as usize;
        let element = p.open_elements.items[index];
        let element_id = p.open_elements.tag_ids[index];
        if tid == element_id && (tid != TagId::Unknown || p.adapter.get_tag_name(element) == tn) {
            p.open_elements
                .generate_implied_end_tags_with_exclusion(&p.adapter, tid);
            if p.open_elements.stack_top >= at {
                p.open_elements.shorten_to_length(&p.adapter, index);
            }
            break;
        }
        if p.is_special_element(element, element_id) {
            break;
        }
        at -= 1;
    }
}

pub fn end_tag_in_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::A
        | TagId::B
        | TagId::I
        | TagId::S
        | TagId::U
        | TagId::Em
        | TagId::Tt
        | TagId::Big
        | TagId::Code
        | TagId::Font
        | TagId::Nobr
        | TagId::Small
        | TagId::Strike
        | TagId::Strong => call_adoption_agency(p, token, control),
        TagId::P => p_end_tag_in_body(p, control),
        TagId::Dl
        | TagId::Ul
        | TagId::Ol
        | TagId::Dir
        | TagId::Div
        | TagId::Nav
        | TagId::Pre
        | TagId::Main
        | TagId::Menu
        | TagId::Aside
        | TagId::Button
        | TagId::Center
        | TagId::Figure
        | TagId::Footer
        | TagId::Header
        | TagId::Hgroup
        | TagId::Dialog
        | TagId::Address
        | TagId::Article
        | TagId::Details
        | TagId::Search
        | TagId::Section
        | TagId::Summary
        | TagId::Listing
        | TagId::Fieldset
        | TagId::Blockquote
        | TagId::Figcaption => address_end_tag_in_body(p, token, control),
        TagId::Li => li_end_tag_in_body(p, control),
        TagId::Dd | TagId::Dt => dd_end_tag_in_body(p, token, control),
        TagId::H1 | TagId::H2 | TagId::H3 | TagId::H4 | TagId::H5 | TagId::H6 => {
            numbered_header_end_tag_in_body(p, control)
        }
        TagId::Br => br_end_tag_in_body(p, control),
        TagId::Body => body_end_tag_in_body(p),
        TagId::Html => html_end_tag_in_body(p, token, control),
        TagId::Form => form_end_tag_in_body(p, control),
        TagId::Applet | TagId::Object | TagId::Marquee => applet_end_tag_in_body(p, token, control),
        TagId::Template => template_end_tag_in_head(p, token, control),
        _ => {
            generic_end_tag_in_body(p, token);
            p.sync_context(control);
        }
    }
}

pub fn eof_in_body<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    if !p.tmpl_insertion_mode_stack.is_empty() {
        eof_in_template(p, control);
    } else {
        stop_parsing(p);
    }
}

// The "text" insertion mode
pub fn end_tag_in_text<A: TreeAdapter>(
    p: &mut Parser<A>,
    _token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.pop(&p.adapter);
    p.insertion_mode = p.original_insertion_mode;
    p.sync_context(control);
}

pub fn eof_in_text<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    p.open_elements.pop(&p.adapter);
    p.insertion_mode = p.original_insertion_mode;
    p.sync_context(control);
    p.on_eof(control);
}

// The "in table" insertion mode
pub fn character_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.current_tag_id != TagId::Unknown
        && TABLE_STRUCTURE_TAGS.contains(&p.open_elements.current_tag_id)
    {
        p.pending_character_tokens.clear();
        p.has_non_whitespace_pending_character_token = false;
        p.original_insertion_mode = p.insertion_mode;
        p.insertion_mode = InsertionMode::InTableText;
        match token.token_type {
            TokenType::Character => character_in_table_text(p, token, control),
            TokenType::WhitespaceCharacter => whitespace_character_in_table_text(p, token, control),
            _ => {}
        }
    } else {
        token_in_table(p, token, control);
    }
}

fn caption_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.clear_back_to_table_context(&p.adapter);
    p.active_formatting_elements.insert_marker();
    p.insert_element(token, ns::HTML, control);
    p.insertion_mode = InsertionMode::InCaption;
}

fn colgroup_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.clear_back_to_table_context(&p.adapter);
    p.insert_element(token, ns::HTML, control);
    p.insertion_mode = InsertionMode::InColumnGroup;
}

fn col_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.clear_back_to_table_context(&p.adapter);
    p.insert_fake_element("colgroup", TagId::Colgroup, control);
    p.insertion_mode = InsertionMode::InColumnGroup;
    start_tag_in_column_group(p, token, control);
}

fn tbody_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.clear_back_to_table_context(&p.adapter);
    p.insert_element(token, ns::HTML, control);
    p.insertion_mode = InsertionMode::InTableBody;
}

fn td_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.open_elements.clear_back_to_table_context(&p.adapter);
    p.insert_fake_element("tbody", TagId::Tbody, control);
    p.insertion_mode = InsertionMode::InTableBody;
    start_tag_in_table_body(p, token, control);
}

fn table_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.has_in_table_scope(&p.adapter, TagId::Table) {
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Table);
        p.reset_insertion_mode();
        p.sync_context(control);
        p.process_start_tag(token, control);
    }
}

fn input_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if Parser::<A>::is_hidden_input(token) {
        p.append_element(token, ns::HTML);
    } else {
        token_in_table(p, token, control);
    }
}

fn form_start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.form_element.is_none() && p.open_elements.tmpl_count == 0 {
        p.insert_element(token, ns::HTML, control);
        p.form_element = Some(p.open_elements.current);
        p.open_elements.pop(&p.adapter);
        p.sync_context(control);
    }
}

pub fn start_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Td | TagId::Th | TagId::Tr => td_start_tag_in_table(p, token, control),
        TagId::Style | TagId::Script | TagId::Template => start_tag_in_head(p, token, control),
        TagId::Col => col_start_tag_in_table(p, token, control),
        TagId::Form => form_start_tag_in_table(p, token, control),
        TagId::Table => table_start_tag_in_table(p, token, control),
        TagId::Tbody | TagId::Tfoot | TagId::Thead => tbody_start_tag_in_table(p, token, control),
        TagId::Input => input_start_tag_in_table(p, token, control),
        TagId::Caption => caption_start_tag_in_table(p, token, control),
        TagId::Colgroup => colgroup_start_tag_in_table(p, token, control),
        _ => token_in_table(p, token, control),
    }
}

pub fn end_tag_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Table => {
            if p.open_elements.has_in_table_scope(&p.adapter, TagId::Table) {
                p.open_elements
                    .pop_until_tag_name_popped(&p.adapter, TagId::Table);
                p.reset_insertion_mode();
                p.sync_context(control);
            }
        }
        TagId::Template => template_end_tag_in_head(p, token, control),
        TagId::Body
        | TagId::Caption
        | TagId::Col
        | TagId::Colgroup
        | TagId::Html
        | TagId::Tbody
        | TagId::Td
        | TagId::Tfoot
        | TagId::Th
        | TagId::Thead
        | TagId::Tr => {}
        _ => token_in_table(p, token, control),
    }
}

pub fn token_in_table<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token, control: &mut Control) {
    let saved = p.foster_parenting_enabled;
    p.foster_parenting_enabled = true;
    mode_in_body(p, token, control);
    p.foster_parenting_enabled = saved;
}

// The "in table text" insertion mode
pub fn whitespace_character_in_table_text<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    _control: &mut Control,
) {
    p.pending_character_tokens.push(token.clone());
}

pub fn character_in_table_text<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    _control: &mut Control,
) {
    p.pending_character_tokens.push(token.clone());
    p.has_non_whitespace_pending_character_token = true;
}

fn flush_pending_table_text<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    let pending = std::mem::take(&mut p.pending_character_tokens);
    if p.has_non_whitespace_pending_character_token {
        for mut pending_token in pending {
            token_in_table(p, &mut pending_token, control);
        }
    } else {
        for pending_token in pending {
            let chars = pending_token.chars.clone();
            p.insert_characters(&chars, control);
        }
    }
    p.has_non_whitespace_pending_character_token = false;
}

pub fn token_in_table_text<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    flush_pending_table_text(p, control);
    p.insertion_mode = p.original_insertion_mode;
    p.process_token(token, control);
}

pub fn token_in_table_text_comment<A: TreeAdapter>(
    p: &mut Parser<A>,
    data: &str,
    control: &mut Control,
) {
    flush_pending_table_text(p, control);
    p.insertion_mode = p.original_insertion_mode;
    append_comment(p, data, control);
}

pub fn token_in_table_text_doctype<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &Token,
    control: &mut Control,
) {
    flush_pending_table_text(p, control);
    p.insertion_mode = p.original_insertion_mode;
    p.on_doctype(token, control);
}

pub fn token_in_table_text_eof<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    flush_pending_table_text(p, control);
    p.insertion_mode = p.original_insertion_mode;
    p.on_eof(control);
}

// The "in caption" insertion mode
pub fn start_tag_in_caption<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if TABLE_VOID_ELEMENTS.contains(&token.tag_id) {
        if p.open_elements
            .has_in_table_scope(&p.adapter, TagId::Caption)
        {
            p.open_elements.generate_implied_end_tags(&p.adapter);
            p.open_elements
                .pop_until_tag_name_popped(&p.adapter, TagId::Caption);
            p.active_formatting_elements.clear_to_last_marker();
            p.insertion_mode = InsertionMode::InTable;
            p.sync_context(control);
            start_tag_in_table(p, token, control);
        }
    } else {
        start_tag_in_body(p, token, control);
    }
}

pub fn end_tag_in_caption<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Caption | TagId::Table => {
            if p.open_elements
                .has_in_table_scope(&p.adapter, TagId::Caption)
            {
                p.open_elements.generate_implied_end_tags(&p.adapter);
                p.open_elements
                    .pop_until_tag_name_popped(&p.adapter, TagId::Caption);
                p.active_formatting_elements.clear_to_last_marker();
                p.insertion_mode = InsertionMode::InTable;
                p.sync_context(control);
                if token.tag_id == TagId::Table {
                    end_tag_in_table(p, token, control);
                }
            }
        }
        TagId::Body
        | TagId::Col
        | TagId::Colgroup
        | TagId::Html
        | TagId::Tbody
        | TagId::Td
        | TagId::Tfoot
        | TagId::Th
        | TagId::Thead
        | TagId::Tr => {}
        _ => end_tag_in_body(p, token, control),
    }
}

// The "in column group" insertion mode
pub fn start_tag_in_column_group<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Col => p.append_element(token, ns::HTML),
        TagId::Template => start_tag_in_head(p, token, control),
        _ => token_in_column_group(p, token, control),
    }
}

pub fn end_tag_in_column_group<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Colgroup => {
            if p.open_elements.current_tag_id == TagId::Colgroup {
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTable;
                p.sync_context(control);
            }
        }
        TagId::Template => template_end_tag_in_head(p, token, control),
        TagId::Col => {}
        _ => token_in_column_group(p, token, control),
    }
}

pub fn token_in_column_group<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if p.open_elements.current_tag_id == TagId::Colgroup {
        p.open_elements.pop(&p.adapter);
        p.insertion_mode = InsertionMode::InTable;
        p.sync_context(control);
        p.process_token(token, control);
    }
}

// The "in table body" insertion mode
pub fn start_tag_in_table_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Tr => {
            p.open_elements.clear_back_to_table_body_context(&p.adapter);
            p.insert_element(token, ns::HTML, control);
            p.insertion_mode = InsertionMode::InRow;
        }
        TagId::Th | TagId::Td => {
            p.open_elements.clear_back_to_table_body_context(&p.adapter);
            p.insert_fake_element("tr", TagId::Tr, control);
            p.insertion_mode = InsertionMode::InRow;
            start_tag_in_row(p, token, control);
        }
        TagId::Caption
        | TagId::Col
        | TagId::Colgroup
        | TagId::Tbody
        | TagId::Tfoot
        | TagId::Thead => {
            if p.open_elements
                .has_table_body_context_in_table_scope(&p.adapter)
            {
                p.open_elements.clear_back_to_table_body_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTable;
                p.sync_context(control);
                start_tag_in_table(p, token, control);
            }
        }
        _ => start_tag_in_table(p, token, control),
    }
}

pub fn end_tag_in_table_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Tbody | TagId::Tfoot | TagId::Thead => {
            if p.open_elements.has_in_table_scope(&p.adapter, token.tag_id) {
                p.open_elements.clear_back_to_table_body_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTable;
                p.sync_context(control);
            }
        }
        TagId::Table => {
            if p.open_elements
                .has_table_body_context_in_table_scope(&p.adapter)
            {
                p.open_elements.clear_back_to_table_body_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTable;
                p.sync_context(control);
                end_tag_in_table(p, token, control);
            }
        }
        TagId::Body
        | TagId::Caption
        | TagId::Col
        | TagId::Colgroup
        | TagId::Html
        | TagId::Td
        | TagId::Th
        | TagId::Tr => {}
        _ => end_tag_in_table(p, token, control),
    }
}

// The "in row" insertion mode
pub fn start_tag_in_row<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Th | TagId::Td => {
            p.open_elements.clear_back_to_table_row_context(&p.adapter);
            p.insert_element(token, ns::HTML, control);
            p.insertion_mode = InsertionMode::InCell;
            p.active_formatting_elements.insert_marker();
        }
        TagId::Caption
        | TagId::Col
        | TagId::Colgroup
        | TagId::Tbody
        | TagId::Tfoot
        | TagId::Thead
        | TagId::Tr => {
            if p.open_elements.has_in_table_scope(&p.adapter, TagId::Tr) {
                p.open_elements.clear_back_to_table_row_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTableBody;
                p.sync_context(control);
                start_tag_in_table_body(p, token, control);
            }
        }
        _ => start_tag_in_table(p, token, control),
    }
}

pub fn end_tag_in_row<A: TreeAdapter>(p: &mut Parser<A>, token: &mut Token, control: &mut Control) {
    match token.tag_id {
        TagId::Tr => {
            if p.open_elements.has_in_table_scope(&p.adapter, TagId::Tr) {
                p.open_elements.clear_back_to_table_row_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTableBody;
                p.sync_context(control);
            }
        }
        TagId::Table => {
            if p.open_elements.has_in_table_scope(&p.adapter, TagId::Tr) {
                p.open_elements.clear_back_to_table_row_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTableBody;
                p.sync_context(control);
                end_tag_in_table_body(p, token, control);
            }
        }
        TagId::Tbody | TagId::Tfoot | TagId::Thead => {
            if p.open_elements.has_in_table_scope(&p.adapter, token.tag_id)
                || p.open_elements.has_in_table_scope(&p.adapter, TagId::Tr)
            {
                p.open_elements.clear_back_to_table_row_context(&p.adapter);
                p.open_elements.pop(&p.adapter);
                p.insertion_mode = InsertionMode::InTableBody;
                p.sync_context(control);
                end_tag_in_table_body(p, token, control);
            }
        }
        TagId::Body
        | TagId::Caption
        | TagId::Col
        | TagId::Colgroup
        | TagId::Html
        | TagId::Td
        | TagId::Th => {}
        _ => end_tag_in_table(p, token, control),
    }
}

// The "in cell" insertion mode
pub fn start_tag_in_cell<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if TABLE_VOID_ELEMENTS.contains(&token.tag_id) {
        if p.open_elements.has_in_table_scope(&p.adapter, TagId::Td)
            || p.open_elements.has_in_table_scope(&p.adapter, TagId::Th)
        {
            p.close_table_cell(control);
            start_tag_in_row(p, token, control);
        }
    } else {
        start_tag_in_body(p, token, control);
    }
}

pub fn end_tag_in_cell<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Td | TagId::Th => {
            if p.open_elements.has_in_table_scope(&p.adapter, token.tag_id) {
                p.open_elements.generate_implied_end_tags(&p.adapter);
                p.open_elements
                    .pop_until_tag_name_popped(&p.adapter, token.tag_id);
                p.active_formatting_elements.clear_to_last_marker();
                p.insertion_mode = InsertionMode::InRow;
                p.sync_context(control);
            }
        }
        TagId::Table | TagId::Tbody | TagId::Tfoot | TagId::Thead | TagId::Tr => {
            if p.open_elements.has_in_table_scope(&p.adapter, token.tag_id) {
                p.close_table_cell(control);
                end_tag_in_row(p, token, control);
            }
        }
        TagId::Body | TagId::Caption | TagId::Col | TagId::Colgroup | TagId::Html => {}
        _ => end_tag_in_body(p, token, control),
    }
}

// The "in select" insertion mode
pub fn start_tag_in_select<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Option => {
            if p.open_elements.current_tag_id == TagId::Option {
                p.open_elements.pop(&p.adapter);
            }
            p.insert_element(token, ns::HTML, control);
        }
        TagId::Optgroup => {
            if p.open_elements.current_tag_id == TagId::Option {
                p.open_elements.pop(&p.adapter);
            }
            if p.open_elements.current_tag_id == TagId::Optgroup {
                p.open_elements.pop(&p.adapter);
            }
            p.insert_element(token, ns::HTML, control);
        }
        TagId::Hr => {
            if p.open_elements.current_tag_id == TagId::Option {
                p.open_elements.pop(&p.adapter);
            }
            if p.open_elements.current_tag_id == TagId::Optgroup {
                p.open_elements.pop(&p.adapter);
            }
            p.append_element(token, ns::HTML);
        }
        TagId::Input | TagId::Keygen | TagId::Textarea | TagId::Select => {
            if p.open_elements
                .has_in_select_scope(&p.adapter, TagId::Select)
            {
                p.open_elements
                    .pop_until_tag_name_popped(&p.adapter, TagId::Select);
                p.reset_insertion_mode();
                p.sync_context(control);
                if token.tag_id != TagId::Select {
                    p.process_start_tag(token, control);
                }
            }
        }
        TagId::Script | TagId::Template => start_tag_in_head(p, token, control),
        _ => {}
    }
}

pub fn end_tag_in_select<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Optgroup => {
            if p.open_elements.stack_top > 0
                && p.open_elements.current_tag_id == TagId::Option
                && p.open_elements.tag_ids[p.open_elements.stack_top as usize - 1]
                    == TagId::Optgroup
            {
                p.open_elements.pop(&p.adapter);
            }
            if p.open_elements.current_tag_id == TagId::Optgroup {
                p.open_elements.pop(&p.adapter);
            }
        }
        TagId::Option => {
            if p.open_elements.current_tag_id == TagId::Option {
                p.open_elements.pop(&p.adapter);
            }
        }
        TagId::Select => {
            if p.open_elements
                .has_in_select_scope(&p.adapter, TagId::Select)
            {
                p.open_elements
                    .pop_until_tag_name_popped(&p.adapter, TagId::Select);
                p.reset_insertion_mode();
                p.sync_context(control);
            }
        }
        TagId::Template => template_end_tag_in_head(p, token, control),
        _ => {}
    }
}

// The "in select in table" insertion mode
const SELECT_IN_TABLE_TAGS: &[TagId] = &[
    TagId::Caption,
    TagId::Table,
    TagId::Tbody,
    TagId::Tfoot,
    TagId::Thead,
    TagId::Tr,
    TagId::Td,
    TagId::Th,
];

pub fn start_tag_in_select_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if SELECT_IN_TABLE_TAGS.contains(&token.tag_id) {
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Select);
        p.reset_insertion_mode();
        p.sync_context(control);
        p.process_start_tag(token, control);
    } else {
        start_tag_in_select(p, token, control);
    }
}

pub fn end_tag_in_select_in_table<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if SELECT_IN_TABLE_TAGS.contains(&token.tag_id) {
        if p.open_elements.has_in_table_scope(&p.adapter, token.tag_id) {
            p.open_elements
                .pop_until_tag_name_popped(&p.adapter, TagId::Select);
            p.reset_insertion_mode();
            p.sync_context(control);
            p.on_end_tag(token, control);
        }
    } else {
        end_tag_in_select(p, token, control);
    }
}

// The "in template" insertion mode
pub fn start_tag_in_template<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Base
        | TagId::Basefont
        | TagId::Bgsound
        | TagId::Link
        | TagId::Meta
        | TagId::Noframes
        | TagId::Script
        | TagId::Style
        | TagId::Template
        | TagId::Title => start_tag_in_head(p, token, control),
        TagId::Caption | TagId::Colgroup | TagId::Tbody | TagId::Tfoot | TagId::Thead => {
            if let Some(top) = p.tmpl_insertion_mode_stack.last_mut() {
                *top = InsertionMode::InTable;
            }
            p.insertion_mode = InsertionMode::InTable;
            start_tag_in_table(p, token, control);
        }
        TagId::Col => {
            if let Some(top) = p.tmpl_insertion_mode_stack.last_mut() {
                *top = InsertionMode::InColumnGroup;
            }
            p.insertion_mode = InsertionMode::InColumnGroup;
            start_tag_in_column_group(p, token, control);
        }
        TagId::Tr => {
            if let Some(top) = p.tmpl_insertion_mode_stack.last_mut() {
                *top = InsertionMode::InTableBody;
            }
            p.insertion_mode = InsertionMode::InTableBody;
            start_tag_in_table_body(p, token, control);
        }
        TagId::Td | TagId::Th => {
            if let Some(top) = p.tmpl_insertion_mode_stack.last_mut() {
                *top = InsertionMode::InRow;
            }
            p.insertion_mode = InsertionMode::InRow;
            start_tag_in_row(p, token, control);
        }
        _ => {
            if let Some(top) = p.tmpl_insertion_mode_stack.last_mut() {
                *top = InsertionMode::InBody;
            }
            p.insertion_mode = InsertionMode::InBody;
            start_tag_in_body(p, token, control);
        }
    }
}

pub fn end_tag_in_template<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Template {
        template_end_tag_in_head(p, token, control);
    }
}

pub fn eof_in_template<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    if p.open_elements.tmpl_count > 0 {
        p.open_elements
            .pop_until_tag_name_popped(&p.adapter, TagId::Template);
        p.active_formatting_elements.clear_to_last_marker();
        p.tmpl_insertion_mode_stack.pop();
        p.reset_insertion_mode();
        p.sync_context(control);
        p.on_eof(control);
    } else {
        stop_parsing(p);
    }
}

// The "after body" insertion mode
pub fn start_tag_after_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Html {
        start_tag_in_body(p, token, control);
    } else {
        token_after_body(p, token, control);
    }
}

pub fn end_tag_after_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Html {
        if p.fragment_context.is_none() {
            p.insertion_mode = InsertionMode::AfterAfterBody;
        }
    } else {
        token_after_body(p, token, control);
    }
}

pub fn token_after_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insertion_mode = InsertionMode::InBody;
    mode_in_body(p, token, control);
}

// The "in frameset" insertion mode
pub fn start_tag_in_frameset<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Frameset => {
            p.insert_element(token, ns::HTML, control);
        }
        TagId::Frame => p.append_element(token, ns::HTML),
        TagId::Noframes => start_tag_in_head(p, token, control),
        _ => {}
    }
}

pub fn end_tag_in_frameset<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Frameset && !p.open_elements.is_root_html_element_current() {
        p.open_elements.pop(&p.adapter);
        p.sync_context(control);
        if p.fragment_context.is_none() && p.open_elements.current_tag_id != TagId::Frameset {
            p.insertion_mode = InsertionMode::AfterFrameset;
        }
    }
}

// The "after frameset" insertion mode
pub fn start_tag_after_frameset<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Noframes => start_tag_in_head(p, token, control),
        _ => {}
    }
}

pub fn end_tag_after_frameset<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    _control: &mut Control,
) {
    if token.tag_id == TagId::Html {
        p.insertion_mode = InsertionMode::AfterAfterFrameset;
    }
}

// The "after after body" insertion mode
pub fn start_tag_after_after_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if token.tag_id == TagId::Html {
        start_tag_in_body(p, token, control);
    } else {
        token_after_after_body(p, token, control);
    }
}

pub fn token_after_after_body<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    p.insertion_mode = InsertionMode::InBody;
    mode_in_body(p, token, control);
}

// The "after after frameset" insertion mode
pub fn start_tag_after_after_frameset<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    match token.tag_id {
        TagId::Html => start_tag_in_body(p, token, control),
        TagId::Noframes => start_tag_in_head(p, token, control),
        _ => {}
    }
}

// The rules for parsing tokens in foreign content
pub fn null_character_in_foreign_content<A: TreeAdapter>(
    p: &mut Parser<A>,
    _chars: &[u16],
    control: &mut Control,
) {
    let chars: Vec<u16> = "\u{fffd}".encode_utf16().collect();
    p.insert_characters(&chars, control);
}

pub fn character_in_foreign_content<A: TreeAdapter>(
    p: &mut Parser<A>,
    chars: &[u16],
    control: &mut Control,
) {
    p.insert_characters(chars, control);
    p.frameset_ok = false;
}

fn pop_until_html_or_integration_point<A: TreeAdapter>(p: &mut Parser<A>, control: &mut Control) {
    while p.open_elements.stack_top >= 0
        && p.adapter.get_namespace_uri(p.open_elements.current) != ns::HTML
        && !p.is_integration_point(
            p.open_elements.current_tag_id,
            p.open_elements.current,
            None,
        )
    {
        p.open_elements.pop(&p.adapter);
    }
    p.sync_context(control);
}

pub fn start_tag_in_foreign_content<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if foreign_content::causes_exit(token) {
        pop_until_html_or_integration_point(p, control);
        p.start_tag_outside_foreign_content(token, control);
    } else {
        let current = p.get_adjusted_current_element();
        let current_ns = p.adapter.get_namespace_uri(current);
        if current_ns == ns::MATHML {
            foreign_content::adjust_token_mathml_attrs(token);
        } else if current_ns == ns::SVG {
            foreign_content::adjust_token_svg_tag_name(token);
            foreign_content::adjust_token_svg_attrs(token);
        }
        foreign_content::adjust_token_xml_attrs(token);
        if token.self_closing {
            p.append_element(token, &current_ns);
        } else {
            p.insert_element(token, &current_ns, control);
        }
    }
}

pub fn end_tag_in_foreign_content<A: TreeAdapter>(
    p: &mut Parser<A>,
    token: &mut Token,
    control: &mut Control,
) {
    if matches!(token.tag_id, TagId::P | TagId::Br) {
        pop_until_html_or_integration_point(p, control);
        p.end_tag_outside_foreign_content(token, control);
        return;
    }
    let mut at = p.open_elements.stack_top;
    while at > 0 {
        let index = at as usize;
        let element = p.open_elements.items[index];
        if p.adapter.get_namespace_uri(element) == ns::HTML {
            p.end_tag_outside_foreign_content(token, control);
            break;
        }
        let tag_name = p.adapter.get_tag_name(element);
        if tag_name.to_lowercase() == token.tag_name {
            token.tag_name = tag_name;
            p.open_elements.shorten_to_length(&p.adapter, index);
            p.sync_context(control);
            break;
        }
        at -= 1;
    }
}
