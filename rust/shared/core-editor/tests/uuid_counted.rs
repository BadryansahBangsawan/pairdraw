mod common;

#[test]
fn two_sessions_without_random_uuids_share_ids() {
    let (first, second) = common::uuid_sessions::two_sessions().expect("sessions");
    assert_eq!(first.style, "00000000-0000-4000-8000-000000000001");
    assert_eq!(first.guide, "guide:00000000-0000-4000-8000-000000000001");
    assert_eq!(first.pasted_style, "00000000-0000-4000-8000-000000000001");
    assert_eq!(first.style, second.style);
    assert_eq!(first.guide, second.guide);
    assert_eq!(first.pasted_style, second.pasted_style);
}
