//! 快捷望远和手持望远镜共用视野，分别控制灵敏度和镜框。

use mw_play::cartography::{ClientCartography, SPYGLASS_FOV_SCALE};

#[test]
fn quick_zoom_blends_fov_and_sensitivity_without_a_mask() {
    let mut cart = ClientCartography::default();
    cart.step_view_zoom(0.08, false, true);
    let mid = cart.fov_scale();
    assert!(mid > SPYGLASS_FOV_SCALE && mid < 1.0);
    assert_eq!(cart.quick_zoom_sensitivity(), mid);
    assert_eq!(cart.spyglass_zoom(), 0.0);

    // 进入界面或失焦与松开一样清除两种望远输入。
    cart.step_view_zoom(0.08, false, false);
    assert!(cart.fov_scale() > mid && cart.fov_scale() < 1.0);
    assert_eq!(cart.quick_zoom_sensitivity(), cart.fov_scale());
    cart.step_view_zoom(1.0, false, false);
    assert_eq!(cart.fov_scale(), 1.0);
    assert_eq!(cart.quick_zoom_sensitivity(), 1.0);
}

#[test]
fn switching_sources_keeps_one_fov_scale_and_the_held_item_mask() {
    let mut cart = ClientCartography::default();
    let scoped = cart.step_spyglass(1.0, true);
    assert!((scoped - SPYGLASS_FOV_SCALE).abs() < 1e-6);
    assert_eq!(cart.spyglass_zoom(), 1.0);
    assert_eq!(cart.quick_zoom_sensitivity(), 1.0);

    cart.step_view_zoom(1.0, true, true);
    assert_eq!(cart.fov_scale(), scoped);
    assert_eq!(cart.quick_zoom_sensitivity(), scoped);
    assert_eq!(cart.spyglass_zoom(), 1.0);

    cart.step_view_zoom(0.08, false, true);
    assert_eq!(cart.fov_scale(), scoped);
    assert!((0.0..1.0).contains(&cart.spyglass_zoom()));
    cart.step_view_zoom(1.0, false, true);
    assert_eq!(cart.spyglass_zoom(), 0.0);
    assert_eq!(cart.fov_scale(), scoped);
}
