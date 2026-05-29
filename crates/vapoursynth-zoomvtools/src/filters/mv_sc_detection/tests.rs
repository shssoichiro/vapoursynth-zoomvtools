#![allow(clippy::unwrap_used, reason = "allow in test files")]

#[test]
fn sc_detection_uses_prev_prop_for_forward_vectors() {
    assert_eq!(super::scene_change_prop_name(false), "_SceneChangePrev");
}

#[test]
fn sc_detection_uses_next_prop_for_backward_vectors() {
    assert_eq!(super::scene_change_prop_name(true), "_SceneChangeNext");
}
