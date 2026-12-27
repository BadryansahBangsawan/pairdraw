mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use design_jsx::component_properties::PropertyIds;
use js_value::JsValue;

static NEXT: AtomicU64 = AtomicU64::new(0);

fn random_bytes() -> [u8; 16] {
    let n = NEXT.fetch_add(1, Ordering::SeqCst) + 1;
    let mut bytes = [0_u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte =
            ((n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> ((index % 8) * 8)) as u8) ^ (index as u8);
    }
    bytes
}

fn assert_v4(id: &str) {
    assert_eq!(id.len(), 36, "{id}");
    assert_eq!(&id[14..15], "4", "{id}");
    assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"), "{id}");
}

#[test]
fn two_sessions_with_random_uuids_keep_new_ids() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let (first, second) = common::uuid_sessions::two_sessions().expect("sessions");
    assert_v4(&first.style);
    assert_v4(first.guide.strip_prefix("guide:").expect("guide prefix"));
    assert_v4(&first.pasted_style);
    assert_ne!(first.style, second.style);
    assert_ne!(first.guide, second.guide);
    assert_ne!(first.pasted_style, second.pasted_style);
    let all = [
        &first.style,
        &first.guide,
        &first.pasted_style,
        &second.style,
        &second.guide,
        &second.pasted_style,
    ];
    for (index, left) in all.iter().enumerate() {
        for right in &all[index + 1..] {
            assert_ne!(left, right);
        }
    }
}

#[test]
fn a_link_to_token_files_is_never_named_twice() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    // Each session of an agent counts from the start.
    let id = || {
        let link = core_editor::e9::tokens_sync::new_link(&[], None, 0);
        let JsValue::Object(link) = link else {
            panic!("a link is an object")
        };
        match link.get("id") {
            Some(JsValue::String(id)) => String::from_utf16_lossy(id),
            other => panic!("an id, not {other:?}"),
        }
    };
    let (first, second) = (id(), id());
    assert_eq!(first.len(), 24, "{first}");
    assert_ne!(first, second);
}

#[test]
fn a_property_of_a_rendered_component_is_never_named_twice() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let id = || {
        let counter = std::rc::Rc::new(std::cell::Cell::new(0));
        let id = PropertyIds::with_counter(counter).next_component_property_id();
        String::from_utf16_lossy(&id.expect("an id").0)
    };
    let (first, second) = (id(), id());
    assert_eq!(first.len(), "prop:".len() + 16, "{first}");
    assert_ne!(first, second);
}
