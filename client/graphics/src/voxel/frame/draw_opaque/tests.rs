//! 核对 `draw_opaque`、`draw_models` 与 `draw_air` 的空通道绑定跳过条件。
use super::{needs_frames_pass, needs_opaque_bind, needs_translucent_bind};
use std::cell::Cell;

#[test]
fn opaque_bind_is_skipped_only_when_no_solid_pass_consumer_exists() {
    assert!(!needs_opaque_bind(0, false, false));
    assert!(needs_opaque_bind(1, false, false));
    assert!(needs_opaque_bind(0, true, false));
    assert!(needs_opaque_bind(0, false, true));
    assert!(needs_opaque_bind(2, true, true));
}

#[test]
fn frames_pass_short_circuits_space_scan_when_not_needed() {
    let calls = Cell::new(0);
    let check = || {
        calls.set(calls.get() + 1);
        true
    };
    assert!(!needs_frames_pass(0, false, check));
    assert_eq!(calls.get(), 0, "无运动空间时不应扫描空间半透明标记");

    assert!(needs_frames_pass(1, true, check));
    assert_eq!(calls.get(), 0, "静止世界已有边框时无需再扫描空间");

    assert!(needs_frames_pass(1, false, check));
    assert_eq!(calls.get(), 0);

    assert!(needs_frames_pass(0, true, check));
    assert_eq!(calls.get(), 1);

    assert!(!needs_frames_pass(0, true, || false));
}

#[test]
fn translucent_bind_is_skipped_when_neither_chunks_nor_spaces_exist() {
    assert!(!needs_translucent_bind(0, false));
    assert!(needs_translucent_bind(1, false));
    assert!(needs_translucent_bind(0, true));
    assert!(needs_translucent_bind(3, true));
}
