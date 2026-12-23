mod common;

use std::sync::atomic::{AtomicU64, Ordering};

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
